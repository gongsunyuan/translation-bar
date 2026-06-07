use xchi_floating_bar::config;
use xchi_floating_bar::detector::{self, TextSelector};
use xchi_floating_bar::floating_window::{self, UserEvent, WindowPosition};
use xchi_floating_bar::llm_client::{self, TranslateEvent};
use xchi_floating_bar::settings::SettingsState;
use xchi_floating_bar::tray;
use std::sync::{Arc, RwLock};

// ============================================================
// Platform guard
// ============================================================

#[cfg(not(target_os = "windows"))]
compile_error!("xchi-floating-bar only supports Windows");

// ============================================================
// Window state — owns Window + WebView, no more thread_local!
// ============================================================

struct WindowState {
    window: tao::window::Window,
    webview: wry::WebView,
    visible: bool,
    screen_w: i32,
    screen_h: i32,
}

impl WindowState {
    fn show(&mut self, source_text: &str, pos: &WindowPosition) {
        self.window.set_outer_position(tao::dpi::Position::Physical(
            tao::dpi::PhysicalPosition::new(pos.x, pos.y),
        ));
        self.window.set_visible(true);
        self.window.set_focus();
        self.visible = true;

        // Window is now visible — set interactive zone = entire client area.
        // Start with passthrough OFF so the user can immediately interact.
        let _ = self.window.set_ignore_cursor_events(false);

        let source_json = serde_json::to_string(source_text).unwrap();
        let _ = self.webview.evaluate_script(&format!(
            "setSourceText({}); resetWindow();",
            source_json
        ));
    }

    fn hide(&mut self) {
        self.window.set_visible(false);
        self.visible = false;
        // Reset to passthrough so the window doesn't block clicks while hidden
        let _ = self.window.set_ignore_cursor_events(true);
    }

    fn append_chunk(&self, text: &str) {
        let json = serde_json::to_string(text).unwrap();
        let _ = self
            .webview
            .evaluate_script(&format!("appendTranslation({})", json));
    }

    fn finish_translation(&self) {
        let _ = self.webview.evaluate_script("finishTranslation()");
    }

    fn show_error(&self, msg: &str) {
        let json = serde_json::to_string(msg).unwrap();
        let _ = self
            .webview
            .evaluate_script(&format!("showError({})", json));
    }

    fn resize(&mut self, width: f64, height: f64) {
        self.window
            .set_inner_size(tao::dpi::LogicalSize::new(width, height));
        // Force WebView bounds to match the window in physical pixels (fixes DPI gap on Windows)
        let physical = self.window.inner_size();
        let _ = self.webview.set_bounds(wry::Rect {
            position: wry::dpi::Position::Physical(wry::dpi::PhysicalPosition::new(0, 0)),
            size: wry::dpi::Size::Physical(wry::dpi::PhysicalSize::new(
                physical.width,
                physical.height,
            )),
        });
    }

    fn copy_to_clipboard(text: &str) {
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            let _ = clipboard.set_text(text);
        }
    }
}

// ============================================================
// App struct — all application state in one place
// ============================================================

struct App {
    config: Arc<RwLock<config::Config>>,
    text_selector: TextSelector,
    current_text: Option<String>,
    last_cursor: (i32, i32),
    el_proxy: tao::event_loop::EventLoopProxy<UserEvent>,
    detector_rx: tokio::sync::mpsc::UnboundedReceiver<String>,
    tokio_rt: tokio::runtime::Runtime,
    window_state: WindowState,
    tray_state: tray::TrayState,
    settings_state: Option<SettingsState>,
}

impl App {
    fn handle_user_event(&mut self, event: UserEvent) {
        match event {
            UserEvent::ShowWindow { source_text, pos } => {
                self.window_state.show(&source_text, &pos);
            }
            UserEvent::TranslationChunk(text) => {
                self.window_state.append_chunk(&text);
            }
            UserEvent::TranslationDone => {
                self.window_state.finish_translation();
            }
            UserEvent::TranslationError(msg) => {
                self.window_state.show_error(&msg);
            }
            UserEvent::HideWindow => {
                self.window_state.hide();
            }
            UserEvent::RetryTranslation => {
                self.retry_translation();
            }
            UserEvent::CopyToClipboard(text) => {
                WindowState::copy_to_clipboard(&text);
            }
            UserEvent::ResizeWindow { width, height } => {
                self.window_state.resize(width, height);
            }
            UserEvent::OpenSettings => {
                self.show_settings();
            }
            UserEvent::SaveSettings { api_key, api_base } => {
                if let Ok(mut cfg) = self.config.write() {
                    cfg.api_key = api_key;
                    cfg.api_base = api_base;
                }
                let _ = config::save_config(&self.config.read().unwrap());
                self.hide_settings();
            }
            UserEvent::HideSettings => {
                self.hide_settings();
            }
        }
    }

