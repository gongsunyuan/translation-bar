// tests/api_smoke_test.rs
// All tests #[ignore] — run only manually with valid DEEPSEEK_API_TOKEN
// Usage: DEEPSEEK_API_TOKEN=sk-xxx cargo test --test api_smoke_test -- --ignored --test-threads=1

use reqwest::Client;
use serde_json::Value;
use std::env;
use std::time::Duration;

const API_BASE: &str = "https://api.deepseek.com";

fn get_token_or_skip() -> String {
    env::var("DEEPSEEK_API_TOKEN")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| env::var("DEEPSEEK_API_KEY").ok().filter(|s| !s.is_empty()))
        .expect("SKIP: DEEPSEEK_API_TOKEN not set")
}

#[tokio::test]
#[ignore]
async fn test_tls_handshake() {
    let token = get_token_or_skip();
    let client = Client::builder().connect_timeout(Duration::from_secs(5)).build().unwrap();
    let resp = client
        .get(format!("{}/v1/models", API_BASE))
        .header("Authorization", format!("Bearer {}", token))
        .send().await;
    assert!(resp.is_ok(), "TLS handshake failed: {:?}", resp.err());
}

#[tokio::test]
#[ignore]
async fn test_dns_resolution() {
    let addrs: Vec<_> = tokio::net::lookup_host("api.deepseek.com:443").await.unwrap().collect();
    assert!(!addrs.is_empty(), "No IP addresses resolved");
}

#[tokio::test]
#[ignore]
async fn test_list_models() {
    let token = get_token_or_skip();
    let client = Client::new();
    let resp = client
        .get(format!("{}/v1/models", API_BASE))
        .header("Authorization", format!("Bearer {}", token))
        .send().await.expect("GET /v1/models failed");
    assert_eq!(resp.status().as_u16(), 200);
    let body: Value = resp.json().await.expect("JSON parse failed");
    assert!(body["data"].is_array(), "Response missing data[] array");
}

#[tokio::test]
#[ignore]
async fn test_simple_chat_non_streaming() {
    let token = get_token_or_skip();
    let client = Client::new();
    let resp = client
        .post(format!("{}/v1/chat/completions", API_BASE))
        .header("Authorization", format!("Bearer {}", token))
        .header("Content-Type", "application/json")
        .json(&serde_json::json!({
            "model": "deepseek-chat",
            "messages": [{"role": "user", "content": "你好"}],
            "stream": false
        }))
        .send().await.expect("POST failed");
    assert_eq!(resp.status().as_u16(), 200);
    let body: Value = resp.json().await.expect("JSON parse failed");
    assert!(!body["choices"][0]["message"]["content"].as_str().unwrap_or("").is_empty());
}

#[tokio::test]
#[ignore]
async fn test_streaming_translation() {
    let token = get_token_or_skip();
    let client = Client::new();
    let resp = client
        .post(format!("{}/v1/chat/completions", API_BASE))
        .header("Authorization", format!("Bearer {}", token))
        .header("Content-Type", "application/json")
        .json(&serde_json::json!({
            "model": "deepseek-chat",
            "messages": [
                {"role": "system", "content": "Translate to Simplified Chinese. Return only the translation."},
                {"role": "user", "content": "Hello world"}
            ],
            "stream": true
        }))
        .send().await.expect("POST stream failed");
    assert_eq!(resp.status().as_u16(), 200);

    use futures_util::StreamExt;
    let mut stream = resp.bytes_stream();
    let mut translation = String::new();
    let mut got_done = false;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.unwrap();
        let text = String::from_utf8_lossy(&chunk);
        for line in text.lines() {
            if let Some(data) = line.strip_prefix("data: ") {
                if data == "[DONE]" { got_done = true; break; }
                if let Ok(p) = serde_json::from_str::<Value>(data) {
                    if let Some(c) = p["choices"][0]["delta"]["content"].as_str() {
                        translation.push_str(c);
                    }
                }
            }
        }
    }
    assert!(got_done, "Stream did not end with [DONE]");
    assert!(!translation.is_empty(), "Empty translation");
}

#[tokio::test]
#[ignore]
async fn test_invalid_token() {
    let client = Client::new();
    let resp = client
        .post(format!("{}/v1/chat/completions", API_BASE))
        .header("Authorization", "Bearer sk-invalid-token-xxx")
        .header("Content-Type", "application/json")
        .json(&serde_json::json!({
            "model": "deepseek-chat",
            "messages": [{"role": "user", "content": "test"}],
            "stream": false
        }))
        .send().await.expect("Request failed");
    assert_eq!(resp.status().as_u16(), 401);
    let body: Value = resp.json().await.expect("JSON parse failed");
    assert!(body["error"].is_object());
}

#[tokio::test]
#[ignore]
async fn test_missing_auth_header() {
    let client = Client::new();
    let resp = client
        .post(format!("{}/v1/chat/completions", API_BASE))
        .header("Content-Type", "application/json")
        .json(&serde_json::json!({
            "model": "deepseek-chat",
            "messages": [{"role": "user", "content": "test"}],
            "stream": false
        }))
        .send().await.expect("Request failed");
    assert_eq!(resp.status().as_u16(), 401);
}

#[tokio::test]
#[ignore]
async fn test_long_text_4000_chars() {
    let token = get_token_or_skip();
    let long_text = "The quick brown fox jumps over the lazy dog. ".repeat(100);
    let client = Client::new();
    let resp = client
        .post(format!("{}/v1/chat/completions", API_BASE))
        .header("Authorization", format!("Bearer {}", token))
        .header("Content-Type", "application/json")
        .json(&serde_json::json!({
            "model": "deepseek-chat",
            "messages": [
                {"role": "system", "content": "Translate to Simplified Chinese. Return only the translation."},
                {"role": "user", "content": &long_text[..4000]}
            ],
            "stream": false
        }))
        .send().await.expect("Request failed");
    assert_eq!(resp.status().as_u16(), 200);
    let body: Value = resp.json().await.expect("JSON parse failed");
    assert!(!body["choices"][0]["message"]["content"].as_str().unwrap_or("").is_empty());
}

#[tokio::test]
#[ignore]
async fn test_special_characters() {
    let token = get_token_or_skip();
    let client = Client::new();
    let resp = client
        .post(format!("{}/v1/chat/completions", API_BASE))
        .header("Authorization", format!("Bearer {}", token))
        .header("Content-Type", "application/json")
        .json(&serde_json::json!({
            "model": "deepseek-chat",
            "messages": [
                {"role": "system", "content": "Translate to Simplified Chinese. Return only the translation."},
                {"role": "user", "content": "price < $5 && price > $3"}
            ],
            "stream": false
        }))
        .send().await.expect("Request failed");
    assert_eq!(resp.status().as_u16(), 200);
    let body: Value = resp.json().await.unwrap();
    assert!(body["choices"][0]["message"]["content"].as_str().is_some());
}

#[tokio::test]
#[ignore]
async fn test_connection_timeout_retry() {
    let client = Client::builder().connect_timeout(Duration::from_millis(1)).build().unwrap();
    let result = client.get("http://192.0.2.1:12345/").send().await;
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.is_timeout() || err.is_connect());
}
