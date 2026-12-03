//! Manifest parsing and validation, docs/specs/MANIFEST.md section 2.
//!
//! The whole manifest is checked before anything is shown to the user and
//! before any addon code is read. Every problem is collected, each with the
//! field it concerns and a localization key.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};

use crate::UserMessage;
use crate::addon_settings::{
    MAX_SETTINGS, SettingDecl, SettingKind, SettingOption, is_valid_setting_id,
};
use crate::capabilities::{Arch, CapabilityEntry, Catalog, Os, check_scope, is_valid_name};
use crate::l10n::AddonStrings;
use crate::wings::{MAX_WINGS, WingDecl, WingPlace};

/// File name of the manifest inside a package (docs/DECISIONS.md, "Addon
/// specification").
pub const MANIFEST_FILE: &str = "manifest.toml";

/// Highest `manifest_version` this host knows.
pub const MANIFEST_VERSION: i64 = 1;

/// Largest icon file accepted, in bytes. The shell parses it as SVG.
pub const MAX_ICON_BYTES: u64 = 64 * 1024;

/// Host API version for addons: the Pandore version (docs/DECISIONS.md,
/// "Core rules from Step 3").
pub fn host_api() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("workspace version is semver")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Wasm,
    Native,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeBinary {
    pub os: Os,
    pub arch: Arch,
    pub path: String,
    pub entry: String,
}

/// A validated manifest. Fields hold what the author declared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub manifest_version: i64,
    pub id: String,
    pub version: Version,
    /// Addon string key.
    pub name: String,
    /// Addon string key, shown on the addon page.
    pub description: String,
    pub authors: Vec<String>,
    pub license: Option<String>,
    pub homepage: Option<String>,
    /// Path of the monochrome SVG icon inside the package.
    pub icon: String,
    pub tier: Tier,
    pub api: VersionReq,
    pub required: Vec<CapabilityEntry>,
    pub optional: Vec<CapabilityEntry>,
    pub entry_module: Option<String>,
    pub binaries: Vec<NativeBinary>,
    /// Settings the user can change, each with its default.
    pub settings: Vec<SettingDecl>,
    /// What the addon can show beside the notch.
    pub wings: Vec<WingDecl>,
    pub default_locale: String,
    pub resources: String,
}

impl Manifest {
    pub fn declared(&self) -> impl Iterator<Item = &str> {
        self.required
            .iter()
            .chain(&self.optional)
            .map(|e| e.name.as_str())
    }

    pub fn api_satisfied_by(&self, host: &Version) -> bool {
        self.api.matches(host)
    }
}

/// A manifest with its addon strings, and warnings for the log.
#[derive(Clone, Debug)]
pub struct Validated {
    pub manifest: Manifest,
    pub strings: AddonStrings,
    /// Developer-facing warnings, for example an unknown optional capability.
    pub warnings: Vec<String>,
}

/// One problem found in a manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestIssue {
    pub field: String,
    pub message: UserMessage,
}

impl fmt::Display for ManifestIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.field, self.message.key)
    }
}

/// Reads and validates `<package>/manifest.toml`.
pub fn load(package: &Path, catalog: &Catalog) -> Result<Validated, Vec<ManifestIssue>> {
    let path = package.join(MANIFEST_FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => validate(&text, package, catalog),
        Err(e) => Err(vec![
            issue(MANIFEST_FILE, "manifest.error.unreadable").with_detail(e.to_string()),
        ]),
    }
}

