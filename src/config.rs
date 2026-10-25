// Settings: ~/.config/nvidia-nim/config.json; environment variables always take precedence.
use serde_json::{Value, json};
use std::path::PathBuf;

pub const DEFAULT_BASE_URL: &str = "https://integrate.api.nvidia.com/v1";
pub const FALLBACK_MODEL: &str = "nvidia/nemotron-3-super-120b-a12b";

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .expect("HOME/USERPROFILE not set")
}

pub fn config_dir() -> PathBuf {
    home().join(".config").join("nvidia-nim")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load_file() -> Value {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({}))
}

pub fn save_file(cfg: &Value) -> std::io::Result<()> {
    std::fs::create_dir_all(config_dir())?;
    let path = config_path();
    std::fs::write(&path, serde_json::to_string_pretty(cfg).unwrap())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

fn get(env: &str, key: &str) -> Option<String> {
    std::env::var(env)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| load_file().get(key).and_then(Value::as_str).map(str::to_string))
        .map(|v| v.trim().to_string())
}

pub fn api_key() -> Result<String, String> {
    get("NVIDIA_API_KEY", "api_key").ok_or_else(|| {
        format!(
            "No NVIDIA API key. Run `nvidia-nim-mcp set-key` or set NVIDIA_API_KEY ({}).",
            config_path().display()
        )
    })
}

pub fn base_url() -> String {
    get("NIM_BASE_URL", "base_url")
        .unwrap_or_else(|| DEFAULT_BASE_URL.into())
        .trim_end_matches('/')
        .to_string()
}

pub fn default_model() -> String {
    get("NIM_DEFAULT_MODEL", "default_model").unwrap_or_else(|| FALLBACK_MODEL.into())
}

pub fn timeout_secs() -> u64 {
    get("NIM_TIMEOUT_SECS", "timeout_secs")
        .and_then(|v| v.parse().ok())
        .unwrap_or(300)
}
