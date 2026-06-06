use serde::Deserialize;
use std::env;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
pub struct ConfigFile {
    pub api_key: Option<String>,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default = "default_api_base")]
    pub api_base: String,
}

fn default_model() -> String {
    "deepseek-v4-pro".into()
}

fn default_api_base() -> String {
    "https://api.deepseek.com".into()
}

#[derive(Debug, Clone)]
pub struct Config {
    pub api_key: String,
    pub model: String,
    pub api_base: String,
}

pub fn load_config() -> Result<Config, crate::error::AppError> {
    load_config_from(Path::new("config.toml"))
}

pub fn load_config_from(config_path: &Path) -> Result<Config, crate::error::AppError> {
    let file_config = if config_path.exists() {
        let content = fs::read_to_string(config_path)?;
        Some(toml::from_str::<ConfigFile>(&content)?)
    } else {
        None
    };

    // 2. Env var priority: DEEPSEEK_API_TOKEN > DEEPSEEK_API_KEY > config.toml
    let api_key = env::var("DEEPSEEK_API_TOKEN")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            env::var("DEEPSEEK_API_KEY")
                .ok()
                .filter(|s| !s.is_empty())
        })
        .or_else(|| {
            file_config
                .as_ref()
                .and_then(|c| c.api_key.clone().filter(|s| !s.is_empty()))
        })
        .ok_or(crate::error::AppError::MissingApiKey)?;

    // 3. model and api_base from file config only, with defaults
    let model = file_config
        .as_ref()
        .map(|c| c.model.clone())
        .unwrap_or_else(default_model);

    let api_base = file_config
        .as_ref()
        .map(|c| c.api_base.clone())
        .unwrap_or_else(default_api_base);

    Ok(Config {
        api_key,
        model,
        api_base,
    })
}
