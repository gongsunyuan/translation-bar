use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("Missing API key: set DEEPSEEK_API_TOKEN, DEEPSEEK_API_KEY, or api_key in config.toml")]
    MissingApiKey,

    #[error("Config parse error: {0}")]
    ConfigParse(#[from] toml::de::Error),

    #[error("Config file read error: {0}")]
    ConfigRead(#[from] std::io::Error),

    #[error("HTTP request error: {0}")]
    HttpRequest(#[from] reqwest::Error),

    #[error("API authentication error (401)")]
    AuthError,

    #[error("API rate limit exceeded (429)")]
    RateLimitError,

    #[error("API server error: {0}")]
    ServerError(String),

    #[error("SSE parse error")]
    SseParseError,

    #[error("Empty response from API")]
    EmptyResponse,

    #[error("Unexpected response format")]
    UnexpectedResponse,

    #[error("Connection timeout")]
    ConnectionTimeout,

    #[error("Read timeout")]
    ReadTimeout,

    #[error("Config serialize error: {0}")]
    ConfigSerialize(String),

    #[error("WebView error: {0}")]
    WebView(String),
}
