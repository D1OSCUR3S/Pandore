//! Addon strings. Spike choice, not in the spec: one flat TOML file per locale,
//! `<resources>/<locale>.toml`, mapping keys to text.

use std::collections::HashMap;
use std::path::Path;

use crate::manifest::ManifestError;

pub struct Strings {
    /// Lookup order (spec section 2): user locale, its language, default.
    layers: Vec<HashMap<String, String>>,
}

impl Strings {
    pub fn load(dir: &Path, default_locale: &str, user_locale: &str) -> Result<Self, ManifestError> {
        let default = read(dir, default_locale)?.ok_or_else(|| ManifestError {
            key: "manifest.error.missing-default-locale",
            detail: default_locale.to_string(),
        })?;
        let mut layers = Vec::new();
        let language = user_locale.split(['-', '_']).next().unwrap_or("");
        for tag in [user_locale.replace('_', "-").as_str(), language] {
            if !tag.is_empty() && tag != default_locale {
                if let Some(t) = read(dir, tag)? {
                    layers.push(t);
                }
            }
        }
        layers.push(default);
        Ok(Strings { layers })
    }

    pub fn has_default(&self, key: &str) -> bool {
        self.layers.last().is_some_and(|d| d.contains_key(key))
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.layers.iter().find_map(|l| l.get(key)).map(String::as_str)
    }
}

fn read(dir: &Path, tag: &str) -> Result<Option<HashMap<String, String>>, ManifestError> {
    // Tags come from the manifest (validated shape) or the shell; keep them
    // from escaping the directory anyway.
    if !tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Ok(None);
    }
    let path = dir.join(format!("{tag}.toml"));
    let Ok(text) = std::fs::read_to_string(&path) else { return Ok(None) };
    toml::from_str(&text).map(Some).map_err(|e| ManifestError {
        key: "manifest.error.bad-strings",
        detail: e.to_string(),
    })
}
