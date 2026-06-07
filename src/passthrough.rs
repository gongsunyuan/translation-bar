//! Sectional (region-based) mouse passthrough for Windows.
//!
//! The window defaults to passthrough mode (`WS_EX_TRANSPARENT` on both
//! parent and all descendant HWNDs). When the cursor enters a defined
//! interactive zone, passthrough is disabled so the window captures mouse
//! events normally. When the cursor leaves, passthrough is re-enabled.
//!
//! This is a polling-based approach: `poll()` reads `GetCursorPos` and
//! compares against registered client-rect interactive zones.

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos 
};

// ---------------------------------------------------------------
// Rect — lightweight rectangle in client coordinates
// ---------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

// ---------------------------------------------------------------
// SectionalPassthrough
// ---------------------------------------------------------------

pub struct SectionalPassthrough {
    /// Raw HWND from tao's `WindowExtWindows::hwnd()`.
    hwnd: isize,
    /// Interactive zones in client coordinates.
    sections: Vec<Rect>,
    /// Whether passthrough is currently enabled.
    passthrough_on: bool,
}

impl SectionalPassthrough {
    /// Create a new passthrough controller.
    ///
    /// `hwnd` is the raw HWND value from tao's `WindowExtWindows::hwnd()`.
    pub fn new(hwnd: isize) -> Self {
        Self {
            hwnd,
            sections: Vec::new(),
            passthrough_on: false,
        }
    }

    /// Define the interactive zones (in client coordinates).
    /// These rectangles are where passthrough will be disabled.
    pub fn set_sections(&mut self, sections: Vec<Rect>) {
        self.sections = sections;
    }

    /// Whether the window is currently in passthrough mode.
    pub fn is_passthrough(&self) -> bool {
        self.passthrough_on
    }

    /// Poll cursor position and switch mode if needed.
    ///
    /// Call this every frame (e.g. from `MainEventsCleared`).
    /// Returns `true` when the mode changed — caller should then apply
    /// the change (e.g. via `Window::set_ignore_cursor_events`).
    pub fn poll(&mut self) -> bool {
        let cursor_in_zone = self.is_cursor_in_section();

        if cursor_in_zone && self.passthrough_on {
            self.passthrough_on = false;
            true
        } else if !cursor_in_zone && !self.passthrough_on {
            self.passthrough_on = true;
            true
        } else {
            false
        }
    }

    pub fn set_passthrough(&mut self, ignore: bool) {
        self.passthrough_on = ignore;
    }
    /// Enable passthrough immediately (no polling).
    pub fn enter_passthrough(&mut self) {
        self.passthrough_on = true;
    }

    /// Disable passthrough immediately (no polling).
    pub fn exit_passthrough(&mut self) {
        self.passthrough_on = false;
    }

    // -- internals --

    fn is_cursor_in_section(&self) -> bool {
        if self.sections.is_empty() {
            return false;
        }

        let mut pt = windows::Win32::Foundation::POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut pt) }.is_err() {
            return false;
        }

        // Convert screen coordinates to client coordinates
        let hwnd = HWND(self.hwnd as _);
        if !unsafe { ScreenToClient(hwnd, &mut pt) }.as_bool() {
            return false;
        }

        self.sections.iter().any(|r| r.contains(pt.x, pt.y))
    }
}

// ---------------------------------------------------------------
// tests
// ---------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_contains_corner() {
        let r = Rect { left: 10, top: 20, right: 100, bottom: 200 };
        assert!(r.contains(10, 20));
        assert!(r.contains(99, 199));
    }

    #[test]
    fn rect_excludes_outside() {
        let r = Rect { left: 10, top: 20, right: 100, bottom: 200 };
        assert!(!r.contains(9, 20));
        assert!(!r.contains(10, 19));
        assert!(!r.contains(100, 20));
        assert!(!r.contains(10, 200));
    }

    #[test]
    fn rect_excludes_top_left_edge_cases() {
        let r = Rect { left: 0, top: 0, right: 50, bottom: 50 };
        assert!(r.contains(0, 0));
        assert!(!r.contains(-1, 0));
        assert!(!r.contains(0, -1));
    }
}
