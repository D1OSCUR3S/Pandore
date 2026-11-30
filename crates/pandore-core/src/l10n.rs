//! User-facing messages as keys, and lookup of addon strings by locale.
//!
//! Host strings (permissions, badges, warnings) are never resolved here: the
//! shell owns their translations and receives keys. Addon strings are resolved
//! by the core so every shell gets the same lookup order.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::Serialize;

/// A message meant for a user: a host localization key plus named parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UserMessage {
    pub key: String,
    pub params: Vec<(String, String)>,
}

impl UserMessage {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            params: Vec::new(),
        }
    }

    pub fn with(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.params.push((name.into(), value.into()));
        self
    }

    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Locales to try, in order: each user locale, then its language without
/// region, then the addon's default locale.
pub fn locale_chain(user_locales: &[String], default_locale: &str) -> Vec<String> {
    let mut chain: Vec<String> = Vec::new();
    let mut push = |l: &str| {
        if !l.is_empty() && !chain.iter().any(|c| c.eq_ignore_ascii_case(l)) {
            chain.push(l.to_string());
        }
    };
    for locale in user_locales {
        push(locale);
        if let Some((language, _)) = locale.split_once('-') {
            push(language);
        }
    }
    push(default_locale);
    chain
}

/// Addon strings for every locale found in the addon's resources directory.
/// Format (docs/DECISIONS.md, "Core rules from Step 3"): one flat TOML file per
/// locale, `<locale>.toml`, with string values only.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonStrings {
    by_locale: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum StringsError {
    Read { file: String, detail: String },
    Syntax { file: String, detail: String },
    NotAString { file: String, key: String },
}

impl fmt::Display for StringsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { file, detail } => write!(f, "cannot read {file}: {detail}"),
            Self::Syntax { file, detail } => write!(f, "invalid TOML in {file}: {detail}"),
            Self::NotAString { file, key } => write!(f, "{file}: value of {key} is not a string"),
        }
    }
}

impl StringsError {
    pub fn user_message(&self) -> UserMessage {
        let (key, file) = match self {
            Self::Read { file, .. } => ("manifest.error.strings-unreadable", file),
            Self::Syntax { file, .. } => ("manifest.error.strings-syntax", file),
            Self::NotAString { file, .. } => ("manifest.error.strings-not-text", file),
        };
        UserMessage::new(key).with("file", file.clone())
    }
}

impl AddonStrings {
    /// Reads every `*.toml` file of `dir`. The file stem is the locale.
    pub fn load(dir: &Path) -> Result<Self, StringsError> {
        let read_err = |detail: String| StringsError::Read {
            file: dir.display().to_string(),
            detail,
        };
        let mut by_locale = BTreeMap::new();
        for entry in std::fs::read_dir(dir).map_err(|e| read_err(e.to_string()))? {
            let path = entry.map_err(|e| read_err(e.to_string()))?.path();
            if path.extension().and_then(|e| e.to_str()) != Some("toml") {
                continue;
            }
            let Some(locale) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let file = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let text = std::fs::read_to_string(&path).map_err(|e| StringsError::Read {
                file: file.clone(),
                detail: e.to_string(),
            })?;
            let table: toml::Table =
                text.parse()
                    .map_err(|e: toml::de::Error| StringsError::Syntax {
                        file: file.clone(),
                        detail: e.to_string(),
                    })?;
            let mut strings = BTreeMap::new();
            for (key, value) in table {
                match value {
                    toml::Value::String(s) => {
                        strings.insert(key, s);
                    }
                    _ => return Err(StringsError::NotAString { file, key }),
                }
            }
            by_locale.insert(locale.to_string(), strings);
        }
        Ok(Self { by_locale })
    }

    pub fn has_locale(&self, locale: &str) -> bool {
        self.by_locale.contains_key(locale)
    }

    pub fn has_key(&self, locale: &str, key: &str) -> bool {
        self.by_locale
            .get(locale)
            .is_some_and(|t| t.contains_key(key))
    }

    /// First match along `chain`.
    pub fn resolve(&self, chain: &[String], key: &str) -> Option<&str> {
        chain
            .iter()
            .find_map(|l| self.by_locale.get(l.as_str()).and_then(|t| t.get(key)))
            .map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir_with(files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = crate::test_dir("l10n");
        for (name, body) in files {
            std::fs::write(dir.join(name), body).unwrap();
        }
        dir
    }

    #[test]
    fn chain_goes_user_then_language_then_default() {
        let chain = locale_chain(&["fr-CA".into(), "de".into()], "en");
        assert_eq!(chain, ["fr-CA", "fr", "de", "en"]);
    }

    #[test]
    fn chain_has_no_duplicates() {
        assert_eq!(
            locale_chain(&["en-US".into(), "en".into()], "en"),
            ["en-US", "en"]
        );
    }

    #[test]
    fn resolve_follows_the_chain_and_falls_back() {
        let dir = dir_with(&[
            ("en.toml", "a = \"A\"\nb = \"B\"\n"),
            ("fr.toml", "a = \"A fr\"\n"),
        ]);
        let s = AddonStrings::load(&dir).unwrap();
        let chain = locale_chain(&["fr-FR".into()], "en");
        assert_eq!(s.resolve(&chain, "a"), Some("A fr"));
        assert_eq!(s.resolve(&chain, "b"), Some("B"));
        assert_eq!(s.resolve(&chain, "c"), None);
        assert!(s.has_key("en", "b") && !s.has_key("fr", "b"));
    }

    #[test]
    fn non_string_values_and_bad_toml_are_errors() {
        let dir = dir_with(&[("en.toml", "a = 1\n")]);
        assert!(matches!(
            AddonStrings::load(&dir),
            Err(StringsError::NotAString { .. })
        ));
        let dir = dir_with(&[("en.toml", "a = \n")]);
        let err = AddonStrings::load(&dir).unwrap_err();
        assert_eq!(err.user_message().key, "manifest.error.strings-syntax");
    }

    #[test]
    fn user_message_params() {
        let m = UserMessage::new("k").with("id", "org.example.x");
        assert_eq!(m.param("id"), Some("org.example.x"));
        assert_eq!(m.param("other"), None);
    }
}