/// Validates manifest text for the package at `package`.
pub fn validate(
    text: &str,
    package: &Path,
    catalog: &Catalog,
) -> Result<Validated, Vec<ManifestIssue>> {
    let root: toml::Table = match text.parse() {
        Ok(t) => t,
        Err(e) => {
            let e: toml::de::Error = e;
            return Err(vec![
                issue(MANIFEST_FILE, "manifest.error.syntax").with_detail(e.message().to_string()),
            ]);
        }
    };
    let mut c = Checker {
        issues: Vec::new(),
        warnings: Vec::new(),
    };

    // The format version decides which fields exist, so it comes first.
    let manifest_version = match root.get("manifest_version") {
        Some(toml::Value::Integer(v)) if *v > MANIFEST_VERSION => {
            return Err(vec![
                issue("manifest_version", "manifest.error.needs-newer-pandore")
                    .with_param("version", v.to_string()),
            ]);
        }
        Some(toml::Value::Integer(v)) if *v >= 1 => *v,
        Some(_) => {
            return Err(vec![issue(
                "manifest_version",
                "manifest.error.invalid-manifest-version",
            )]);
        }
        None => {
            return Err(vec![issue(
                "manifest_version",
                "manifest.error.missing-field",
            )]);
        }
    };

    let mut t = Fields::new(&root, "");
    t.take("manifest_version");
    let id = t.string(&mut c, "id", true);
    if let Some(id) = &id
        && !is_valid_id(id)
    {
        c.push(issue("id", "manifest.error.invalid-id"));
    }
    let version = t
        .string(&mut c, "version", true)
        .and_then(|v| match Version::parse(&v) {
            Ok(v) => Some(v),
            Err(_) => c.none(issue("version", "manifest.error.invalid-version")),
        });
    let name = t.string(&mut c, "name", true);
    let description = t.string(&mut c, "description", true);
    let authors = t.string_list(&mut c, "authors").unwrap_or_default();
    let license = t.string(&mut c, "license", false);
    if let Some(l) = &license
        && !is_spdx_expression(l)
    {
        c.push(issue("license", "manifest.error.invalid-license"));
    }
    let homepage = t.string(&mut c, "homepage", false);
    if let Some(h) = &homepage
        && !is_https_url(h)
    {
        c.push(issue("homepage", "manifest.error.invalid-homepage"));
    }
    let icon = t.string(&mut c, "icon", true);
    let tier = t
        .string(&mut c, "tier", true)
        .and_then(|s| match s.as_str() {
            "wasm" => Some(Tier::Wasm),
            "native" => Some(Tier::Native),
            _ => c.none(issue("tier", "manifest.error.invalid-tier")),
        });
    let api = t
        .string(&mut c, "api", true)
        .and_then(|s| match VersionReq::parse(&s) {
            Ok(req) if has_upper_bound(&req) => Some(req),
            Ok(_) => c.none(issue("api", "manifest.error.api-unbounded")),
            Err(_) => c.none(issue("api", "manifest.error.invalid-api")),
        });

    let (mut required, mut optional) = (Vec::new(), Vec::new());
    if let Some(caps) = t.table(&mut c, "capabilities", false) {
        let mut ct = Fields::new(caps, "capabilities");
        required = ct.entries(&mut c, "required");
        optional = ct.entries(&mut c, "optional");
        ct.finish(&mut c);
    }

    let mut entry_module = None;
    if let Some(entry) = t.table(&mut c, "entry", false) {
        let mut et = Fields::new(entry, "entry");
        entry_module = et.string(&mut c, "module", false);
        et.finish(&mut c);
    }
    let binaries = t.binaries(&mut c);
    let settings = t.settings(&mut c);
    let wings = t.wings(&mut c);

    let mut default_locale = None;
    let mut resources = None;
    if let Some(loc) = t.table(&mut c, "localization", true) {
        let mut lt = Fields::new(loc, "localization");
        default_locale = lt.string(&mut c, "default_locale", true);
        resources = lt.string(&mut c, "resources", true);
        lt.finish(&mut c);
    }
    t.finish(&mut c);

    // Capability entries: names, scopes, duplicates, unknown names.
    let mut seen = BTreeSet::new();
    for (list, entries) in [("required", &required), ("optional", &optional)] {
        for (i, e) in entries.iter().enumerate() {
            let field = format!("capabilities.{list}[{i}]");
            if !is_valid_name(&e.name) {
                c.push(issue(
                    &format!("{field}.name"),
                    "manifest.error.invalid-capability-name",
                ));
                continue;
            }
            if !seen.insert(e.name.clone()) {
                c.push(
                    issue(
                        &format!("{field}.name"),
                        "manifest.error.duplicate-capability",
                    )
                    .with_param("capability", &e.name),
                );
            }
            match catalog.get(&e.name) {
                Some(info) => match (info.scope, &e.scope) {
                    (Some(kind), Some(items)) => {
                        if let Err(key) = check_scope(kind, items) {
                            c.push(issue(&format!("{field}.scope"), key));
                        }
                    }
                    (Some(_), None) => c.push(issue(
                        &format!("{field}.scope"),
                        "manifest.error.scope-missing",
                    )),
                    (None, Some(_)) => c.push(issue(
                        &format!("{field}.scope"),
                        "manifest.error.scope-not-allowed",
                    )),
                    (None, None) => {}
                },
                // Unknown required: the badge says "needs a newer Pandore".
                None if list == "optional" => c.warnings.push(format!(
                    "unknown optional capability {}, treated as unavailable",
                    e.name
                )),
                None => {}
            }
        }
    }

    // Tier-specific fields.
    match tier {
        Some(Tier::Wasm) => {
            if entry_module.is_none() {
                c.push(issue("entry.module", "manifest.error.missing-field"));
            }
            if binaries.is_some() {
                c.push(issue("binaries", "manifest.error.field-not-for-tier"));
            }
        }
        Some(Tier::Native) => {
            if entry_module.is_some() {
                c.push(issue("entry.module", "manifest.error.field-not-for-tier"));
            }
            match &binaries {
                None => c.push(issue("binaries", "manifest.error.missing-field")),
                Some((_, 0)) => c.push(issue("binaries", "manifest.error.no-binaries")),
                _ => {}
            }
        }
        None => {}
    }
    let binaries = binaries.map(|(b, _)| b).unwrap_or_default();
    let mut pairs = BTreeSet::new();
    for (i, b) in binaries.iter().enumerate() {
        if !pairs.insert((b.os, b.arch)) {
            c.push(issue(
                &format!("binaries[{i}]"),
                "manifest.error.duplicate-binary",
            ));
        }
    }

    // Paths.
    let canonical_root = package.canonicalize().ok();
    if let Some(m) = &entry_module {
        c.check_path(
            package,
            canonical_root.as_deref(),
            "entry.module",
            m,
            PathKind::File,
        );
    }
    if let Some(i) = &icon
        && c.check_path(
            package,
            canonical_root.as_deref(),
            "icon",
            i,
            PathKind::File,
        )
    {
        let small = std::fs::metadata(package.join(i)).is_ok_and(|m| m.len() <= MAX_ICON_BYTES);
        if !i.ends_with(".svg") || !small {
            c.push(issue("icon", "manifest.error.invalid-icon"));
        }
    }
    for (i, b) in binaries.iter().enumerate() {
        c.check_path(
            package,
            canonical_root.as_deref(),
            &format!("binaries[{i}].path"),
            &b.path,
            PathKind::File,
        );
    }

    // Localization and the keys the manifest references.
    if let Some(l) = &default_locale
        && !is_bcp47(l)
    {
        c.push(issue(
            "localization.default_locale",
            "manifest.error.invalid-locale",
        ));
    }
    let mut strings = None;
    if let Some(r) = &resources
        && c.check_path(
            package,
            canonical_root.as_deref(),
            "localization.resources",
            r,
            PathKind::Dir,
        )
    {
        match AddonStrings::load(&package.join(r)) {
            Ok(s) => strings = Some(s),
            Err(e) => c.push(ManifestIssue {
                field: "localization.resources".into(),
                message: e.user_message(),
            }),
        }
    }
    let strings_loaded = strings.is_some();
    let strings = strings.unwrap_or_default();
    let locale_ok = default_locale.as_deref().is_some_and(is_bcp47);
    if let (Some(locale), true, true) = (&default_locale, strings_loaded, locale_ok) {
        if !strings.has_locale(locale) {
            c.push(
                issue(
                    "localization.resources",
                    "manifest.error.default-locale-missing",
                )
                .with_param("locale", locale),
            );
        } else {
            let mut keys: Vec<(String, &String)> = Vec::new();
            keys.extend(name.iter().map(|k| ("name".to_string(), k)));
            keys.extend(description.iter().map(|k| ("description".to_string(), k)));
            for (list, entries) in [("required", &required), ("optional", &optional)] {
                for (i, e) in entries.iter().enumerate() {
                    if let Some(r) = &e.reason {
                        keys.push((format!("capabilities.{list}[{i}].reason"), r));
                    }
                }
            }
            for (i, d) in settings.iter().enumerate() {
                keys.push((format!("settings[{i}].title"), &d.title));
                if let SettingKind::Choice { options } = &d.kind {
                    for (j, o) in options.iter().enumerate() {
                        keys.push((format!("settings[{i}].options[{j}].title"), &o.title));
                    }
                }
            }
            for (i, w) in wings.iter().enumerate() {
                keys.push((format!("wings[{i}].name"), &w.name));
            }
            for (field, key) in keys {
                if !strings.has_key(locale, key) {
                    c.push(issue(&field, "manifest.error.missing-string").with_param("key", key));
                }
            }
        }
    }

    if !c.issues.is_empty() {
        return Err(c.issues);
    }
    // Every Option below is Some: a None would have pushed an issue.
    let manifest = Manifest {
        manifest_version,
        id: id.unwrap(),
        version: version.unwrap(),
        name: name.unwrap(),
        description: description.unwrap(),
        authors,
        license,
        homepage,
        icon: icon.unwrap(),
        tier: tier.unwrap(),
        api: api.unwrap(),
        required,
        optional,
        entry_module,
        binaries,
        settings,
        wings,
        default_locale: default_locale.unwrap(),
        resources: resources.unwrap(),
    };
    Ok(Validated {
        manifest,
        strings,
        warnings: c.warnings,
    })
}

