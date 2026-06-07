use crate::floating_window::UserEvent;
use tao::event_loop::EventLoopProxy;
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

pub struct SettingsState {
    window: tao::window::Window,
    webview: wry::WebView,
    visible: bool,
}

impl SettingsState {
    pub fn create(
        event_loop: &tao::event_loop::EventLoop<UserEvent>,
        proxy: &EventLoopProxy<UserEvent>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let window = WindowBuilder::new()
            .with_title("xchi-floating-bar — Settings")
            .with_decorations(true)
            .with_always_on_top(false)
            .with_transparent(false)
            .with_visible(false)
            .with_resizable(false)
            .with_maximizable(false)
            .with_minimizable(false)
            .with_inner_size(tao::dpi::LogicalSize::new(420.0, 320.0))
            .build(event_loop)?;

        let html = include_str!("html/settings.html");

        let proxy_clone = proxy.clone();
        let webview = WebViewBuilder::new(&window)
            .with_transparent(false)
            .with_html(html)
            .with_ipc_handler(move |request| {
                let body = request.body();
                if body == "close_settings" {
                    let _ = proxy_clone.send_event(UserEvent::HideSettings);
                } else if let Some(json_str) = body.strip_prefix("save_settings:") {
                    // Parse JSON payload: {"api_key":"...","api_base":"..."}
                    if let Ok(value) =
                        serde_json::from_str::<serde_json::Value>(json_str)
                    {
                        let api_key = value
                            .get("api_key")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let api_base = value
                            .get("api_base")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let _ = proxy_clone.send_event(UserEvent::SaveSettings {
                            api_key,
                            api_base,
                        });
                    }
                }
            })
            .build()?;

        // Force initial bounds
        let physical = window.inner_size();
        let _ = webview.set_bounds(wry::Rect {
            position: wry::dpi::Position::Physical(wry::dpi::PhysicalPosition::new(0, 0)),
            size: wry::dpi::Size::Physical(wry::dpi::PhysicalSize::new(
                physical.width,
                physical.height,
            )),
        });

        Ok(SettingsState {
            window,
            webview,
            visible: false,
        })
    }

    pub fn show(&mut self) {
        self.window.set_visible(true);
        self.window.set_focus();
        self.visible = true;
    }

    pub fn hide(&mut self) {
        self.window.set_visible(false);
        self.visible = false;
    }

    pub fn window_id(&self) -> tao::window::WindowId {
        self.window.id()
    }

    /// Inject current config values into the settings form via JS.
    pub fn inject_config(&self, api_key: &str, api_base: &str) {
        let json = serde_json::json!({
            "api_key": api_key,
            "api_base": api_base,
        });
        let _ = self
            .webview
            .evaluate_script(&format!("populateSettings({})", json));
    }
}