    fn is_visible(&self) -> bool {
        self.window_state.visible
    }

    fn retry_translation(&mut self) {
        if let Some(ref text) = self.current_text {
            let text = text.clone();
            let config = Arc::new(self.config.read().unwrap().clone());
            let proxy = self.el_proxy.clone();

            self.tokio_rt.spawn(async move {
                let _ = llm_client::translate_stream(
                    &config,
                    &text,
                    move |ev| match ev {
                        TranslateEvent::Chunk(s) => {
                            let _ = proxy.send_event(UserEvent::TranslationChunk(s));
                        }
                        TranslateEvent::Done => {
                            let _ = proxy.send_event(UserEvent::TranslationDone);
                        }
                        TranslateEvent::Error(e) => {
                            let _ = proxy.send_event(UserEvent::TranslationError(e));
                        }
                    },
                )
                .await;
            });
        }
    }

    fn show_settings(&mut self) {
        if let Some(ref mut s) = self.settings_state {
            let cfg = self.config.read().unwrap();
            s.inject_config(&cfg.api_key, &cfg.api_base);
            s.show();
        }
    }

    fn hide_settings(&mut self) {
        if let Some(ref mut s) = self.settings_state {
            s.hide();
        }
    }

    fn check_detected_text(&mut self) {
        while let Ok(text) = self.detector_rx.try_recv() {
            if let Some(filtered) = self.text_selector.filter_and_dedup(&text) {
                let (cursor_x, cursor_y) = self.last_cursor;
                let win_w = self.window_state.screen_w;
                let win_h = self.window_state.screen_h;

                let pos = floating_window::calculate_position(
                    cursor_x, cursor_y, 380, 120, win_w, win_h,
                );

                let source = filtered.clone();
                let config = Arc::new(self.config.read().unwrap().clone());
                let proxy = self.el_proxy.clone();

                self.current_text = Some(filtered.clone());

                let _ = self.el_proxy.send_event(UserEvent::ShowWindow {
                    source_text: filtered,
                    pos,
                });

                self.tokio_rt.spawn(async move {
                    let _ = llm_client::translate_stream(
                        &config,
                        &source,
                        move |ev| match ev {
                            TranslateEvent::Chunk(s) => {
                                let _ = proxy.send_event(UserEvent::TranslationChunk(s));
                            }
                            TranslateEvent::Done => {
                                let _ = proxy.send_event(UserEvent::TranslationDone);
                            }
                            TranslateEvent::Error(e) => {
                                let _ = proxy.send_event(UserEvent::TranslationError(e));
                            }
                        },
                    )
                    .await;
                });
            }
        }
    }

    fn update_cursor(&mut self) {
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut point = windows::Win32::Foundation::POINT { x: 0, y: 0 };
        unsafe {
            let _ = GetCursorPos(&mut point);
        }
        self.last_cursor = (point.x, point.y);
    }
}

// ============================================================
// Entry point
// ============================================================

