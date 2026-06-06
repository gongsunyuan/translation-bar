use axum::{
    body::Body,
    http::StatusCode,
    response::Response,
    routing::post,
    Router,
    Json,
};
use serde_json::json;
use std::sync::Arc;
use std::sync::Mutex;
use tokio::net::TcpListener;

use xchi_floating_bar::config::Config;
use xchi_floating_bar::llm_client::{collect_chunks, translate_stream, TranslateEvent};

fn test_config(port: u16) -> Config {
    Config {
        api_key: "sk-test".into(),
        model: "deepseek-chat".into(),
        api_base: format!("http://127.0.0.1:{}", port),
    }
}

async fn start_mock(router: Router) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    port
}

fn sse_chunk(content: &str) -> String {
    format!(
        "data: {}\n\n",
        json!({"choices": [{"delta": {"content": content}}]})
    )
}

fn sse_done() -> String {
    "data: [DONE]\n\n".to_string()
}

#[tokio::test]
async fn test_normal_streaming_translation() {
    let port = start_mock(
        Router::new().route("/chat/completions", post(|| async {
            let body = sse_chunk("你好") + &sse_chunk("世界") + &sse_done();
            Response::builder().header("Content-Type", "text/event-stream").body(Body::from(body)).unwrap()
        }))
    ).await;
    let config = test_config(port);
    let events = Arc::new(Mutex::new(Vec::new()));
    let ec = events.clone();
    translate_stream(&config, "Hello world", move |ev| { ec.lock().unwrap().push(ev); }).await.unwrap();
    assert_eq!(collect_chunks(events.lock().unwrap().clone()), "你好世界");
}

#[tokio::test]
async fn test_single_chunk() {
    let port = start_mock(Router::new().route("/chat/completions", post(|| async {
        let body = sse_chunk("你好") + &sse_done();
        Response::builder().header("Content-Type", "text/event-stream").body(Body::from(body)).unwrap()
    }))).await;
    let config = test_config(port);
    let events = Arc::new(Mutex::new(Vec::new()));
    let ec = events.clone();
    translate_stream(&config, "Hello", move |ev| { ec.lock().unwrap().push(ev); }).await.unwrap();
    let chunks: Vec<_> = events.lock().unwrap().iter()
        .filter_map(|e| if let TranslateEvent::Chunk(s) = e { Some(s.clone()) } else { None }).collect();
    assert_eq!(chunks, vec!["你好"]);
}

#[tokio::test]
async fn test_multiple_chunks() {
    let port = start_mock(Router::new().route("/chat/completions", post(|| async {
        let body = sse_chunk("A") + &sse_chunk("B") + &sse_chunk("C") + &sse_done();
        Response::builder().header("Content-Type", "text/event-stream").body(Body::from(body)).unwrap()
    }))).await;
    let config = test_config(port);
    let events = Arc::new(Mutex::new(Vec::new()));
    let ec = events.clone();
    translate_stream(&config, "ABC", move |ev| { ec.lock().unwrap().push(ev); }).await.unwrap();
    assert_eq!(collect_chunks(events.lock().unwrap().clone()), "ABC");
}

#[tokio::test]
async fn test_empty_delta() {
    let port = start_mock(Router::new().route("/chat/completions", post(|| async {
        let body = format!("data: {}\n\n{}\n", json!({"choices":[{"delta":{}}]}), sse_done());
        Response::builder().header("Content-Type", "text/event-stream").body(Body::from(body)).unwrap()
    }))).await;
    let config = test_config(port);
    let events = Arc::new(Mutex::new(Vec::new()));
    let ec = events.clone();
    translate_stream(&config, "test", move |ev| { ec.lock().unwrap().push(ev); }).await.unwrap();
    assert_eq!(collect_chunks(events.lock().unwrap().clone()), "");
}

#[tokio::test]
async fn test_sse_done_ends_stream() {
    let port = start_mock(Router::new().route("/chat/completions", post(|| async {
        let body = sse_chunk("OK") + &sse_done();
        Response::builder().header("Content-Type", "text/event-stream").body(Body::from(body)).unwrap()
    }))).await;
    let config = test_config(port);
    let got_done = Arc::new(Mutex::new(false));
    let gd = got_done.clone();
    translate_stream(&config, "test", move |ev| {
        if matches!(ev, TranslateEvent::Done) { *gd.lock().unwrap() = true; }
    }).await.unwrap();
    assert!(*got_done.lock().unwrap());
}

