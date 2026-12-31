use serde_json::Value;
use std::collections::HashMap;

const EN_JSON: &str = include_str!("../locales/en/translation.json");
const DE_JSON: &str = include_str!("../locales/de/translation.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    En,
    De,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguagePreference {
    Auto,
    En,
    De,
}

impl Locale {
    #[allow(dead_code)]
    pub fn code(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::De => "de",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Locale::En => "EN",
            Locale::De => "DE",
        }
    }

    pub fn full_label(self) -> &'static str {
        match self {
            Locale::En => "English",
            Locale::De => "Deutsch",
        }
    }
}

/// Parses a BCP-47 or POSIX locale tag (e.g. "de-DE", "de_AT.UTF-8", "en-US") into a supported Locale.
pub fn parse_locale_tag(tag: &str) -> Locale {
    let norm = tag.trim().to_ascii_lowercase();
    if norm == "de"
        || norm.starts_with("de-")
        || norm.starts_with("de_")
        || norm.starts_with("german")
    {
        Locale::De
    } else {
        Locale::En
    }
}

/// Detects the operating system UI language automatically (Windows NLS / POSIX env).
pub fn detect_system_locale() -> Locale {
    if let Ok(override_lang) = std::env::var("CRIMSON_LANG") {
        if !override_lang.trim().is_empty() {
            return parse_locale_tag(&override_lang);
        }
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::Globalization::{
            GetUserDefaultLocaleName, GetUserDefaultUILanguage,
        };

        let ui_lang = unsafe { GetUserDefaultUILanguage() };
        let primary_lang = ui_lang & 0x03FF;
        // LANG_GERMAN = 0x07, LANG_ENGLISH = 0x09
        if primary_lang == 0x07 {
            return Locale::De;
        }
        if primary_lang == 0x09 {
            return Locale::En;
        }

        let mut buf = [0u16; 85];
        let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if len > 1 {
            let tag = String::from_utf16_lossy(&buf[..(len as usize - 1)]);
            return parse_locale_tag(&tag);
        }
    }

    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            if !val.trim().is_empty() {
                return parse_locale_tag(&val);
            }
        }
    }

    Locale::En
}

/// i18next-compatible localization runtime backed by standard JSON locale files.
pub struct I18n {
    preference: LanguagePreference,
    detected: Locale,
    locale: Locale,
    en: HashMap<String, String>,
    de: HashMap<String, String>,
}

impl Default for I18n {
    fn default() -> Self {
        Self::new_auto()
    }
}

impl I18n {
    pub fn new_auto() -> Self {
        let detected = detect_system_locale();
        Self {
            preference: LanguagePreference::Auto,
            detected,
            locale: detected,
            en: flatten_json(EN_JSON),
            de: flatten_json(DE_JSON),
        }
    }

    #[allow(dead_code)]
    pub fn new(locale: Locale) -> Self {
        let pref = match locale {
            Locale::En => LanguagePreference::En,
            Locale::De => LanguagePreference::De,
        };
        Self {
            preference: pref,
            detected: detect_system_locale(),
            locale,
            en: flatten_json(EN_JSON),
            de: flatten_json(DE_JSON),
        }
    }

    pub fn locale(&self) -> Locale {
        self.locale
    }

    pub fn preference(&self) -> LanguagePreference {
        self.preference
    }

    pub fn detected_locale(&self) -> Locale {
        self.detected
    }

    pub fn set_preference(&mut self, pref: LanguagePreference) {
        self.preference = pref;
        self.locale = match pref {
            LanguagePreference::Auto => self.detected,
            LanguagePreference::En => Locale::En,
            LanguagePreference::De => Locale::De,
        };
    }

    #[allow(dead_code)]
    pub fn set_locale(&mut self, locale: Locale) {
        self.set_preference(match locale {
            Locale::En => LanguagePreference::En,
            Locale::De => LanguagePreference::De,
        });
    }

    pub fn t(&self, key: &str) -> String {
        let primary = match self.locale {
            Locale::En => &self.en,
            Locale::De => &self.de,
        };
        if let Some(val) = primary.get(key) {
            return val.clone();
        }
        if let Some(val) = self.en.get(key) {
            return val.clone();
        }
        key.to_owned()
    }

    pub fn tf(&self, key: &str, vars: &[(&str, &str)]) -> String {
        let mut out = self.t(key);
        for (k, v) in vars {
            let token = format!("{{{{{k}}}}}");
            out = out.replace(&token, v);
        }
        out
    }

    pub fn tp(&self, base_key: &str, count: usize) -> String {
        let suffix = if count == 1 { "one" } else { "other" };
        let key = format!("{base_key}_{suffix}");
        let count_str = count.to_string();
        self.tf(&key, &[("count", &count_str)])
    }
}

fn flatten_json(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Ok(val) = serde_json::from_str::<Value>(raw) {
        flatten_value("", &val, &mut map);
    }
    map
}

fn flatten_value(prefix: &str, val: &Value, out: &mut HashMap<String, String>) {
    match val {
        Value::Object(obj) => {
            for (k, v) in obj {
                let next = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_value(&next, v, out);
            }
        }
        Value::String(s) => {
            out.insert(prefix.to_owned(), s.clone());
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn en_and_de_have_full_key_parity() {
        let i18n = I18n::new(Locale::En);
        assert!(!i18n.en.is_empty());
        for k in i18n.en.keys() {
            assert!(i18n.de.contains_key(k), "Missing DE translation key: {k}");
        }
        for k in i18n.de.keys() {
            assert!(i18n.en.contains_key(k), "Extra DE key not in EN: {k}");
        }
    }

    #[test]
    fn interpolation_and_pluralization_work() {
        let mut i18n = I18n::new(Locale::En);
        assert_eq!(i18n.tp("search.matches", 1), "1 match");
        assert_eq!(i18n.tp("search.matches", 5), "5 matches");
        assert_eq!(
            i18n.tf("drives.freeOf", &[("free", "42 GB"), ("total", "100 GB")]),
            "42 GB free / 100 GB"
        );
        i18n.set_locale(Locale::De);
        assert_eq!(i18n.t("nav.scan"), "Ordner scannen");
    }

    #[test]
    fn parses_system_locale_tags() {
        assert_eq!(parse_locale_tag("de-DE"), Locale::De);
        assert_eq!(parse_locale_tag("de_AT.UTF-8"), Locale::De);
        assert_eq!(parse_locale_tag("de"), Locale::De);
        assert_eq!(parse_locale_tag("en-US"), Locale::En);
        assert_eq!(parse_locale_tag("fr-FR"), Locale::En);
    }
}