fn main() {
    // Per-monitor DPI v2 awareness — prevents Windows from bitmap-stretching the app
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext;
        use windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2;
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    tracing_subscriber::fmt()
        .with_env_filter("info")
        .init();

    // Load config
    let config = match config::load_config() {
        Ok(c) => Arc::new(RwLock::new(c)),
        Err(e) => {
            eprintln!("Configuration error: {}", e);
            use windows::core::PCWSTR;
            let msg: Vec<u16> = format!("Config error: {}\0", e).encode_utf16().collect();
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                    None,
                    PCWSTR::from_raw(msg.as_ptr()),
                    PCWSTR::from_raw(windows::core::w!("xchi-floating-bar").as_ptr()),
                    windows::Win32::UI::WindowsAndMessaging::MB_OK,
                );
            }
            std::process::exit(1);
        }
    };

    let text_selector = TextSelector::new();
    let (detector_tx, detector_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let _hook_thread = detector::platform::start_detector(detector_tx);

    // ---- System tray ----
    let tray_state = tray::build_tray().expect("Failed to create system tray");

    let tokio_rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("Failed to create tokio runtime");

    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::platform::windows::WindowBuilderExtWindows;
    use tao::window::WindowBuilder;
    use wry::WebViewBuilder;

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let el_proxy = event_loop.create_proxy();

    // ---- Window creation ----
    // Screen size from tao's monitor API (not Win32 GetDC!)
    let monitor = event_loop
        .available_monitors()
        .next()
        .expect("No monitor found");
    let screen_size = monitor.size();
    let window_state = {
        let window = WindowBuilder::new()
            .with_decorations(false)
            .with_always_on_top(true)
            .with_skip_taskbar(true)
            .with_visible(false)
            .with_transparent(true)
            .with_undecorated_shadow(false)
            .with_inner_size(tao::dpi::LogicalSize::new(380.0, 100.0))
            .build(&event_loop)
            .expect("Failed to create window");

        let html = include_str!("html/window.html");

        let proxy_clone = el_proxy.clone();
        let webview = WebViewBuilder::new(&window)
            .with_transparent(true)
            .with_html(html)
            .with_ipc_handler(move |request| {
                let body = request.body();
                if body == "close" {
                    let _ = proxy_clone.send_event(UserEvent::HideWindow);
                } else if body == "retry" {
                    let _ = proxy_clone.send_event(UserEvent::RetryTranslation);
                } else if body.starts_with("copy:") {
                    let text = body.strip_prefix("copy:").unwrap_or("").to_string();
                    let _ = proxy_clone.send_event(UserEvent::CopyToClipboard(text));
                } else if body.starts_with("resize:") {
                    let dims = body.strip_prefix("resize:").unwrap_or("");
                    if let Some((w_str, h_str)) = dims.split_once('x') {
                        if let (Ok(w), Ok(h)) = (w_str.parse::<f64>(), h_str.parse::<f64>()) {
                            let _ = proxy_clone
                                .send_event(UserEvent::ResizeWindow { width: w, height: h });
                        }
                    }
                }
            })
            .build()
            .expect("Failed to create webview");

        // WebView is now created — descendants are collected dynamically on each poll

        // Force initial bounds to window's physical size (eliminates DPI gap)
        let physical = window.inner_size();
        let _ = webview.set_bounds(wry::Rect {
            position: wry::dpi::Position::Physical(wry::dpi::PhysicalPosition::new(0, 0)),
            size: wry::dpi::Size::Physical(wry::dpi::PhysicalSize::new(
                physical.width,
                physical.height,
            )),
        });

        WindowState {
            window,
            webview,
            visible: false,
            screen_w: screen_size.width as i32,
            screen_h: screen_size.height as i32,
        }
    };

    let mut app = App {
        config,
        text_selector,
        current_text: None,
        last_cursor: (0, 0),
        el_proxy: el_proxy.clone(),
        detector_rx,
        tokio_rt,
        window_state,
        tray_state,
        settings_state: Some(
            SettingsState::create(&event_loop, &el_proxy)
                .expect("Failed to create settings window"),
        ),
    };

    // ---- Event loop ----
    event_loop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Poll;

        match event {
            tao::event::Event::UserEvent(user_event) => {
                app.handle_user_event(user_event);
            }
            tao::event::Event::WindowEvent {
                event: tao::event::WindowEvent::CloseRequested,
                window_id,
                ..
            } => {
                // Settings window X button → hide instead of closing the app
                if let Some(ref s) = app.settings_state {
                    if window_id == s.window_id() {
                        app.hide_settings();
                    }
                }
            }
            tao::event::Event::WindowEvent {
                event: tao::event::WindowEvent::Focused(false),
                ..
            } => {
                // Only hide on focus loss when the window is interactive
                // (not in passthrough mode — user clicked on something behind us).
                if app.is_visible() {
                    app.window_state.hide();
                }
            }
            tao::event::Event::MainEventsCleared => {
                app.update_cursor();
                app.check_detected_text();
                // Poll tray menu events (non-blocking)
                while let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
                    if event.id == app.tray_state.exit_item_id {
                        *control_flow = ControlFlow::Exit;
                        return;
                    }
                    if event.id == app.tray_state.settings_item_id {
                        app.show_settings();
                    }
                }
            }
            _ => {}
        }
    });
}
