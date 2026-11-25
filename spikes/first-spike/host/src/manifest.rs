//! Manifest parsing and validation, as far as docs/specs/MANIFEST.md section 2
//! allows. Errors carry a host string key, never display text.

use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use crate::strings::Strings;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub manifest_version: u32,
    pub id: String,
    pub version: String,
    pub name: String,
    pub description: Option<String>,
    pub authors: Option<Vec<String>>,
    pub license: Option<String>,
    pub homepage: Option<String>,
    pub tier: Tier,
    pub api: String,
    #[serde(default)]
    pub capabilities: Capabilities,
    pub entry: Option<Entry>,
    pub binaries: Option<Vec<Binary>>,
    pub localization: Localization,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Wasm,
    Native,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capabilities {
    #[serde(default)]
    pub required: Vec<CapabilityEntry>,
    #[serde(default)]
    pub optional: Vec<CapabilityEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityEntry {
    pub name: String,
    pub scope: Option<Vec<String>>,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub module: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binary {
    pub os: String,
    pub arch: String,
    pub path: String,
    pub entry: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Localization {
    pub default_locale: String,
    pub resources: String,
}

/// Initial catalog, spec section 3. Second field: whether it defines a scope.
const CATALOG: &[(&str, bool)] = &[
    ("storage.kv", false),
    ("storage.secret", false),
    ("net.http", true),
    ("ui.text-input", false),
    ("clipboard.write", false),
    ("system.metrics", true),
    ("power.battery", false),
    ("process.pty", false),
    ("media.now-playing", false),
    ("media.control", false),
];

/// A rejected manifest. `key` is a host string key (spec section 2,
/// "Localized string keys"); `detail` is for logs only, never shown.
#[derive(Debug, PartialEq)]
pub struct ManifestError {
    pub key: &'static str,
    pub detail: String,
}

fn err(key: &'static str, detail: impl Into<String>) -> ManifestError {
    ManifestError { key, detail: detail.into() }
}

pub struct Validated {
    pub manifest: Manifest,
    pub module_path: PathBuf,
    pub strings: Strings,
    /// Optional capabilities the host does not know (logged, spec section 2).
    pub warnings: Vec<String>,
}

/// Reads `manifest.toml` in `package` and validates it. No addon code is
/// loaded here.
pub fn load(package: &Path, locale: &str) -> Result<Validated, ManifestError> {
    let text = std::fs::read_to_string(package.join("manifest.toml"))
        .map_err(|e| err("manifest.error.unreadable", e.to_string()))?;
    let manifest: Manifest =
        toml::from_str(&text).map_err(|e| err("manifest.error.syntax", e.to_string()))?;
    validate(package, manifest, locale)
}

pub fn validate(
    package: &Path,
    m: Manifest,
    locale: &str,
) -> Result<Validated, ManifestError> {
    if m.manifest_version != 1 {
        return Err(err("manifest.error.needs-newer-pandore", "manifest_version"));
    }
    if !valid_id(&m.id) {
        return Err(err("manifest.error.bad-id", m.id.clone()));
    }
    semver::Version::parse(&m.version).map_err(|e| err("manifest.error.bad-version", e.to_string()))?;
    check_api(&m.api)?;

    if let Some(license) = &m.license {
        // shortcut: only checks it is non-empty, not a full SPDX parser; add one if kept.
        if license.trim().is_empty() {
            return Err(err("manifest.error.bad-license", "empty"));
        }
    }
    if let Some(home) = &m.homepage {
        if !home.starts_with("https://") {
            return Err(err("manifest.error.bad-homepage", home.clone()));
        }
    }

    let mut warnings = Vec::new();
    check_capabilities(&m.capabilities, &mut warnings)?;

    let module_path = match m.tier {
        Tier::Wasm => {
            if m.binaries.is_some() {
                return Err(err("manifest.error.tier-fields", "binaries on a wasm addon"));
            }
            let entry = m
                .entry
                .as_ref()
                .ok_or_else(|| err("manifest.error.tier-fields", "missing entry.module"))?;
            inside_package(package, &entry.module, false)?
        }
        Tier::Native => {
            // The native addon contract is open (Step 6). The spike rejects it.
            return Err(err("manifest.error.native-unsupported", "native tier"));
        }
    };

    if !valid_locale(&m.localization.default_locale) {
        return Err(err("manifest.error.bad-locale", m.localization.default_locale.clone()));
    }
    let resources = inside_package(package, &m.localization.resources, true)?;
    let strings = Strings::load(&resources, &m.localization.default_locale, locale)?;

    let mut keys = vec![m.name.as_str()];
    keys.extend(m.description.as_deref());
    for c in m.capabilities.required.iter().chain(&m.capabilities.optional) {
        keys.extend(c.reason.as_deref());
    }
    for key in keys {
        if !strings.has_default(key) {
            return Err(err("manifest.error.missing-string", key));
        }
    }

    Ok(Validated { manifest: m, module_path, strings, warnings })
}

/// Reverse-domain, lowercase, at least two segments of letters, digits and `-`,
/// at most 128 characters.
fn valid_id(id: &str) -> bool {
    let segments: Vec<&str> = id.split('.').collect();
    id.len() <= 128
        && segments.len() >= 2
        && segments.iter().all(|s| {
            !s.is_empty()
                && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
}

/// Shortcut: checks the BCP 47 shape only (alphanumeric subtags joined by `-`),
/// not the registry. Use a real parser if kept.
fn valid_locale(tag: &str) -> bool {
    !tag.is_empty()
        && tag
            .split('-')
            .all(|s| (1..=8).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// `api` must be a semver range bounded below the next major version, and must
/// accept this host's API version.
fn check_api(api: &str) -> Result<(), ManifestError> {
    let req = semver::VersionReq::parse(api).map_err(|e| err("manifest.error.bad-api", e.to_string()))?;
    let lowest_major = req.comparators.iter().map(|c| c.major).min().unwrap_or(0);
    let next_major = semver::Version::new(lowest_major + 1, 0, 0);
    if req.matches(&next_major) || req.comparators.is_empty() {
        return Err(err("manifest.error.api-unbounded", api));
    }
    if !req.matches(&crate::HOST_API) {
        return Err(err("manifest.error.api-mismatch", api));
    }
    Ok(())
}

fn check_capabilities(c: &Capabilities, warnings: &mut Vec<String>) -> Result<(), ManifestError> {
    for entry in &c.required {
        match CATALOG.iter().find(|(n, _)| *n == entry.name) {
            None => return Err(err("manifest.error.needs-newer-pandore", entry.name.clone())),
            Some((_, scoped)) => check_scope(entry, *scoped)?,
        }
        if c.optional.iter().any(|o| o.name == entry.name) {
            return Err(err("manifest.error.capability-twice", entry.name.clone()));
        }
    }
    for entry in &c.optional {
        match CATALOG.iter().find(|(n, _)| *n == entry.name) {
            None => warnings.push(format!("unknown optional capability {}", entry.name)),
            Some((_, scoped)) => check_scope(entry, *scoped)?,
        }
    }
    Ok(())
}

/// Shortcut: checks presence of a scope only, not its values (hosts, metric
/// kinds). The spec defines the values per capability; add that if kept.
fn check_scope(entry: &CapabilityEntry, scoped: bool) -> Result<(), ManifestError> {
    if entry.scope.is_some() != scoped {
        return Err(err("manifest.error.bad-scope", entry.name.clone()));
    }
    Ok(())
}

/// Relative path, no parent or root segments, exists inside the package.
fn inside_package(package: &Path, rel: &str, dir: bool) -> Result<PathBuf, ManifestError> {
    let p = Path::new(rel);
    if !p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err(err("manifest.error.bad-path", rel));
    }
    let full = package.join(p);
    let ok = if dir { full.is_dir() } else { full.is_file() };
    if !ok {
        return Err(err("manifest.error.missing-file", rel));
    }
    // Rejects a symlink that leads outside the package.
    let canon = full.canonicalize().map_err(|e| err("manifest.error.missing-file", e.to_string()))?;
    let root = package.canonicalize().map_err(|e| err("manifest.error.unreadable", e.to_string()))?;
    if !canon.starts_with(&root) {
        return Err(err("manifest.error.bad-path", rel));
    }
    Ok(canon)
}