fn issue(field: &str, key: &str) -> ManifestIssue {
    ManifestIssue {
        field: field.to_string(),
        message: UserMessage::new(key).with("field", field),
    }
}

impl ManifestIssue {
    fn with_param(mut self, name: &str, value: impl Into<String>) -> Self {
        self.message = self.message.with(name, value);
        self
    }

    /// Developer detail, for example the TOML parser's message.
    fn with_detail(self, detail: String) -> Self {
        self.with_param("detail", detail)
    }
}

struct Checker {
    issues: Vec<ManifestIssue>,
    warnings: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PathKind {
    File,
    Dir,
}

impl Checker {
    fn push(&mut self, i: ManifestIssue) {
        self.issues.push(i);
    }

    fn none<T>(&mut self, i: ManifestIssue) -> Option<T> {
        self.issues.push(i);
        None
    }

    /// Relative, inside the package (also after resolving links), and existing.
    fn check_path(
        &mut self,
        package: &Path,
        root: Option<&Path>,
        field: &str,
        value: &str,
        kind: PathKind,
    ) -> bool {
        let rel = Path::new(value);
        let lexically_ok = !value.is_empty()
            && !value.contains('\\')
            && rel.components().all(|c| matches!(c, Component::Normal(_)));
        if !lexically_ok {
            self.push(issue(field, "manifest.error.invalid-path"));
            return false;
        }
        let full: PathBuf = package.join(rel);
        let resolved = full.canonicalize().ok();
        let inside = match (root, &resolved) {
            (Some(root), Some(p)) => p.starts_with(root),
            _ => false,
        };
        let right_kind = match kind {
            PathKind::File => full.is_file(),
            PathKind::Dir => full.is_dir(),
        };
        if resolved.is_none() || !right_kind {
            self.push(issue(field, "manifest.error.path-not-found"));
            false
        } else if !inside {
            self.push(issue(field, "manifest.error.invalid-path"));
            false
        } else {
            true
        }
    }
}

/// Fields of one table, with the keys already taken, so the rest can be
/// reported as unknown.
struct Fields<'a> {
    table: &'a toml::Table,
    prefix: String,
    taken: BTreeSet<String>,
}

