use std::collections::HashMap;
use std::time::{Duration, Instant};

pub struct TextSelector {
    /// Timestamp of the last successful detection
    pub last_seen: Option<Instant>,
    /// Last detected text
    pub last_text: Option<String>,
    /// History of each text's last detection time for dedup
    seen_history: HashMap<String, Instant>,
}

const DEDUP_WINDOW: Duration = Duration::from_secs(5);
const MIN_LEN: usize = 2;

impl TextSelector {
    pub fn new() -> Self {
        Self {
            last_seen: None,
            last_text: None,
            seen_history: HashMap::new(),
        }
    }

    /// Filter and deduplicate selected text. Returns Some(text) if it passes, None to ignore.
    pub fn filter_and_dedup(&mut self, raw: &str) -> Option<String> {
        // 1. Trim whitespace
        let trimmed = raw.trim();

        // 2. Filter: empty string
        if trimmed.is_empty() {
            return None;
        }

        // 3. Filter: fewer than 2 chars (counted by char, not byte)
        if trimmed.chars().count() < MIN_LEN {
            return None;
        }

        let now = Instant::now();

        // 4. Dedup: same text within 5s window → reject
        if let Some(last_time) = self.seen_history.get(trimmed) {
            if now.duration_since(*last_time) < DEDUP_WINDOW {
                return None;
            }
        }

        // 5. Update history
        self.seen_history.insert(trimmed.to_string(), now);
        self.last_seen = Some(now);
        self.last_text = Some(trimmed.to_string());

        // 6. Clean expired entries (>10s old)
        self.seen_history
            .retain(|_, t| now.duration_since(*t) < Duration::from_secs(10));

        Some(trimmed.to_string())
    }
}

impl Default for TextSelector {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================
// Platform-specific text selection detection
// ============================================================

#[cfg(target_os = "windows")]
pub mod platform {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::Duration;
    use tokio::sync::mpsc;
    use windows::core::BSTR;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement,
        IUIAutomationTextPattern, IUIAutomationTextRange,
        UIA_TextPatternId,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, PeekMessageW, SetWindowsHookExW,
        UnhookWindowsHookEx, HHOOK, MSG, WH_MOUSE_LL, WM_LBUTTONUP,
        PM_REMOVE, WM_QUIT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::Foundation::{HMODULE, LPARAM, LRESULT, WPARAM};

    static MOUSE_UP_DETECTED: AtomicBool = AtomicBool::new(false);

    unsafe extern "system" fn mouse_proc(
        n_code: i32,
        w_param: WPARAM,
        l_param: LPARAM,
    ) -> LRESULT {
        if n_code >= 0 {
            let msg = w_param.0 as u32;
            if msg == WM_LBUTTONUP {
                MOUSE_UP_DETECTED.store(true, Ordering::Release);
            }
        }
        CallNextHookEx(None, n_code, w_param, l_param)
    }

    fn get_selected_text() -> Option<String> {
        unsafe {
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let focused: IUIAutomationElement = automation.GetFocusedElement().ok()?;

            let text_pattern = focused
                .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                .ok()?;

            let selection = text_pattern.GetSelection().ok()?;
            let count = selection.Length().ok()?;

            if count == 0 {
                return None;
            }

            let range: IUIAutomationTextRange = selection.GetElement(0).ok()?;
            let text: BSTR = range.GetText(5000).ok()?;
            let result = text.to_string();

            if result.is_empty() {
                None
            } else {
                Some(result)
            }
        }
    }

    /// Start the mouse hook and text selection detection thread.
    /// Returns a JoinHandle. The thread runs until the tx is dropped.
    pub fn start_detector(tx: mpsc::UnboundedSender<String>) -> thread::JoinHandle<()> {
        thread::spawn(move || {
            // Initialize COM for this thread
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok(); }

            let hmod = unsafe { GetModuleHandleW(None) }.unwrap_or(HMODULE(std::ptr::null_mut()));

            let hook: HHOOK = unsafe {
                SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hmod, 0)
            }.expect("Failed to install mouse hook");

            tracing::info!("Mouse hook installed, waiting for text selections...");

            // Message pump — use PeekMessageW since WH_MOUSE_LL
            // hook callbacks are invoked directly (not via message queue),
            // so GetMessageW would block forever without returning.
            let mut msg = MSG::default();
            loop {
                // Check flag BEFORE peeking (catches flag from previous hook call)
                if MOUSE_UP_DETECTED.swap(false, Ordering::Acquire) {
                    // Small delay to let the selection complete
                    thread::sleep(Duration::from_millis(50));

                    match get_selected_text() {
                        Some(text) => {
                            tracing::info!("Detected text (len={})", text.len());
                            if tx.send(text).is_err() {
                                break; // Receiver dropped
                            }
                        }
                        None => {
                            // Many apps don't support UIA TextPattern — expected
                            tracing::debug!("get_selected_text: returned None");
                        }
                    }
                }

                // Peek and dispatch messages (triggers hook callbacks)
                if unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                    if msg.message == WM_QUIT {
                        break;
                    }

                    // Check flag AGAIN after PeekMessageW (hook may have been
                    // called during the PeekMessageW processing)
                    if MOUSE_UP_DETECTED.swap(false, Ordering::Acquire) {
                        thread::sleep(Duration::from_millis(50));

                        match get_selected_text() {
                            Some(text) => {
                                tracing::info!("Detected text (len={})", text.len());
                                if tx.send(text).is_err() {
                                    break;
                                }
                            }
                            None => {
                                tracing::debug!("get_selected_text: returned None");
                            }
                        }
                    }

                    unsafe { DispatchMessageW(&msg) };
                } else {
                    // No messages, sleep briefly to avoid CPU spin
                    thread::sleep(Duration::from_millis(10));
                }
            }

            // Cleanup
            unsafe { let _ = UnhookWindowsHookEx(hook); };
            unsafe { CoUninitialize() };
            tracing::info!("Mouse hook uninstalled");
        })
    }
}

#[cfg(not(target_os = "windows"))]
pub mod platform {
    use std::thread;
    use tokio::sync::mpsc;

    /// Non-Windows: returns a thread that does nothing
    pub fn start_detector(_tx: mpsc::UnboundedSender<String>) -> thread::JoinHandle<()> {
        thread::spawn(|| {
            tracing::warn!("Text selection detection is only supported on Windows");
        })
    }
}
