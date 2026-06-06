use std::env;
use std::path::PathBuf;
use std::sync::Mutex;

// env::set_var / env::remove_var are not thread-safe in Rust.
// This mutex serializes all env-var-modifying tests to prevent races.
static ENV_MUTEX: Mutex<()> = Mutex::new(());

fn write_config(content: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("config.toml");
    std::fs::write(&config_path, content).unwrap();
    (dir, config_path)
}

fn clear_env() {
    env::remove_var("DEEPSEEK_API_TOKEN");
    env::remove_var("DEEPSEEK_API_KEY");
}

fn lock_env() -> std::sync::MutexGuard<'static, ()> {
    ENV_MUTEX.lock().unwrap()
}

#[test]
fn test_parse_valid_config() {
    let _guard = lock_env();
    clear_env();
    let (_dir, path) = write_config(r#"api_key = "sk-abc""#);
    let config = xchi_floating_bar::config::load_config_from(&path).unwrap();
    assert_eq!(config.api_key, "sk-abc");
    assert_eq!(config.model, "deepseek-v4-pro");
    assert_eq!(config.api_base, "https://api.deepseek.com");
}

#[test]
fn test_env_key_overrides_file() {
    let _guard = lock_env();
    clear_env();
    env::set_var("DEEPSEEK_API_KEY", "sk-env");
    let (_dir, path) = write_config(r#"api_key = "sk-file""#);
    let config = xchi_floating_bar::config::load_config_from(&path).unwrap();
    assert_eq!(config.api_key, "sk-env");
}

#[test]
fn test_env_token_highest_priority() {
    let _guard = lock_env();
    clear_env();
    env::set_var("DEEPSEEK_API_TOKEN", "sk-token");
    env::set_var("DEEPSEEK_API_KEY", "sk-key");
    let (_dir, path) = write_config(r#"api_key = "sk-file""#);
    let config = xchi_floating_bar::config::load_config_from(&path).unwrap();
    assert_eq!(config.api_key, "sk-token");
}

#[test]
fn test_only_env_token() {
    let _guard = lock_env();
    clear_env();
    env::set_var("DEEPSEEK_API_TOKEN", "sk-token");
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("config.toml");
    let config = xchi_floating_bar::config::load_config_from(&missing).unwrap();
    assert_eq!(config.api_key, "sk-token");
}

#[test]
fn test_only_file() {
    let _guard = lock_env();
    clear_env();
    let (_dir, path) = write_config(r#"api_key = "sk-file-only""#);
    let config = xchi_floating_bar::config::load_config_from(&path).unwrap();
    assert_eq!(config.api_key, "sk-file-only");
}

#[test]
fn test_missing_api_key() {
    let _guard = lock_env();
    clear_env();
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("config.toml");
    let result = xchi_floating_bar::config::load_config_from(&missing);
    assert!(result.is_err());
    let err = result.unwrap_err().to_string();
    assert!(err.contains("Missing API key") || err.contains("api_key"));
}

#[test]
fn test_invalid_toml() {
    let _guard = lock_env();
    clear_env();
    let (_dir, path) = write_config("api_key = ");
    let result = xchi_floating_bar::config::load_config_from(&path);
    assert!(result.is_err());
}

#[test]
fn test_file_not_found_no_env() {
    let _guard = lock_env();
    clear_env();
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("config.toml");
    let result = xchi_floating_bar::config::load_config_from(&missing);
    assert!(result.is_err());
}

#[test]
fn test_custom_model_and_api_base() {
    let _guard = lock_env();
    clear_env();
    let (_dir, path) = write_config(
        r#"
api_key = "sk-abc"
model = "deepseek-reasoner"
api_base = "https://custom.api/v1"
"#,
    );
    let config = xchi_floating_bar::config::load_config_from(&path).unwrap();
    assert_eq!(config.model, "deepseek-reasoner");
    assert_eq!(config.api_base, "https://custom.api/v1");
}

#[test]
fn test_empty_api_key() {
    let _guard = lock_env();
    clear_env();
    let (_dir, path) = write_config(r#"api_key = """#);
    let result = xchi_floating_bar::config::load_config_from(&path);
    assert!(result.is_err());
}

#[test]
fn test_special_chars_in_key() {
    let _guard = lock_env();
    clear_env();
    let (_dir, path) = write_config(r#"api_key = "sk-abc/123+def==""#);
    let config = xchi_floating_bar::config::load_config_from(&path).unwrap();
    assert_eq!(config.api_key, "sk-abc/123+def==");
}

#[test]
fn test_env_token_empty() {
    let _guard = lock_env();
    clear_env();
    env::set_var("DEEPSEEK_API_TOKEN", "");
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("config.toml");
    let result = xchi_floating_bar::config::load_config_from(&missing);
    assert!(result.is_err());
}