impl<'a> Fields<'a> {
    fn new(table: &'a toml::Table, prefix: &str) -> Self {
        Self {
            table,
            prefix: prefix.to_string(),
            taken: BTreeSet::new(),
        }
    }

    fn path(&self, key: &str) -> String {
        if self.prefix.is_empty() {
            key.to_string()
        } else {
            format!("{}.{key}", self.prefix)
        }
    }

    fn take(&mut self, key: &str) -> Option<&'a toml::Value> {
        self.taken.insert(key.to_string());
        self.table.get(key)
    }

    fn string(&mut self, c: &mut Checker, key: &str, required: bool) -> Option<String> {
        let path = self.path(key);
        match self.take(key) {
            Some(toml::Value::String(s)) => Some(s.clone()),
            Some(_) => c.none(issue(&path, "manifest.error.wrong-type")),
            None if required => c.none(issue(&path, "manifest.error.missing-field")),
            None => None,
        }
    }

    fn string_list(&mut self, c: &mut Checker, key: &str) -> Option<Vec<String>> {
        let path = self.path(key);
        match self.take(key) {
            Some(toml::Value::Array(items)) => {
                let strings: Option<Vec<String>> = items
                    .iter()
                    .map(|v| v.as_str().map(str::to_string))
                    .collect();
                strings.or_else(|| c.none(issue(&path, "manifest.error.wrong-type")))
            }
            Some(_) => c.none(issue(&path, "manifest.error.wrong-type")),
            None => None,
        }
    }

    fn table(&mut self, c: &mut Checker, key: &str, required: bool) -> Option<&'a toml::Table> {
        let path = self.path(key);
        match self.take(key) {
            Some(toml::Value::Table(t)) => Some(t),
            Some(_) => c.none(issue(&path, "manifest.error.wrong-type")),
            None if required => c.none(issue(&path, "manifest.error.missing-field")),
            None => None,
        }
    }

    fn tables(&mut self, c: &mut Checker, key: &str) -> Option<Vec<(String, &'a toml::Table)>> {
        let path = self.path(key);
        match self.take(key) {
            Some(toml::Value::Array(items)) => {
                let mut out = Vec::new();
                for (i, v) in items.iter().enumerate() {
                    match v {
                        toml::Value::Table(t) => out.push((format!("{path}[{i}]"), t)),
                        _ => c.push(issue(&format!("{path}[{i}]"), "manifest.error.wrong-type")),
                    }
                }
                Some(out)
            }
            Some(_) => c.none(issue(&path, "manifest.error.wrong-type")),
            None => None,
        }
    }

    fn entries(&mut self, c: &mut Checker, key: &str) -> Vec<CapabilityEntry> {
        let mut out = Vec::new();
        for (path, t) in self.tables(c, key).unwrap_or_default() {
            let mut f = Fields::new(t, &path);
            let name = f.string(c, "name", true);
            let scope = f.string_list(c, "scope");
            let reason = f.string(c, "reason", false);
            f.finish(c);
            if let Some(name) = name {
                out.push(CapabilityEntry {
                    name,
                    scope,
                    reason,
                });
            }
        }
        out
    }

    /// The valid `[[settings]]` entries. Each needs an `id`, a `title` key, a
    /// `kind` and a `default` the kind accepts.
    fn settings(&mut self, c: &mut Checker) -> Vec<SettingDecl> {
        let tables = self.tables(c, "settings").unwrap_or_default();
        if tables.len() > MAX_SETTINGS {
            c.push(issue("settings", "manifest.error.too-many-settings"));
        }
        let mut out: Vec<SettingDecl> = Vec::new();
        for (path, t) in tables {
            let mut f = Fields::new(t, &path);
            let id = f.string(c, "id", true);
            let title = f.string(c, "title", true);
            let default = f.take("default").and_then(|v| match v {
                toml::Value::Boolean(b) => Some(serde_json::Value::Bool(*b)),
                toml::Value::Integer(i) => Some((*i).into()),
                toml::Value::Float(x) => serde_json::Number::from_f64(*x).map(Into::into),
                toml::Value::String(s) => Some(s.clone().into()),
                _ => None,
            });
            let kind = match f.string(c, "kind", true).as_deref() {
                Some("toggle") => Some(SettingKind::Toggle),
                Some("text") => Some(SettingKind::Text),
                Some("font") => Some(SettingKind::Font),
                Some("number") => f.number_kind(c),
                Some("choice") => f.choice_kind(c),
                Some(_) => c.none(issue(
                    &format!("{path}.kind"),
                    "manifest.error.invalid-setting-kind",
                )),
                None => None,
            };
            let had_default = t.contains_key("default");
            f.finish(c);
            if let Some(id) = &id {
                if !is_valid_setting_id(id) {
                    c.push(issue(
                        &format!("{path}.id"),
                        "manifest.error.invalid-setting-id",
                    ));
                } else if out.iter().any(|d| &d.id == id) {
                    c.push(issue(
                        &format!("{path}.id"),
                        "manifest.error.duplicate-setting",
                    ));
                }
            }
            let (Some(id), Some(title), Some(kind)) = (id, title, kind) else {
                continue;
            };
            let Some(default) = default else {
                let key = if had_default {
                    "manifest.error.invalid-setting-default"
                } else {
                    "manifest.error.missing-field"
                };
                c.push(issue(&format!("{path}.default"), key));
                continue;
            };
            let decl = SettingDecl {
                id,
                title,
                kind,
                default,
            };
            if !decl.accepts(&decl.default) {
                c.push(issue(
                    &format!("{path}.default"),
                    "manifest.error.invalid-setting-default",
                ));
                continue;
            }
            out.push(decl);
        }
        out
    }

    /// The valid `[[wings]]` entries: an `id`, a `name` key, a `size` of 1 to
    /// 3 slots, `conditional`, and a `place` the wing fits in.
    fn wings(&mut self, c: &mut Checker) -> Vec<WingDecl> {
        let tables = self.tables(c, "wings").unwrap_or_default();
        if tables.len() > MAX_WINGS {
            c.push(issue("wings", "manifest.error.too-many-wings"));
        }
        let mut out: Vec<WingDecl> = Vec::new();
        for (path, t) in tables {
            let mut f = Fields::new(t, &path);
            let id = f.string(c, "id", true);
            let name = f.string(c, "name", true);
            let size = match f.take("size") {
                Some(toml::Value::Integer(n @ 1..=3)) => Some(*n as u8),
                Some(_) => c.none(issue(
                    &format!("{path}.size"),
                    "manifest.error.invalid-wing-size",
                )),
                None => c.none(issue(
                    &format!("{path}.size"),
                    "manifest.error.missing-field",
                )),
            };
            let conditional = match f.take("conditional") {
                Some(toml::Value::Boolean(b)) => *b,
                Some(_) => {
                    c.push(issue(
                        &format!("{path}.conditional"),
                        "manifest.error.wrong-type",
                    ));
                    false
                }
                None => false,
            };
            let place = f.string(c, "place", false);
            f.finish(c);
            if let Some(id) = &id {
                if !is_valid_setting_id(id) {
                    c.push(issue(
                        &format!("{path}.id"),
                        "manifest.error.invalid-wing-id",
                    ));
                } else if out.iter().any(|w| &w.id == id) {
                    c.push(issue(
                        &format!("{path}.id"),
                        "manifest.error.duplicate-wing",
                    ));
                }
            }
            let place = match place.map(|p| p.parse::<WingPlace>()) {
                Some(Ok(p)) if size.is_none_or(|n| p.fits(n)) => Some(p),
                Some(_) => {
                    c.push(issue(
                        &format!("{path}.place"),
                        "manifest.error.invalid-wing-place",
                    ));
                    None
                }
                None => None,
            };
            if let (Some(id), Some(name), Some(size)) = (id, name, size) {
                out.push(WingDecl {
                    id,
                    name,
                    size,
                    conditional,
                    place,
                });
            }
        }
        out
    }

    /// `min` and `max` (numbers, `min < max`) and an optional positive `step`.
    fn number_kind(&mut self, c: &mut Checker) -> Option<SettingKind> {
        let mut num =
            |c: &mut Checker, key: &str, required: bool| -> Option<Option<serde_json::Number>> {
                let path = self.path(key);
                match self.take(key) {
                    Some(toml::Value::Integer(i)) => Some(Some((*i).into())),
                    Some(toml::Value::Float(x)) => serde_json::Number::from_f64(*x)
                        .map(Some)
                        .or_else(|| c.none(issue(&path, "manifest.error.wrong-type"))),
                    Some(_) => c.none(issue(&path, "manifest.error.wrong-type")),
                    None if required => c.none(issue(&path, "manifest.error.missing-field")),
                    None => Some(None),
                }
            };
        let (min, max, step) = (
            num(c, "min", true),
            num(c, "max", true),
            num(c, "step", false),
        );
        let (Some(Some(min)), Some(Some(max)), Some(step)) = (min, max, step) else {
            return None;
        };
        // JSON numbers are finite, so plain comparisons hold.
        let f = |n: &serde_json::Number| n.as_f64().unwrap_or(0.0);
        if f(&min) >= f(&max) || step.as_ref().is_some_and(|s| f(s) <= 0.0) {
            return c.none(issue(
                &self.path("min"),
                "manifest.error.invalid-setting-range",
            ));
        }
        Some(SettingKind::Number { min, max, step })
    }

    /// `options`: at least one `{ value, title }`, values unique.
    fn choice_kind(&mut self, c: &mut Checker) -> Option<SettingKind> {
        let path = self.path("options");
        let mut options: Vec<SettingOption> = Vec::new();
        for (opath, t) in self.tables(c, "options").unwrap_or_default() {
            let mut f = Fields::new(t, &opath);
            let value = f.string(c, "value", true);
            let title = f.string(c, "title", true);
            f.finish(c);
            if let (Some(value), Some(title)) = (value, title) {
                if options.iter().any(|o| o.value == value) {
                    c.push(issue(
                        &format!("{opath}.value"),
                        "manifest.error.duplicate-setting",
                    ));
                }
                options.push(SettingOption { value, title });
            }
        }
        if options.is_empty() {
            return c.none(issue(&path, "manifest.error.missing-field"));
        }
        Some(SettingKind::Choice { options })
    }

    /// The valid binaries, and how many entries were declared.
    fn binaries(&mut self, c: &mut Checker) -> Option<(Vec<NativeBinary>, usize)> {
        let tables = self.tables(c, "binaries")?;
        let declared = tables.len();
        let mut out = Vec::new();
        for (path, t) in tables {
            let mut f = Fields::new(t, &path);
            let os = f.string(c, "os", true).and_then(|s| {
                Os::parse(&s)
                    .or_else(|| c.none(issue(&format!("{path}.os"), "manifest.error.invalid-os")))
            });
            let arch = f.string(c, "arch", true).and_then(|s| {
                Arch::parse(&s).or_else(|| {
                    c.none(issue(
                        &format!("{path}.arch"),
                        "manifest.error.invalid-arch",
                    ))
                })
            });
            let bin_path = f.string(c, "path", true);
            let entry = f.string(c, "entry", true);
            f.finish(c);
            if let (Some(os), Some(arch), Some(path), Some(entry)) = (os, arch, bin_path, entry) {
                out.push(NativeBinary {
                    os,
                    arch,
                    path,
                    entry,
                });
            }
        }
        Some((out, declared))
    }

    fn finish(self, c: &mut Checker) {
        for key in self.table.keys() {
            if !self.taken.contains(key) {
                c.push(issue(&self.path(key), "manifest.error.unknown-field"));
            }
        }
    }
}

