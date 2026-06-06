use crate::config::Config;
use crate::error::AppError;
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum TranslateEvent {
    Chunk(String),
    Done,
    Error(String),
}

pub fn collect_chunks(events: Vec<TranslateEvent>) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            TranslateEvent::Chunk(s) => Some(s.as_str()),
            _ => None,
        })
        .collect()
}

const SYSTEM_PROMPT: &str = "You are a professional translator. Translate the following text into Simplified Chinese. Return only the translation, no explanations, no notes.";

pub async fn translate_stream<F>(
    config: &Config,
    text: &str,
    on_event: F,
) -> Result<(), AppError>
where
    F: Fn(TranslateEvent) + Send + 'static,
{
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(15))
        .build()?;

    let url = format!("{}/chat/completions", config.api_base.trim_end_matches('/'));

    let body = serde_json::json!({
        "model": config.model,
        "messages": [
            {"role": "system", "content": SYSTEM_PROMPT},
            {"role": "user", "content": text}
        ],
        "stream": true,
    });

    let resp = client
        .post(&url)
        .header("Authorization", format!("Bearer {}", config.api_key))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await?;

    let status = resp.status();

    if status.is_client_error() || status.is_server_error() {
        match status.as_u16() {
            401 => return Err(AppError::AuthError),
            429 => return Err(AppError::RateLimitError),
            code => {
                let body_text = resp.text().await.unwrap_or_default();
                return Err(AppError::ServerError(format!("HTTP {}: {}", code, body_text)));
            }
        }
    }

    // Check for non-stream response
    let content_type = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if !content_type.contains("text/event-stream") {
        let full: Value = resp.json().await.map_err(|_| AppError::UnexpectedResponse)?;
        if let Some(content) = full["choices"][0]["message"]["content"].as_str() {
            on_event(TranslateEvent::Chunk(content.to_string()));
            on_event(TranslateEvent::Done);
            return Ok(());
        }
        return Err(AppError::UnexpectedResponse);
    }

    // Stream SSE
    use futures_util::StreamExt;
    let mut stream = resp.bytes_stream();
    let mut buffer = String::new();

    while let Some(chunk_result) = stream.next().await {
        let chunk = chunk_result?;
        let chunk_str = String::from_utf8_lossy(&chunk);
        buffer.push_str(&chunk_str);

        while let Some(line_end) = buffer.find('\n') {
            let line = buffer[..line_end].trim().to_string();
            buffer = buffer[line_end + 1..].to_string();

            if line.is_empty() {
                continue;
            }

            // Handle "data: something"
            if let Some(data) = line.strip_prefix("data:") {
                let data = data.trim();
                if data == "[DONE]" {
                    on_event(TranslateEvent::Done);
                    return Ok(());
                }
                match serde_json::from_str::<Value>(data) {
                    Ok(parsed) => {
                        if let Some(content) = parsed["choices"][0]["delta"]["content"].as_str() {
                            on_event(TranslateEvent::Chunk(content.to_string()));
                        }
                    }
                    Err(_) => {
                        return Err(AppError::SseParseError);
                    }
                }
            }
        }
    }

    // End of stream — check remaining buffer
    let remaining = buffer.trim();
    if remaining == "data: [DONE]" || remaining == "[DONE]" {
        on_event(TranslateEvent::Done);
        return Ok(());
    }

    // Stream ended without [DONE], treat as done
    on_event(TranslateEvent::Done);
    Ok(())
}
