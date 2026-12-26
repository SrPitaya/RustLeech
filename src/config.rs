use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::helpers::default_downloads_dir;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppConfig {
    pub save_path: PathBuf,
    pub auto_pause_on_complete: bool,
    pub download_limit_mbps: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            save_path: default_downloads_dir(),
            auto_pause_on_complete: false,
            download_limit_mbps: 0,
        }
    }
}

fn config_file_path() -> PathBuf {
    std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("rustleech")
        .join("config.json")
}

pub fn load_config() -> AppConfig {
    let path = config_file_path();
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return AppConfig::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_config(cfg: &AppConfig) {
    let path = config_file_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_roundtrip() {
        let cfg = AppConfig {
            save_path: PathBuf::from(r"D:\Torrents"),
            auto_pause_on_complete: true,
            download_limit_mbps: 10,
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let parsed: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(cfg, parsed);
    }
}
