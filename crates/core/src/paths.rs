//! Data directories per OS. Linux keeps the Python version's paths so existing configuration is not lost.
use std::path::PathBuf;

pub const APP_ID: &str = "arch-client-launcher";
pub const APP_NAME: &str = "Arch Client";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn home() -> PathBuf {
    for k in ["HOME", "USERPROFILE"] {
        if let Some(v) = std::env::var_os(k) {
            if !v.is_empty() {
                return PathBuf::from(v);
            }
        }
    }
    PathBuf::from(".")
}

fn env_dir(key: &str) -> Option<PathBuf> {
    std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn config_dir() -> PathBuf {
    if let Some(p) = env_dir("ARCH_CONFIG_DIR") {
        return p;
    }
    if cfg!(windows) {
        env_dir("APPDATA").unwrap_or_else(|| home().join("AppData").join("Roaming")).join("ArchClient")
    } else if cfg!(target_os = "macos") {
        home().join("Library").join("Application Support").join("ArchClient")
    } else {
        env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config")).join(APP_ID)
    }
}

pub fn cache_dir() -> PathBuf {
    if let Some(p) = env_dir("ARCH_CACHE_DIR") {
        return p;
    }
    if cfg!(windows) {
        env_dir("LOCALAPPDATA").unwrap_or_else(|| home().join("AppData").join("Local")).join("ArchClient").join("cache")
    } else if cfg!(target_os = "macos") {
        home().join("Library").join("Caches").join("ArchClient")
    } else {
        env_dir("XDG_CACHE_HOME").unwrap_or_else(|| home().join(".cache")).join("arch-client")
    }
}

pub fn default_mc_dir() -> PathBuf {
    if cfg!(windows) {
        env_dir("APPDATA").unwrap_or_else(|| home().join("AppData").join("Roaming")).join(".minecraft")
    } else if cfg!(target_os = "macos") {
        home().join("Library").join("Application Support").join("minecraft")
    } else {
        home().join(".minecraft")
    }
}

pub fn config_file() -> PathBuf { config_dir().join("config.json") }
pub fn java_dir() -> PathBuf { config_dir().join("java") }
pub fn error_log_dir() -> PathBuf { config_dir().join("error_logs") }
pub fn game_log_dir() -> PathBuf { config_dir().join("game_logs") }
pub fn browser_dir() -> PathBuf { config_dir().join("browser") }
pub fn shader_cache_dir() -> PathBuf { cache_dir().join("shaders") }
pub fn instances_root(mc_dir: &std::path::Path) -> PathBuf { mc_dir.join("instances") }

/// Directory of the running executable (used to find arch-browser next to the launcher).
pub fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}
