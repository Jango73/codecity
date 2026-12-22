use std::collections::HashMap;
use std::env;
use std::sync::OnceLock;

pub const LANGUAGES: &[(&str, &str)] = &[
    ("en", "English"),
    ("fr", "Français"),
    ("es", "Español"),
    ("it", "Italiano"),
    ("de", "Deutsch"),
    ("ru", "Русский"),
    ("zh", "中文"),
    ("ja", "日本語"),
    ("ko", "한국어"),
];

fn parse(json: &str) -> HashMap<String, String> {
    serde_json::from_str(json).unwrap_or_default()
}

fn maps() -> &'static HashMap<&'static str, HashMap<String, String>> {
    static MAPS: OnceLock<HashMap<&'static str, HashMap<String, String>>> = OnceLock::new();
    MAPS.get_or_init(|| {
        let mut maps = HashMap::new();
        maps.insert("en", parse(include_str!("locales/en.json")));
        maps.insert("fr", parse(include_str!("locales/fr.json")));
        maps.insert("es", parse(include_str!("locales/es.json")));
        maps.insert("it", parse(include_str!("locales/it.json")));
        maps.insert("de", parse(include_str!("locales/de.json")));
        maps.insert("ru", parse(include_str!("locales/ru.json")));
        maps.insert("zh", parse(include_str!("locales/zh.json")));
        maps.insert("ja", parse(include_str!("locales/ja.json")));
        maps.insert("ko", parse(include_str!("locales/ko.json")));
        maps
    })
}

pub fn normalize(code: &str) -> &'static str {
    match code {
        "fr" => "fr",
        "es" => "es",
        "it" => "it",
        "de" => "de",
        "ru" => "ru",
        "zh" => "zh",
        "ja" => "ja",
        "ko" => "ko",
        _ => "en",
    }
}

pub fn detect() -> &'static str {
    let raw = env::var("LC_ALL")
        .ok()
        .filter(|value| !value.is_empty() && value != "C" && value != "POSIX")
        .or_else(|| env::var("LC_MESSAGES").ok())
        .or_else(|| env::var("LANG").ok())
        .unwrap_or_default();
    let lower = raw.to_lowercase();
    for code in ["fr", "es", "it", "de", "ru", "zh", "ja", "ko"] {
        if lower == code
            || lower.starts_with(&format!("{code}_"))
            || lower.starts_with(&format!("{code}-"))
        {
            return code;
        }
    }
    "en"
}

pub fn t(lang: &str, key: &str) -> String {
    let maps = maps();
    if let Some(value) = maps.get(lang).and_then(|map| map.get(key)) {
        return value.clone();
    }
    maps.get("en")
        .and_then(|map| map.get(key))
        .cloned()
        .unwrap_or_else(|| key.to_string())
}
