use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub struct TrayState {
    pub tray_icon: TrayIcon,
    pub settings_item_id: muda::MenuId,
    pub exit_item_id: muda::MenuId,
}

/// Build the system tray icon with right-click menu.
pub fn build_tray() -> Result<TrayState, Box<dyn std::error::Error>> {
    let icon = create_tray_icon();

    let menu = Menu::new();
    let settings_item = MenuItem::new("Settings", true, None);
    let separator = PredefinedMenuItem::separator();
    let exit_item = MenuItem::new("Exit", true, None);

    let settings_item_id = settings_item.id().clone();
    let exit_item_id = exit_item.id().clone();

    menu.append(&settings_item)?;
    menu.append(&separator)?;
    menu.append(&exit_item)?;

    let tray_icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("xchi-floating-bar")
        .with_icon(icon)
        .build()?;

    Ok(TrayState {
        tray_icon,
        settings_item_id,
        exit_item_id,
    })
}

/// Generate a 32x32 cyberpunk cyan circle icon at runtime.
/// No external asset files needed.
fn create_tray_icon() -> Icon {
    const SIZE: u32 = 32;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let cx = SIZE as f32 / 2.0;
    let cy = SIZE as f32 / 2.0;

    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let dist = (dx * dx + dy * dy).sqrt();

            if dist < 14.0 && dist > 12.0 {
                // Neon cyan ring (#00f0ff)
                rgba.extend_from_slice(&[0, 240, 255, 255]);
            } else if dist <= 12.0 {
                // Inner fill — semi-transparent cyan
                rgba.extend_from_slice(&[0, 200, 220, 180]);
            } else {
                // Transparent background
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }

    Icon::from_rgba(rgba, SIZE, SIZE).expect("Failed to create tray icon from RGBA data")
}
