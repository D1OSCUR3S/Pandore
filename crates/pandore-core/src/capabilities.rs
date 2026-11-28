//! Capability catalog, provided sets per OS, grants, and the check made on every
//! capability call. The catalog and the static platform table are data files.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::UserMessage;

/// Capabilities the core itself implements in this build. Only these are added
/// to the local provided set by the core; the shell reports the rest.
pub const CORE_IMPLEMENTED: &[&str] = &["storage.kv"];

const CATALOG_TOML: &str = include_str!("../data/catalog.toml");
const PLATFORMS_TOML: &str = include_str!("../data/platforms.toml");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Core,
    Shell,
    Open,
    /// A native addon takes it from the OS itself; the host provides nothing
    /// and cannot limit it. A WASM addon still needs it in the provided set.
    Os,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScopeKind {
    Hosts,
    MetricKinds,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityInfo {
    pub name: String,
    pub provider: Provider,
    pub silent: bool,
    pub scope: Option<ScopeKind>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogFile {
    capability: Vec<CapabilityInfo>,
}

/// The capabilities this release of the host knows.
#[derive(Debug)]
pub struct Catalog {
    entries: BTreeMap<String, CapabilityInfo>,
}

impl Catalog {
    pub fn builtin() -> &'static Catalog {
        static CATALOG: OnceLock<Catalog> = OnceLock::new();
        CATALOG.get_or_init(|| {
            let file: CatalogFile =
                toml::from_str(CATALOG_TOML).expect("data/catalog.toml is valid");
            let entries = file
                .capability
                .into_iter()
                .map(|c| (c.name.clone(), c))
                .collect();
            Catalog { entries }
        })
    }

    pub fn get(&self, name: &str) -> Option<&CapabilityInfo> {
        self.entries.get(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }
}

/// `<domain>.<name>`, lowercase, segments of letters, digits and `-`.
pub fn is_valid_name(name: &str) -> bool {
    let segments: Vec<&str> = name.split('.').collect();
    segments.len() == 2
        && segments.iter().all(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

pub const METRIC_KINDS: &[&str] = &["cpu", "memory", "network", "disk"];

/// Checks a scope list against the kind the capability defines. Returns the
/// error key on failure.
pub fn check_scope(kind: ScopeKind, items: &[String]) -> Result<(), &'static str> {
    if items.is_empty() {
        return Err("manifest.error.scope-empty");
    }
    let unique: BTreeSet<&String> = items.iter().collect();
    if unique.len() != items.len() {
        return Err("manifest.error.scope-duplicate");
    }
    let ok = match kind {
        ScopeKind::Hosts => items.iter().all(|h| is_plain_host(h)),
        ScopeKind::MetricKinds => items.iter().all(|k| METRIC_KINDS.contains(&k.as_str())),
    };
    if ok {
        Ok(())
    } else {
        Err("manifest.error.scope-invalid")
    }
}

/// Exact lowercase host name, no wildcard, port or IP address (Q14).
fn is_plain_host(host: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    host.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        && !labels.last().unwrap().bytes().all(|b| b.is_ascii_digit())
}

/// One capability entry of a manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityEntry {
    pub name: String,
    pub scope: Option<Vec<String>>,
    /// Addon string key: why the addon needs it.
    pub reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Os {
    Macos,
    Linux,
    Windows,
}

impl Os {
    pub const ALL: [Os; 3] = [Os::Macos, Os::Linux, Os::Windows];

    pub fn as_str(self) -> &'static str {
        match self {
            Os::Macos => "macos",
            Os::Linux => "linux",
            Os::Windows => "windows",
        }
    }

    pub fn parse(s: &str) -> Option<Os> {
        Os::ALL.into_iter().find(|o| o.as_str() == s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arch {
    Arm64,
    X86_64,
}

impl Arch {
    pub fn as_str(self) -> &'static str {
        match self {
            Arch::Arm64 => "arm64",
            Arch::X86_64 => "x86_64",
        }
    }

    pub fn parse(s: &str) -> Option<Arch> {
        [Arch::Arm64, Arch::X86_64]
            .into_iter()
            .find(|a| a.as_str() == s)
    }
}

/// What one OS provides: capability names and the host API version there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProvidedSet {
    pub api: semver::Version,
    pub capabilities: BTreeSet<String>,
}

impl ProvidedSet {
    /// The local set: what the running shell reports, plus what the core
    /// implements itself.
    pub fn local(api: semver::Version, shell_reported: &[String]) -> Self {
        let mut capabilities: BTreeSet<String> = shell_reported.iter().cloned().collect();
        capabilities.extend(CORE_IMPLEMENTED.iter().map(|s| s.to_string()));
        Self { api, capabilities }
    }

    pub fn provides(&self, name: &str) -> bool {
        self.capabilities.contains(name)
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlatformEntry {
    api: String,
    capabilities: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlatformsFile {
    #[serde(default)]
    os: BTreeMap<String, PlatformEntry>,
}

/// The static table shipped with the release, for OSes other than the local one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StaticTable {
    pub by_os: BTreeMap<Os, ProvidedSet>,
}

impl StaticTable {
    pub fn builtin() -> StaticTable {
        StaticTable::parse(PLATFORMS_TOML).expect("data/platforms.toml is valid")
    }

    pub fn parse(text: &str) -> Result<StaticTable, String> {
        let file: PlatformsFile = toml::from_str(text).map_err(|e| e.to_string())?;
        let mut by_os = BTreeMap::new();
        for (os, entry) in file.os {
            let os = Os::parse(&os).ok_or_else(|| format!("unknown os {os}"))?;
            let api = semver::Version::parse(&entry.api).map_err(|e| e.to_string())?;
            by_os.insert(
                os,
                ProvidedSet {
                    api,
                    capabilities: entry.capabilities.into_iter().collect(),
                },
            );
        }
        Ok(StaticTable { by_os })
    }
}

/// The capabilities granted to one addon, with their scopes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grants {
    pub granted: BTreeMap<String, Option<Vec<String>>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum GrantError {
    NotDeclaredOptional(String),
    RequiredCannotBeWithdrawn(String),
}

impl fmt::Display for GrantError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotDeclaredOptional(n) => {
                write!(f, "{n} is not an optional capability of this addon")
            }
            Self::RequiredCannotBeWithdrawn(n) => {
                write!(f, "{n} is required and can only be withdrawn by disabling")
            }
        }
    }
}

impl GrantError {
    pub fn user_message(&self) -> UserMessage {
        match self {
            Self::NotDeclaredOptional(n) => {
                UserMessage::new("permission.error.not-optional").with("capability", n)
            }
            Self::RequiredCannotBeWithdrawn(n) => {
                UserMessage::new("permission.error.required").with("capability", n)
            }
        }
    }
}

impl Grants {
    /// Grants from a confirmation: every required entry, every silent optional
    /// entry, and the optional entries the user turned on.
    pub fn from_confirmation(
        required: &[CapabilityEntry],
        optional: &[CapabilityEntry],
        optional_on: &[String],
        catalog: &Catalog,
    ) -> Result<Grants, GrantError> {
        for name in optional_on {
            if !optional.iter().any(|e| &e.name == name) {
                return Err(GrantError::NotDeclaredOptional(name.clone()));
            }
        }
        let silent = |e: &CapabilityEntry| catalog.get(&e.name).is_some_and(|c| c.silent);
        let granted = required
            .iter()
            .chain(
                optional
                    .iter()
                    .filter(|e| silent(e) || optional_on.contains(&e.name)),
            )
            .map(|e| (e.name.clone(), e.scope.clone()))
            .collect();
        Ok(Grants { granted })
    }

    /// Turns one optional entry on or off after installation.
    pub fn set_optional(
        &mut self,
        required: &[CapabilityEntry],
        optional: &[CapabilityEntry],
        name: &str,
        on: bool,
    ) -> Result<(), GrantError> {
        if required.iter().any(|e| e.name == name) {
            return Err(GrantError::RequiredCannotBeWithdrawn(name.to_string()));
        }
        let entry = optional
            .iter()
            .find(|e| e.name == name)
            .ok_or_else(|| GrantError::NotDeclaredOptional(name.to_string()))?;
        if on {
            self.granted.insert(entry.name.clone(), entry.scope.clone());
        } else {
            self.granted.remove(name);
        }
        Ok(())
    }

    pub fn is_granted(&self, name: &str) -> bool {
        self.granted.contains_key(name)
    }
}

/// Why a capability call is refused. "Not declared" is a bug in the addon;
/// "not granted" and "not provided" are normal conditions it must handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallRefused {
    NotDeclared,
    NotGranted,
    NotProvided,
}

/// The check made on every capability call, for every tier.
pub fn check_call(
    declared: impl IntoIterator<Item = impl AsRef<str>>,
    grants: &Grants,
    provided: &ProvidedSet,
    name: &str,
) -> Result<(), CallRefused> {
    if !declared.into_iter().any(|d| d.as_ref() == name) {
        return Err(CallRefused::NotDeclared);
    }
    if !grants.is_granted(name) {
        return Err(CallRefused::NotGranted);
    }
    if !provided.provides(name) {
        return Err(CallRefused::NotProvided);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str) -> CapabilityEntry {
        CapabilityEntry {
            name: name.into(),
            scope: None,
            reason: None,
        }
    }

    #[test]
    fn builtin_catalog_has_the_spec_entries() {
        let c = Catalog::builtin();
        assert_eq!(c.names().count(), 10);
        assert!(c.names().all(is_valid_name));
        assert!(c.get("storage.kv").unwrap().silent);
        assert!(c.get("ui.text-input").unwrap().silent);
        assert_eq!(c.get("net.http").unwrap().scope, Some(ScopeKind::Hosts));
        assert_eq!(
            c.get("system.metrics").unwrap().scope,
            Some(ScopeKind::MetricKinds)
        );
        assert!(!c.get("clipboard.write").unwrap().silent);
    }

    #[test]
    fn names() {
        for ok in ["storage.kv", "media.now-playing", "a1.b-2"] {
            assert!(is_valid_name(ok), "{ok}");
        }
        for bad in ["storage", "Storage.kv", "a.b.c", "a..b", ".a", "a_b.c", ""] {
            assert!(!is_valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn scopes() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(
            check_scope(ScopeKind::Hosts, &s(&["api.example.org"])),
            Ok(())
        );
        for bad in [
            &["*.example.org"][..],
            &["example.org:443"],
            &["10.0.0.1"],
            &["Example.org"],
            &["localhost"],
        ] {
            assert_eq!(
                check_scope(ScopeKind::Hosts, &s(bad)),
                Err("manifest.error.scope-invalid"),
                "{bad:?}"
            );
        }
        assert_eq!(
            check_scope(ScopeKind::Hosts, &[]),
            Err("manifest.error.scope-empty")
        );
        assert_eq!(
            check_scope(ScopeKind::MetricKinds, &s(&["cpu", "cpu"])),
            Err("manifest.error.scope-duplicate")
        );
        assert_eq!(
            check_scope(ScopeKind::MetricKinds, &s(&["cpu", "disk"])),
            Ok(())
        );
        assert_eq!(
            check_scope(ScopeKind::MetricKinds, &s(&["gpu"])),
            Err("manifest.error.scope-invalid")
        );
    }

    #[test]
    fn static_table_is_empty_today_and_parses_entries() {
        assert!(StaticTable::builtin().by_os.is_empty());
        let t =
            StaticTable::parse("[os.linux]\napi = \"0.1.0\"\ncapabilities = [\"storage.kv\"]\n")
                .unwrap();
        assert!(t.by_os[&Os::Linux].provides("storage.kv"));
        assert!(StaticTable::parse("[os.beos]\napi = \"0.1.0\"\ncapabilities = []\n").is_err());
    }

    #[test]
    fn local_set_adds_what_the_core_implements() {
        let p = ProvidedSet::local(semver::Version::new(0, 1, 0), &["ui.text-input".into()]);
        assert!(p.provides("storage.kv") && p.provides("ui.text-input") && !p.provides("net.http"));
    }

    #[test]
    fn grants_from_confirmation() {
        let c = Catalog::builtin();
        let req = [entry("net.http")];
        let opt = [
            entry("clipboard.write"),
            entry("ui.text-input"),
            entry("power.battery"),
        ];
        let g = Grants::from_confirmation(&req, &opt, &["power.battery".into()], c).unwrap();
        // required, silent optional, chosen optional; not the one left off.
        assert!(
            g.is_granted("net.http")
                && g.is_granted("ui.text-input")
                && g.is_granted("power.battery")
        );
        assert!(!g.is_granted("clipboard.write"));
        assert_eq!(
            Grants::from_confirmation(&req, &opt, &["net.http".into()], c),
            Err(GrantError::NotDeclaredOptional("net.http".into()))
        );
    }

    #[test]
    fn optional_grants_change_required_do_not() {
        let req = [entry("net.http")];
        let opt = [entry("clipboard.write")];
        let mut g = Grants::default();
        g.set_optional(&req, &opt, "clipboard.write", true).unwrap();
        assert!(g.is_granted("clipboard.write"));
        g.set_optional(&req, &opt, "clipboard.write", false)
            .unwrap();
        assert!(!g.is_granted("clipboard.write"));
        assert_eq!(
            g.set_optional(&req, &opt, "net.http", false),
            Err(GrantError::RequiredCannotBeWithdrawn("net.http".into()))
        );
        assert_eq!(
            g.set_optional(&req, &opt, "media.control", true)
                .unwrap_err()
                .user_message()
                .key,
            "permission.error.not-optional"
        );
    }

    #[test]
    fn call_check_order() {
        let provided = ProvidedSet::local(semver::Version::new(0, 1, 0), &[]);
        let mut g = Grants::default();
        assert_eq!(
            check_call(["storage.kv"], &g, &provided, "net.http"),
            Err(CallRefused::NotDeclared)
        );
        assert_eq!(
            check_call(["storage.kv"], &g, &provided, "storage.kv"),
            Err(CallRefused::NotGranted)
        );
        g.granted.insert("storage.kv".into(), None);
        g.granted.insert("net.http".into(), None);
        assert_eq!(
            check_call(["storage.kv"], &g, &provided, "storage.kv"),
            Ok(())
        );
        assert_eq!(
            check_call(["net.http"], &g, &provided, "net.http"),
            Err(CallRefused::NotProvided)
        );
    }
}