#[tokio::test]
async fn test_http_401_unauthorized() {
    let port = start_mock(Router::new().route("/chat/completions", post(|| async {
        (StatusCode::UNAUTHORIZED, Json(json!({"error": "Invalid token"})))
    }))).await;
    let config = test_config(port);
    let result = translate_stream(&config, "test", |_| {}).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_http_429_rate_limit() {
    let port = start_mock(Router::new().route("/chat/completions", post(|| async {
        (StatusCode::TOO_MANY_REQUESTS, [("retry-after", "30")], Json(json!({"error": "Rate limit"})))
    }))).await;
    let config = test_config(port);
    let result = translate_stream(&config, "test", |_| {}).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_http_500_server_error() {
    let port = start_mock(Router::new().route("/chat/completions", post(|| async {
        (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error")
    }))).await;
    let config = test_config(port);
    let result = translate_stream(&config, "test", |_| {}).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_connection_timeout() {
    let config = Config {
        api_key: "sk-test".into(),
        model: "deepseek-chat".into(),
        api_base: "http://192.0.2.1:12345".into(), // TEST-NET-1, unroutable
    };
    let result = translate_stream(&config, "test", |_| {}).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_read_timeout() {
    // Server accepts but never responds
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let _ = listener.accept().await;
        }
    });
    let config = Config {
        api_key: "sk-test".into(),
        model: "deepseek-chat".into(),
        api_base: format!("http://127.0.0.1:{}", port),
    };
    let result = translate_stream(&config, "test", |_| {}).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_invalid_sse_format() {
    let port = start_mock(Router::new().route("/chat/completions", post(|| async {
        let body = "data: not-valid-json\n\ndata: [DONE]\n\n";
        Response::builder().header("Content-Type", "text/event-stream").body(Body::from(body)).unwrap()
    }))).await;
    let config = test_config(port);
    let result = translate_stream(&config, "test", |_| {}).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_non_json_error_body() {
    let port = start_mock(Router::new().route("/chat/completions", post(|| async {
        (StatusCode::BAD_GATEWAY, "<html>502 Bad Gateway</html>")
    }))).await;
    let config = test_config(port);
    let result = translate_stream(&config, "test", |_| {}).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_empty_response_body() {
    let port = start_mock(Router::new().route("/chat/completions", post(|| async {
        Response::builder().status(StatusCode::OK).body(Body::from("")).unwrap()
    }))).await;
    let config = test_config(port);
    let result = translate_stream(&config, "test", |_| {}).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_special_chars_in_source() {
    let received = Arc::new(Mutex::new(String::new()));
    let rc = received.clone();
    let port = start_mock(Router::new().route("/chat/completions", post(move |body: String| {
        rc.lock().unwrap().push_str(&body);
        async move {
            let body = sse_chunk("安全") + &sse_done();
            Response::builder().header("Content-Type", "text/event-stream").body(Body::from(body)).unwrap()
        }
    }))).await;
    let config = test_config(port);
    let text = "<script>alert('xss')</script>";
    let result = translate_stream(&config, text, |_| {}).await;
    assert!(result.is_ok());
    assert!(received.lock().unwrap().contains("xss"));
}

#[tokio::test]
async fn test_long_text_2000_chars() {
    let long_text = "A".repeat(2000);
    let port = start_mock(Router::new().route("/chat/completions", post(|| async {
        let body = sse_chunk("长文本翻译") + &sse_done();
        Response::builder().header("Content-Type", "text/event-stream").body(Body::from(body)).unwrap()
    }))).await;
    let config = test_config(port);
    let result = translate_stream(&config, &long_text, |_| {}).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_done_without_trailing_newline() {
    let port = start_mock(Router::new().route("/chat/completions", post(|| async {
        Response::builder().header("Content-Type", "text/event-stream").body(Body::from("data: [DONE]")).unwrap()
    }))).await;
    let config = test_config(port);
    let result = translate_stream(&config, "test", |_| {}).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_non_stream_response() {
    let port = start_mock(Router::new().route("/chat/completions", post(|| async {
        Json(json!({"choices": [{"message": {"content": "你好"}}]}))
    }))).await;
    let config = test_config(port);
    let events = Arc::new(Mutex::new(Vec::new()));
    let events_capture = events.clone();
    let result = translate_stream(&config, "test", move |ev| {
        events_capture.lock().unwrap().push(ev);
    }).await;
    // non-stream response should auto-detect, emit Chunk + Done, and return Ok
    assert!(result.is_ok(), "expected Ok but got {:?}", result);
    let events = events.lock().unwrap();
    assert_eq!(events.len(), 2, "expected 2 events (Chunk + Done), got {:?}", *events);
    assert!(
        matches!(events[0], TranslateEvent::Chunk(ref s) if s == "你好"),
        "expected Chunk(\"你好\"), got {:?}", events[0]
    );
    assert!(
        matches!(events[1], TranslateEvent::Done),
        "expected Done, got {:?}", events[1]
    );
}
