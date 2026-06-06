// tests/detector_test.rs
use std::time::Duration;
use xchi_floating_bar::detector::TextSelector;

#[test]
fn test_normal_english() {
    let mut selector = TextSelector::new();
    assert_eq!(selector.filter_and_dedup("Hello world"), Some("Hello world".into()));
}

#[test]
fn test_normal_chinese() {
    let mut selector = TextSelector::new();
    assert_eq!(selector.filter_and_dedup("你好世界"), Some("你好世界".into()));
}

#[test]
fn test_whitespace_only() {
    let mut selector = TextSelector::new();
    assert_eq!(selector.filter_and_dedup("   \n\t  "), None);
}

#[test]
fn test_single_ascii_char() {
    let mut selector = TextSelector::new();
    assert_eq!(selector.filter_and_dedup("a"), None);
}

#[test]
fn test_single_cjk_char() {
    let mut selector = TextSelector::new();
    assert_eq!(selector.filter_and_dedup("字"), None);
}

#[test]
fn test_exactly_two_chars() {
    let mut selector = TextSelector::new();
    assert_eq!(selector.filter_and_dedup("ab"), Some("ab".into()));
}

#[test]
fn test_trim_whitespace() {
    let mut selector = TextSelector::new();
    assert_eq!(selector.filter_and_dedup("\n  hello  \t"), Some("hello".into()));
}

#[test]
fn test_dedup_within_5_seconds() {
    let mut selector = TextSelector::new();
    assert_eq!(selector.filter_and_dedup("hello world"), Some("hello world".into()));
    // Same text immediately → should be rejected (within 5s window)
    assert_eq!(selector.filter_and_dedup("hello world"), None);
}

#[test]
fn test_dedup_after_5_seconds() {
    let mut selector = TextSelector::new();
    assert_eq!(selector.filter_and_dedup("hello world"), Some("hello world".into()));
    // Wait for the 5-second dedup window to expire
    std::thread::sleep(Duration::from_secs(6));
    assert_eq!(selector.filter_and_dedup("hello world"), Some("hello world".into()));
}

#[test]
fn test_different_text_no_dedup() {
    let mut selector = TextSelector::new();
    assert_eq!(selector.filter_and_dedup("hello"), Some("hello".into()));
    assert_eq!(selector.filter_and_dedup("world"), Some("world".into()));
}

#[test]
fn test_dedup_window_reset() {
    let mut selector = TextSelector::new();
    assert_eq!(selector.filter_and_dedup("hello"), Some("hello".into()));
    assert_eq!(selector.filter_and_dedup("world"), Some("world".into()));
    // "hello" was seen recently, should be deduped
    assert_eq!(selector.filter_and_dedup("hello"), None);
}

#[test]
fn test_empty_string() {
    let mut selector = TextSelector::new();
    assert_eq!(selector.filter_and_dedup(""), None);
}

#[test]
fn test_emoji() {
    let mut selector = TextSelector::new();
    assert_eq!(selector.filter_and_dedup("🎉🎉"), Some("🎉🎉".into()));
}

#[test]
fn test_mixed_language() {
    let mut selector = TextSelector::new();
    assert_eq!(selector.filter_and_dedup("Hello 你好"), Some("Hello 你好".into()));
}
