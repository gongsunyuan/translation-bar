#[derive(Debug, Clone)]
pub struct WindowPosition {
    pub x: i32,
    pub y: i32,
}

const OFFSET_X: i32 = 10;
const OFFSET_Y: i32 = 20;
const MARGIN: i32 = 10;

/// Calculate floating window position relative to cursor.
/// Auto-flips vertically if near bottom edge, shifts left if near right edge.
pub fn calculate_position(
    cursor_x: i32,
    cursor_y: i32,
    window_width: i32,
    window_height: i32,
    screen_width: i32,
    screen_height: i32,
) -> WindowPosition {
    let mut x = cursor_x + OFFSET_X;
    let mut y = cursor_y + OFFSET_Y;

    if x + window_width > screen_width {
        x = screen_width - window_width - MARGIN;
    }
    if y + window_height > screen_height {
        y = cursor_y - window_height - MARGIN;
    }

    x = x.max(0);
    y = y.max(0);

    WindowPosition { x, y }
}

/// Events sent from detector / JS IPC / translation stream to the event loop.
/// Defined once — no #[cfg] duplication.
#[derive(Debug, Clone)]
pub enum UserEvent {
    ShowWindow {
        source_text: String,
        pos: WindowPosition,
    },
    TranslationChunk(String),
    TranslationDone,
    TranslationError(String),
    HideWindow,
    RetryTranslation,
    CopyToClipboard(String),
    ResizeWindow {
        width: f64,
        height: f64,
    },
    OpenSettings,
    SaveSettings {
        api_key: String,
        api_base: String,
    },
    HideSettings,
}
