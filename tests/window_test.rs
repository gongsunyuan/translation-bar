use xchi_floating_bar::floating_window::calculate_position;

#[test]
fn test_center_of_screen() {
    let pos = calculate_position(960, 540, 380, 400, 1920, 1080);
    assert_eq!(pos.x, 970);
    assert_eq!(pos.y, 560);
}

#[test]
fn test_near_bottom_edge_flips_up() {
    let pos = calculate_position(960, 900, 380, 400, 1920, 1080);
    assert_eq!(pos.y, 490); // 900 - 400 - 10
}

#[test]
fn test_near_right_edge_shifts_left() {
    let pos = calculate_position(1800, 540, 380, 400, 1920, 1080);
    assert_eq!(pos.x, 1530); // 1920 - 380 - 10
}

#[test]
fn test_bottom_right_corner() {
    let pos = calculate_position(1800, 900, 380, 400, 1920, 1080);
    assert_eq!(pos.x, 1530);
    assert_eq!(pos.y, 490);
}

#[test]
fn test_top_left_corner() {
    let pos = calculate_position(0, 0, 380, 400, 1920, 1080);
    assert_eq!(pos.x, 10);
    assert_eq!(pos.y, 20);
}

#[test]
fn test_small_screen() {
    let pos = calculate_position(500, 400, 380, 400, 800, 600);
    assert_eq!(pos.x, 410);
    assert_eq!(pos.y, 0);
}

#[test]
fn test_html_template_contains_source() {
    let html = include_str!("../src/html/window.html");
    assert!(html.contains("setSourceText"));
}

#[test]
fn test_html_template_contains_translation() {
    let html = include_str!("../src/html/window.html");
    assert!(html.contains("appendTranslation"));
    assert!(html.contains("finishTranslation"));
}

#[test]
fn test_html_loading_state() {
    let html = include_str!("../src/html/window.html");
    assert!(html.contains("loading-dots"));
    assert!(html.contains("bounce"));
}

#[test]
fn test_html_streaming_state() {
    let html = include_str!("../src/html/window.html");
    assert!(html.contains("cursor-blink"));
}

#[test]
fn test_html_done_state() {
    let html = include_str!("../src/html/window.html");
    assert!(html.contains("finishTranslation"));
    assert!(html.contains("btn-copy"));
}

#[test]
fn test_html_error_state() {
    let html = include_str!("../src/html/window.html");
    assert!(html.contains("showError"));
    assert!(html.contains("btn-retry"));
    assert!(html.contains("error-box"));
}
