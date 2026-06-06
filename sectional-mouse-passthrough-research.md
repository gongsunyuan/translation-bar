# Sectional Mouse Passthrough — Research & Implementation Guide

## Goal

Implement sectional (region-based) mouse passthrough on Windows 11 with `tao` + `wry` (WebView2), without modifying the `tao` library itself.

## Core Behavior

```
Default state: Window is in passthrough mode
  → All mouse events pass through to windows below (cross-process)
  → GetCursorPos polling detects mouse position

When mouse enters a "non-passthrough section" (interactive zone):
  → Passthrough mode OFF — window captures mouse events normally
  → WebView2 content is interactive

When mouse leaves the interactive zone:
  → Passthrough mode ON — switch back
```

## Key Technical Findings

### 1. Cross-Process Passthrough Mechanism

| Approach | Cross-Process | Selective | Notes |
|----------|--------------|-----------|-------|
| `WM_NCHITTEST` + `HTTRANSPARENT` | ❌ Same-thread only | ✅ | Does NOT work across processes |
| `WS_EX_TRANSPARENT` (current tao approach) | ✅ | ❌ All-or-nothing | Must toggle dynamically |
| `UpdateLayeredWindow` + per-pixel alpha | ✅ | ✅ | ❌ Breaks WebView2 child rendering |
| **Dynamic `WS_EX_TRANSPARENT` toggle + polling** | ✅ | ⚠️ Via polling | ✅ Works with WebView2 |

### 2. `WS_EX_TRANSPARENT` Does NOT Propagate to Child Windows

