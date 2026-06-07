use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Deserialize, Serialize)]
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

fn exe_dir() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| Path::new(".").to_path_buf())
}

fn config_path() -> std::path::PathBuf {
    exe_dir().join("config.toml")
}

pub fn load_config() -> Result<Config, crate::error::AppError> {
    load_config_from(&config_path())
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

/// Persist runtime config back to config.toml.
/// Only writes api_key, model, and api_base (model is preserved as-is).
pub fn save_config(config: &Config) -> Result<(), crate::error::AppError> {
    let file_config = ConfigFile {
        api_key: Some(config.api_key.clone()),
        model: config.model.clone(),
        api_base: config.api_base.clone(),
    };
    let content =
        toml::to_string_pretty(&file_config)
            .map_err(|e| crate::error::AppError::ConfigSerialize(e.to_string()))?;
    fs::write(&config_path(), content)?;
    Ok(())
}
