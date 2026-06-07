use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
    platform::windows::WindowBuilderExtWindows,
};

use wry::WebViewBuilder;


fn main() {
    let event_loop = EventLoop::new();

    let window_builder = WindowBuilder::new()
        .with_always_on_top(true)
        .with_transparent(true)
        .with_decorations(false)
        .with_undecorated_shadow(false);

    let window = window_builder.build(&event_loop).unwrap();

    let html = include_str!("html/window.html");
    let webview_builder = WebViewBuilder::new(&window)
        .with_transparent(true)
        .with_html(html); 

    let _webview = webview_builder.build().unwrap();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Poll;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit
        }
    })
}