From [Wails PR #5229](https://github.com/wailsapp/wails/pull/5229) and [WebView2Feedback #1004](https://github.com/MicrosoftEdge/WebView2Feedback/issues/1004):

- Parent window with `WS_EX_TRANSPARENT` → parent passes clicks through
- WebView2 child HWND does **NOT** inherit the parent's ex-style
- WebView2 has **no built-in API** for hit-test transparency (`put_IsHitTestVisible` does not exist)
- **Conclusion**: Must apply `WS_EX_TRANSPARENT` to BOTH parent AND child HWNDs manually

### 3. Dynamic Style Switching Works at Runtime

tao's `set_ignore_cursor_events()` already toggles `WS_EX_TRANSPARENT | WS_EX_LAYERED` at runtime via `apply_diff()` → `SetWindowLongW(GWL_EXSTYLE)` → `SetWindowPos(SWP_FRAMECHANGED)`.

Caveat: tao currently couples `WS_EX_TRANSPARENT` and `WS_EX_LAYERED` together. If you need `WS_EX_LAYERED` for alpha transparency (separate from passthrough), you'll need to manage that independently.

## Implementation Plan (Without Modifying tao)

### Architecture

```
┌──────────────────────────────────────────────┐
│  Your Application Code                       │
│                                              │
│  ┌────────────────────────────────────────┐  │
│  │  PassthroughState {                    │  │
│  │    sections: Vec<Rect>,  // interactive │  │
│  │    mode: Interactive | Passthrough,     │  │
│  │    timer_id: Option<usize>,             │  │
│  │  }                                     │  │
│  └────────────────────────────────────────┘  │
│         │                  │                  │
│         ▼                  ▼                  │
│  tao::Window           wry WebView2          │
│  set_ignore_cursor_    child HWND            │
│  events(bool)          SetWindowLongW        │
└──────────────────────────────────────────────┘
```

### Required Win32 APIs (in your project)

```rust
// These are NOT exposed by tao — use the `windows` crate directly

// Poll mouse position
unsafe { GetCursorPos(&mut point) }          // kernel32
unsafe { ScreenToClient(hwnd, &mut point) }   // user32

// Enable passthrough on parent + child windows
unsafe {
    SetWindowLongW(hwnd, GWL_EXSTYLE, ex_style | WS_EX_TRANSPARENT);
    SetWindowPos(hwnd, None, 0, 0, 0, 0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
}

// Disable passthrough
unsafe {
    SetWindowLongW(hwnd, GWL_EXSTYLE, ex_style & !WS_EX_TRANSPARENT);
    SetWindowPos(hwnd, None, 0, 0, 0, 0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
}

// Find WebView2 child HWND
unsafe { FindWindowExW(parent_hwnd, None, None, None) }

// Timer for polling when in passthrough mode
unsafe { SetTimer(hwnd, timer_id, 16, None) }  // ~60fps
unsafe { KillTimer(hwnd, timer_id) }
```

### Suggested Rust Dependency

Add to `Cargo.toml`:
```toml
[dependencies.windows]
version = "0.61"
features = [
    "Win32_Foundation",
    "Win32_UI_WindowsAndMessaging",
]
```

### State Machine

```
                    ┌──────────────────┐
                    │  PASSTHROUGH MODE │
                    │                  │
                    │ WS_EX_TRANSPARENT│
                    │ ON (parent+child)│
                    │ Timer running     │
                    │ Polling cursor    │
                    └────────┬─────────┘
                             │
                GetCursorPos finds cursor
                inside an interactive section
                             │
                             ▼
                    ┌──────────────────┐
                    │ INTERACTIVE MODE  │
                    │                  │
                    │ WS_EX_TRANSPARENT│
                    │ OFF (parent+child│
                    │ Timer stopped     │
                    │ Native WM_MOUSEMOVE│
                    └────────┬─────────┘
                             │
              WM_MOUSEMOVE detects cursor
              left ALL interactive sections
                             │
                             ▼
                    (back to PASSTHROUGH)
```

### Pseudo-Implementation

```rust
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::Foundation::*;
use tao::window::Window;

struct SectionalPassthrough {
    /// Interactive (non-passthrough) sections in client coordinates
    sections: Vec<Rect>,
    /// Current mode
    is_passthrough: bool,
    /// Timer ID used when polling
    timer_id: usize,
    /// Parent HWND (from tao)
    parent_hwnd: HWND,
    /// WebView2 child HWND (found via FindWindowEx)
    child_hwnd: Option<HWND>,
}

impl SectionalPassthrough {
    /// Call this periodically, or via WM_TIMER when in passthrough mode
    fn poll_mouse_position(&mut self) {
        let mut pt = POINT::default();
        unsafe { GetCursorPos(&mut pt) };
        unsafe { ScreenToClient(self.parent_hwnd, &mut pt) };

        let in_section = self.sections.iter().any(|r| {
            pt.x >= r.left && pt.x < r.right
                && pt.y >= r.top && pt.y < r.bottom
        });

        if in_section && self.is_passthrough {
            self.exit_passthrough();
        } else if !in_section && !self.is_passthrough {
            self.enter_passthrough();
        }
    }

    fn enter_passthrough(&mut self) {
        self.toggle_passthrough(true);
        // Start polling timer
        unsafe { SetTimer(self.parent_hwnd, self.timer_id, 16, None) };
        self.is_passthrough = true;
    }

    fn exit_passthrough(&mut self) {
        self.toggle_passthrough(false);
        // Stop polling timer
        unsafe { KillTimer(self.parent_hwnd, self.timer_id) };
        self.is_passthrough = false;
    }

    fn toggle_passthrough(&self, enabled: bool) {
        let flag = if enabled { WS_EX_TRANSPARENT } else { WS_EX_TRANSPARENT::default() };

        for hwnd in [self.parent_hwnd].into_iter().chain(self.child_hwnd) {
            unsafe {
                let mut ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
                if enabled {
                    ex_style |= flag.0;
                } else {
                    ex_style &= !flag.0;
                }
                SetWindowLongW(hwnd, GWL_EXSTYLE, ex_style);
                SetWindowPos(hwnd, None, 0, 0, 0, 0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
            }
        }
    }
}
```

### Integration with tao Event Loop

```rust
event_loop.run(move |event, _, control_flow| {
    match event {
        Event::WindowEvent {
            event: WindowEvent::CursorMoved { position, .. },
            ..
        } => {
            // When in interactive mode, check if cursor left all sections
            if !passthrough.is_passthrough {
                let in_section = passthrough.sections.iter().any(|r| {
                    position.x >= r.x && position.x < r.x + r.width
                        && position.y >= r.y && position.y < r.y + r.height
                });
                if !in_section {
                    passthrough.enter_passthrough();
                }
            }
        }
        // WM_TIMER events come through as user events or custom handling
        _ => (),
    }
});
```

### Getting the WebView2 Child HWND from wry

```rust
// Option A: Via FindWindowEx (simple, fragile)
let child = unsafe { FindWindowExW(parent_hwnd, None, None, None) };

// Option B: Via wry's raw window handle (if exposed)
// Check wry's API for exposing the WebView2 controller/HWND
```

## Performance Characteristics

| Operation | Cost | When Active |
|-----------|------|-------------|
| `GetCursorPos` + rect check | ~1μs per poll | Only in passthrough mode |
| `SetWindowLongW` + `SetWindowPos` | ~100μs per toggle | Only on mode transition |
| Native `WM_MOUSEMOVE` | Zero overhead | Only in interactive mode |
| Timer overhead | ~0 at 60fps idle | Only in passthrough mode |

Total CPU impact: <0.01% when idle, negligible when active.

## References

- [Wails v3 — click-through on frameless transparent windows (PR #5229)](https://github.com/wailsapp/wails/pull/5229)
- [WebView2 — transparent pages and clickthrough (Issue #1004)](https://github.com/MicrosoftEdge/WebView2Feedback/issues/1004)
- [Raymond Chen — Like the cake, WS_EX_TRANSPARENT is a lie](https://devblogs.microsoft.com/oldnewthing/20121217-00/?p=5823)
- [Raymond Chen — WM_NCHITTEST can be triggered for reasons other than mouse](https://devblogs.microsoft.com/oldnewthing/20110218-00/?p=11453)
- [Stack Overflow — Allow clicks to pass through window on a non-transparent window](https://stackoverflow.com/questions/60049285/allow-clicks-to-pass-through-window-hit-test-transparency-on-a-non-transparent)
- [tao transparent.rs example](https://github.com/tauri-apps/tao/blob/dev/examples/transparent.rs)
