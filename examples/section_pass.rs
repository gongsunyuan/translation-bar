// Copyright 2020-2023 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

use tao::{
  event::{Event, WindowEvent},
  event_loop::{ControlFlow, EventLoop},
  window::WindowBuilder,
};
use wry::WebViewBuilder;
use xchi_floating_bar::passthrough::{Rect, SectionalPassthrough};

fn main() -> wry::Result<()> {
  let event_loop = EventLoop::new();
  #[allow(unused_mut)]
  let mut builder = WindowBuilder::new()
    .with_always_on_top(true)
    .with_decorations(false)
    .with_transparent(true);
  #[cfg(target_os = "windows")]
  {
    use tao::platform::windows::WindowBuilderExtWindows;
    builder = builder.with_undecorated_shadow(false);
  }
  let window = builder.build(&event_loop).unwrap();
  // ---- Step 1: create passthrough controller (needs HWND) ----
  #[cfg(target_os = "windows")]
  let mut passthrough_ctrl = {
    use tao::platform::windows::WindowExtWindows;
    window.set_undecorated_shadow(true);
    let hwnd = window.hwnd();
    SectionalPassthrough::new(hwnd as isize)
  };

  // Set a reasonable window size so the demo regions are visible
  window.set_inner_size(tao::dpi::LogicalSize::new(500, 350));

  const TOP_BAR_H: i32 = 36;
  const FOOTER_H: i32 = 32;
  const BTN_W: i32 = 80;
  const BTN_H: i32 = 28;

  let builder = WebViewBuilder::new(&window)
    .with_transparent(true)
    .with_html(
      &format!(
        r#"<html>
            <head>
              <style>
                * {{ margin:0; padding:0; box-sizing:border-box; }}
                body {{
                  width:100vw; height:100vh;
                  background: transparent;
                  font-family: 'Segoe UI', system-ui, sans-serif;
                  color: #fff;
                  user-select: none;
                  -webkit-user-select: none;
                }}
                /* ---- colored interactive regions ---- */
                .top-bar {{
                  position: fixed; left:0; top:0; right:0;
                  height:{top_bar_h}px;
                  background: rgba(30,60,120,0.75);
                  backdrop-filter: blur(8px);
                  display: flex; align-items: center;
                  padding: 0 12px;
                  font-size: 13px;
                  z-index: 10;
                  -webkit-app-region: drag;
                }}
                .top-bar span {{ opacity:0.9; }}
                .footer {{
                  position: fixed; left:0; bottom:0; right:0;
                  height:{footer_h}px;
                  background: rgba(20,20,30,0.70);
                  backdrop-filter: blur(6px);
                  display: flex; align-items: center; justify-content:center;
                  font-size: 11px;
                  opacity: 0.7;
                  z-index: 10;
                }}
                .panel {{
                  position: fixed;
                  left:50%; top:50%;
                  transform: translate(-50%,-50%);
                  width:220px; height:160px;
                  background: rgba(50,50,70,0.65);
                  backdrop-filter: blur(10px);
                  border: 1px solid rgba(255,255,255,0.12);
                  border-radius: 10px;
                  display: flex; flex-direction:column;
                  align-items:center; justify-content:center;
                  gap: 8px;
                  z-index: 5;
                }}
                .btn {{
                  height:{btn_h}px; min-width:{btn_w}px;
                  border: none; border-radius: 6px;
                  background: rgba(80,140,255,0.55);
                  color: #fff; font-size: 12px; cursor: pointer;
                  transition: background 0.15s;
                }}
                .btn:hover {{ background: rgba(100,160,255,0.75); }}
                .btn.green {{ background: rgba(60,200,100,0.50); }}
                .btn.green:hover {{ background: rgba(80,220,120,0.70); }}
                /* ---- passthrough hint (non-interactive, just a visual watermark) ---- */
                .passthrough-hint {{
                  position: fixed; left:20px; top:55px;
                  font-size: 12px; color: rgba(255,255,255,0.3);
                  pointer-events: none;
                  z-index: 0;
                }}
              </style>
            </head>
            <body>
              <div class="top-bar">
                <span>&#x25C9; Floating Bar</span>
              </div>
              <div class="panel">
                <span style="font-size:14px;">Interactive Zone</span>
                <button class="btn" onclick="this.textContent='Clicked!'">Click Me</button>
                <button class="btn green" onclick="alert('Hello!')">Say Hi</button>
              </div>
              <div class="footer">
                [ footer bar — clickable ]
              </div>
              <div class="passthrough-hint">
                &#x2190; Everything outside colored boxes<br>
                &nbsp;&nbsp;&nbsp;&nbsp;is mouse-passthrough
              </div>
            </body>
          </html>"#,
        top_bar_h = TOP_BAR_H,
        footer_h = FOOTER_H,
        btn_h = BTN_H,
        btn_w = BTN_W,
      ),
    );

  #[cfg(any(
    target_os = "windows",
    target_os = "macos",
    target_os = "ios",
    target_os = "android"
  ))]
  let _webview = builder.build()?;

  // ---- Step 2: interactive zones match the colored HTML regions ----
  // Only these client-coord rectangles capture mouse; everything else = passthrough
  #[cfg(target_os = "windows")]
  {
    let size = window.inner_size();
    let w = size.width as i32;
    let panel_w: i32 = 220;
    let panel_h: i32 = 160;
    passthrough_ctrl.set_sections(vec![
      // top bar — full width
      Rect { left: 0, top: 0, right: w, bottom: TOP_BAR_H },
      // footer bar — full width
      Rect { left: 0, top: (size.height as i32) - FOOTER_H, right: w, bottom: size.height as i32 },
      // center panel
      Rect {
        left: (w - panel_w) / 2,
        top: ((size.height as i32) - FOOTER_H - panel_h) / 2,
        right: (w + panel_w) / 2,
        bottom: ((size.height as i32) - FOOTER_H + panel_h) / 2,
      },
    ]);
  }

  let mut change_cnt = 0usize;
  event_loop.run(move |event, _, control_flow| {
    // Must use Poll (not Wait) — once passthrough is enabled the window
    // stops receiving mouse events, so Wait would sleep forever and poll()
    // would never fire to detect cursor re-entering a zone.
    *control_flow = ControlFlow::Poll;

    // ---- Step 3: poll every frame to switch passthrough on/off ----
    #[cfg(target_os = "windows")]
    let changed = passthrough_ctrl.poll();
    if changed {
        change_cnt += 1;
        println!("the {} times change the cursor ignore mode.", change_cnt);
        let ignore = passthrough_ctrl.is_passthrough();
        let _ = window.set_ignore_cursor_events(ignore);
        passthrough_ctrl.set_passthrough(ignore);
    }

    if let Event::WindowEvent {
      event: WindowEvent::CloseRequested,
      ..
    } = event
    {
      *control_flow = ControlFlow::Exit
    }
  });
}