/// Reverse-domain, lowercase, at least two segments of letters, digits and `-`,
/// at most 128 characters.
pub fn is_valid_id(id: &str) -> bool {
    let segments: Vec<&str> = id.split('.').collect();
    id.len() <= 128
        && segments.len() >= 2
        && segments.iter().all(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// `api` must not match the next major after the lowest version it names, or
/// the next minor when that version is 0.x (Q2, Q18).
fn has_upper_bound(req: &VersionReq) -> bool {
    let lowest = req
        .comparators
        .iter()
        .map(|c| (c.major, c.minor.unwrap_or(0), c.patch.unwrap_or(0)))
        .min();
    let Some((major, minor, _)) = lowest else {
        return false;
    };
    let next = if major > 0 {
        Version::new(major + 1, 0, 0)
    } else {
        Version::new(0, minor + 1, 0)
    };
    !req.matches(&next)
}

/// SPDX license expression syntax: identifiers joined by AND and OR, with WITH
/// exceptions and parentheses. Identifiers are not checked against the SPDX
/// list (Q15).
pub fn is_spdx_expression(s: &str) -> bool {
    let spaced = s.replace('(', " ( ").replace(')', " ) ");
    let tokens: Vec<&str> = spaced.split_whitespace().collect();
    let mut pos = 0;
    spdx_expr(&tokens, &mut pos) && pos == tokens.len()
}

fn spdx_id(t: &str) -> bool {
    let core = t.strip_suffix('+').unwrap_or(t);
    !core.is_empty()
        && !matches!(core, "AND" | "OR" | "WITH")
        && core
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
}

fn spdx_expr(tokens: &[&str], pos: &mut usize) -> bool {
    if !spdx_term(tokens, pos) {
        return false;
    }
    while matches!(tokens.get(*pos), Some(&"AND") | Some(&"OR")) {
        *pos += 1;
        if !spdx_term(tokens, pos) {
            return false;
        }
    }
    true
}

fn spdx_term(tokens: &[&str], pos: &mut usize) -> bool {
    match tokens.get(*pos) {
        Some(&"(") => {
            *pos += 1;
            if !spdx_expr(tokens, pos) || tokens.get(*pos) != Some(&")") {
                return false;
            }
            *pos += 1;
            true
        }
        Some(t) if spdx_id(t) => {
            *pos += 1;
            if tokens.get(*pos) == Some(&"WITH") {
                *pos += 1;
                match tokens.get(*pos) {
                    Some(e) if spdx_id(e) && !e.ends_with('+') => *pos += 1,
                    _ => return false,
                }
            }
            true
        }
        _ => false,
    }
}

/// `https://` followed by a non-empty host, no whitespace (Q15).
pub fn is_https_url(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty() && !s.chars().any(char::is_whitespace)
}

/// BCP 47 well-formedness for the common forms: language, script, region,
/// variants, extensions, private use. Not checked against the registry (Q15).
pub fn is_bcp47(tag: &str) -> bool {
    let subtags: Vec<&str> = tag.split('-').collect();
    if subtags
        .iter()
        .any(|s| s.is_empty() || s.len() > 8 || !s.bytes().all(|b| b.is_ascii_alphanumeric()))
    {
        return false;
    }
    let alpha = |s: &str| s.bytes().all(|b| b.is_ascii_alphabetic());
    let digit = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let mut i = 0;
    if !(2..=8).contains(&subtags[0].len()) || !alpha(subtags[0]) {
        return false;
    }
    i += 1;
    if subtags.get(i).is_some_and(|s| s.len() == 4 && alpha(s)) {
        i += 1;
    }
    if subtags
        .get(i)
        .is_some_and(|s| (s.len() == 2 && alpha(s)) || (s.len() == 3 && digit(s)))
    {
        i += 1;
    }
    while subtags.get(i).is_some_and(|s| {
        (5..=8).contains(&s.len()) || (s.len() == 4 && s.as_bytes()[0].is_ascii_digit())
    }) {
        i += 1;
    }
    while let Some(s) = subtags.get(i) {
        if s.len() != 1 {
            return false;
        }
        let private = s.eq_ignore_ascii_case("x");
        i += 1;
        let min = if private { 1 } else { 2 };
        let start = i;
        while subtags
            .get(i)
            .is_some_and(|t| t.len() >= min && (private || t.len() > 1))
        {
            i += 1;
            if !private && subtags.get(i).is_some_and(|t| t.len() == 1) {
                break;
            }
        }
        if i == start {
            return false;
        }
        if private {
            return i == subtags.len();
        }
    }
    true
}

#[cfg(test)]
mod tests;
