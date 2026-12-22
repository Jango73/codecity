// Persistent settings (recent repos + chosen language) stored as JSON in the
// per-user config directory.
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const MAX_RECENT: usize = 10;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Settings {
    #[serde(default)]
    recent: Vec<String>,
    #[serde(default)]
    lang: Option<String>,
}

fn config_dir() -> PathBuf {
    if cfg!(windows) {
        if let Some(appdata) = env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("CodeCity");
        }
    }
    if cfg!(target_os = "macos") {
        if let Some(home) = env::var_os("HOME") {
            return PathBuf::from(home).join("Library/Application Support/CodeCity");
        }
    }
    if let Some(config) = env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(config).join("codecity");
    }
    if let Some(home) = env::var_os("HOME") {
        return PathBuf::from(home).join(".config/codecity");
    }
    PathBuf::from("codecity-config")
}

fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

fn legacy_recent_path() -> PathBuf {
    config_dir().join("recent.json")
}

fn load_settings() -> Settings {
    let path = settings_path();
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(settings) = serde_json::from_str::<Settings>(&text) {
            return settings;
        }
    }
    if let Ok(text) = fs::read_to_string(legacy_recent_path()) {
        if let Ok(recent) = serde_json::from_str::<Vec<String>>(&text) {
            return Settings { recent, lang: None };
        }
    }
    Settings::default()
}

fn save_settings(settings: &Settings) {
    let target = settings_path();
    if let Some(parent) = target.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(target, text);
    }
}

pub fn load_recent() -> Vec<String> {
    load_settings().recent.into_iter().take(MAX_RECENT).collect()
}

pub fn remember(path: &Path) -> Vec<String> {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let value = canonical.to_string_lossy().into_owned();
    let mut settings = load_settings();
    settings.recent.retain(|entry| entry != &value);
    settings.recent.insert(0, value);
    settings.recent.truncate(MAX_RECENT);
    save_settings(&settings);
    settings.recent
}

pub fn load_lang() -> Option<String> {
    load_settings().lang
}

pub fn save_lang(lang: &str) {
    let mut settings = load_settings();
    settings.lang = Some(lang.to_string());
    save_settings(&settings);
}
