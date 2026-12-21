// Persistent list of the ten most recently opened repositories, stored as
// plain JSON in the per-user config directory.
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_RECENT: usize = 10;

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

fn file_path() -> PathBuf {
    config_dir().join("recent.json")
}

pub fn load() -> Vec<String> {
    let Ok(text) = fs::read_to_string(file_path()) else {
        return Vec::new();
    };
    let Ok(paths) = serde_json::from_str::<Vec<String>>(&text) else {
        return Vec::new();
    };
    paths.into_iter().take(MAX_RECENT).collect()
}

pub fn remember(path: &Path) -> Vec<String> {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let value = canonical.to_string_lossy().into_owned();
    let mut paths: Vec<String> = load().into_iter().filter(|entry| entry != &value).collect();
    paths.insert(0, value);
    paths.truncate(MAX_RECENT);

    let target = file_path();
    if let Some(parent) = target.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(&paths) {
        let _ = fs::write(target, text);
    }
    paths
}
