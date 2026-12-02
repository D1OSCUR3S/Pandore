//! Addon sources (docs/specs/SOURCES.md, DECISIONS.md "Addon sources"): the
//! user's list of sources, the index format, its validation, and unpacking a
//! downloaded artifact. Nothing here touches the network: the engine fetches
//! through the shell's [`crate::services::Fetcher`].
//!
//! Official and third-party sources go through the same code. `official` is a
//! label for the shell, nothing reads it to skip a check.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Component, Path};

use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::UserMessage;
use crate::capabilities::{Arch, CapabilityEntry, Os, is_valid_name};
use crate::manifest::{MAX_ICON_BYTES, Manifest, Tier, is_https_url, is_valid_id};

/// The source of the Pandore team, built in. Its addons are optional: listed,
/// never bundled or installed by default.
pub const OFFICIAL_SOURCE_ID: &str = "official";
pub const OFFICIAL_SOURCE_URL: &str =
    "https://raw.githubusercontent.com/D1OSCUR3S/Pandore-Marketplace/HEAD/index.json";

/// A GitHub repository's files as served raw. `HEAD` is its default branch.
const GITHUB_RAW: &str = "https://raw.githubusercontent.com/";
const INDEX_FILE: &str = "index.json";

fn is_github_owner(s: &str) -> bool {
    (1..=39).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn is_github_repo(s: &str) -> bool {
    (1..=100).contains(&s.len())
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// The index URL for what the user typed to add a source: `owner/repo` or
/// `https://github.com/owner/repo` (the GitHub repository, its `index.json`
/// on the default branch), or the `https` URL of an index file on any host.
pub fn source_url(input: &str) -> Option<String> {
    let input = input.trim();
    let repo = input
        .strip_prefix("https://github.com/")
        .map(|r| r.trim_end_matches('/').trim_end_matches(".git"))
        .or_else(|| (!input.contains(':')).then_some(input));
    if let Some((owner, name)) = repo.and_then(|r| r.split_once('/'))
        && is_github_owner(owner)
        && is_github_repo(name)
    {
        return Some(format!("{GITHUB_RAW}{owner}/{name}/HEAD/{INDEX_FILE}"));
    }
    is_https_url(input).then(|| input.to_string())
}

/// How a source is shown to the user: `owner/repo` for a GitHub repository's
/// index, else the URL without `https://`.
pub fn source_name(url: &str) -> String {
    if let Some(rest) = url.strip_prefix(GITHUB_RAW)
        && let [owner, repo, _branch, INDEX_FILE] = rest.split('/').collect::<Vec<_>>()[..]
        && is_github_owner(owner)
        && is_github_repo(repo)
    {
        return format!("{owner}/{repo}");
    }
    url.strip_prefix("https://").unwrap_or(url).to_string()
}

/// Highest `index_version` this host reads.
pub const INDEX_VERSION: u64 = 1;

/// Size caps, host settings in spirit: an index and one artifact as
/// downloaded, and an artifact once unpacked.
pub const MAX_INDEX_BYTES: usize = 1024 * 1024;
pub const MAX_ARTIFACT_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_UNPACKED_BYTES: u64 = 256 * 1024 * 1024;
pub const MAX_ARCHIVE_ENTRIES: usize = 4096;

/// One source the user keeps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    /// `https` URL of the index file.
    pub url: String,
    pub official: bool,
    pub enabled: bool,
}

impl Source {
    pub fn official() -> Source {
        Source {
            id: OFFICIAL_SOURCE_ID.into(),
            url: OFFICIAL_SOURCE_URL.into(),
            official: true,
            enabled: true,
        }
    }

    /// A source the user adds. Its id is derived from the URL, so the cache
    /// file of a removed then added source is found again.
    pub fn custom(url: &str) -> Source {
        Source {
            id: format!("s-{}", &sha256_hex(url.as_bytes())[..16]),
            url: url.into(),
            official: false,
            enabled: true,
        }
    }
}

/// `sources.json`: the user's sources and update choices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourcesState {
    pub sources: Vec<Source>,
    /// Fetch the sources of installed addons at launch and every few hours,
    /// to find updates. On by default.
    #[serde(default = "default_true")]
    pub check_updates: bool,
    /// Install an update without asking when it asks for nothing new. Off by
    /// default.
    #[serde(default)]
    pub auto_update: bool,
}

fn default_true() -> bool {
    true
}

impl Default for SourcesState {
    fn default() -> Self {
        SourcesState {
            sources: vec![Source::official()],
            check_updates: true,
            auto_update: false,
        }
    }
}

/// Capability names with their sorted scope.
pub type CapabilitySet = BTreeSet<(String, Option<Vec<String>>)>;

/// What an addon may do: its tier and every capability with its scope,
/// required and optional apart. An update that keeps all of it asks for
/// nothing new.
pub fn permissions(
    tier: Tier,
    required: &[CapabilityEntry],
    optional: &[CapabilityEntry],
) -> (Tier, CapabilitySet, CapabilitySet) {
    let set = |l: &[CapabilityEntry]| {
        l.iter()
            .map(|c| {
                let mut scope = c.scope.clone();
                if let Some(s) = &mut scope {
                    s.sort();
                }
                (c.name.clone(), scope)
            })
            .collect()
    };
    (tier, set(required), set(optional))
}

/// Where an installed addon came from (`state.json`). Absent for bundled and
/// folder-imported addons.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    pub source_id: String,
    pub source_url: String,
    /// The download address of the package, as the host fetched it.
    pub artifact_url: String,
}

// ---- index ----

/// A parsed, validated index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Index {
    pub addons: Vec<IndexAddon>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexAddon {
    pub id: String,
    pub version: Version,
    pub tier: Tier,
    pub api: VersionReq,
    pub required: Vec<CapabilityEntry>,
    pub optional: Vec<CapabilityEntry>,
    pub artifacts: Vec<Artifact>,
    /// The author's homepage or repository, shown, never trusted.
    pub origin: String,
    /// Display name and description by locale, as the source states them.
    pub name: BTreeMap<String, String>,
    pub description: BTreeMap<String, String>,
    /// The addon's SVG icon, inline.
    pub icon: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artifact {
    pub platform: Platform,
    pub url: String,
    /// Lowercase hex.
    pub sha256: String,
}

/// `any` (a WASM package) or one OS and architecture (a native package).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Platform {
    Any,
    Target(Os, Arch),
}

impl Platform {
    fn parse(s: &str) -> Option<Platform> {
        if s == "any" {
            return Some(Platform::Any);
        }
        let (os, arch) = s.split_once('-')?;
        Some(Platform::Target(Os::parse(os)?, Arch::parse(arch)?))
    }
}

// Wire form: unknown fields are an error, as in a manifest.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawIndex {
    #[allow(dead_code)]
    index_version: u64,
    addons: Vec<RawAddon>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAddon {
    id: String,
    version: String,
    tier: Tier,
    api: String,
    #[serde(default)]
    capabilities: RawCapabilities,
    artifacts: Vec<RawArtifact>,
    origin: String,
    #[serde(default)]
    name: BTreeMap<String, String>,
    #[serde(default)]
    description: BTreeMap<String, String>,
    #[serde(default)]
    icon: Option<String>,
    /// Reserved for a signature over the entry. Read, never checked yet.
    #[serde(default)]
    #[allow(dead_code)]
    signature: Option<serde_json::Value>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawCapabilities {
    #[serde(default)]
    required: Vec<RawCapability>,
    #[serde(default)]
    optional: Vec<RawCapability>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCapability {
    name: String,
    #[serde(default)]
    scope: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawArtifact {
    platform: String,
    url: String,
    sha256: String,
}

fn malformed(detail: impl Into<String>) -> UserMessage {
    UserMessage::new("store.error.index-malformed").with("detail", detail.into())
}

/// Parses and checks a whole index. One bad entry rejects the index: a
/// source is fixed by its maintainer, not read in part.
pub fn parse_index(bytes: &[u8]) -> Result<Index, UserMessage> {
    if bytes.len() > MAX_INDEX_BYTES {
        return Err(UserMessage::new("store.error.too-large"));
    }
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| malformed(e.to_string()))?;
    // The version first, so a newer format is reported as such.
    let version = value
        .get("index_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| malformed("index_version"))?;
    if version != INDEX_VERSION {
        return Err(
            UserMessage::new("store.error.index-version").with("version", version.to_string())
        );
    }
    let raw: RawIndex = serde_json::from_value(value).map_err(|e| malformed(e.to_string()))?;
    let mut seen = BTreeSet::new();
    let mut addons = Vec::with_capacity(raw.addons.len());
    for a in raw.addons {
        if !seen.insert(a.id.clone()) {
            return Err(UserMessage::new("store.error.duplicate-id").with("id", a.id));
        }
        addons.push(check_addon(a)?);
    }
    Ok(Index { addons })
}

fn check_addon(a: RawAddon) -> Result<IndexAddon, UserMessage> {
    let at = |field: &str| malformed(format!("{}: {field}", a.id));
    if !is_valid_id(&a.id) {
        return Err(malformed(format!("id {}", a.id)));
    }
    let version = Version::parse(&a.version).map_err(|_| at("version"))?;
    let api = VersionReq::parse(&a.api).map_err(|_| at("api"))?;
    if !is_https_url(&a.origin) {
        return Err(at("origin"));
    }
    let texts_ok = |m: &BTreeMap<String, String>, max: usize| {
        m.iter().all(|(l, t)| {
            !l.is_empty()
                && l.len() <= 16
                && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                && !t.trim().is_empty()
                && t.chars().count() <= max
        })
    };
    if !texts_ok(&a.name, MAX_NAME_CHARS) {
        return Err(at("name"));
    }
    if !texts_ok(&a.description, MAX_DESCRIPTION_CHARS) {
        return Err(at("description"));
    }
    if a
        .icon
        .as_ref()
        .is_some_and(|i| i.len() as u64 > MAX_ICON_BYTES || !i.contains("<svg"))
    {
        return Err(at("icon"));
    }
    let entries = |list: Vec<RawCapability>| -> Result<Vec<CapabilityEntry>, UserMessage> {
        list.into_iter()
            .map(|c| {
                is_valid_name(&c.name)
                    .then_some(CapabilityEntry {
                        name: c.name,
                        scope: c.scope,
                        reason: None,
                    })
                    .ok_or_else(|| at("capabilities"))
            })
            .collect()
    };
    let required = entries(a.capabilities.required)?;
    let optional = entries(a.capabilities.optional)?;
    if a.artifacts.is_empty() {
        return Err(at("artifacts"));
    }
    let mut artifacts = Vec::new();
    for r in a.artifacts {
        let platform = Platform::parse(&r.platform).ok_or_else(|| at("artifacts.platform"))?;
        let fits = match a.tier {
            Tier::Wasm => platform == Platform::Any,
            Tier::Native => platform != Platform::Any,
        };
        if !fits || artifacts.iter().any(|x: &Artifact| x.platform == platform) {
            return Err(at("artifacts.platform"));
        }
        if !is_https_url(&r.url) {
            return Err(at("artifacts.url"));
        }
        if r.sha256.len() != 64
            || !r
                .sha256
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            return Err(at("artifacts.sha256"));
        }
        artifacts.push(Artifact {
            platform,
            url: r.url,
            sha256: r.sha256,
        });
    }
    Ok(IndexAddon {
        id: a.id,
        version,
        tier: a.tier,
        api,
        required,
        optional,
        artifacts,
        origin: a.origin,
        name: a.name,
        description: a.description,
        icon: a.icon,
    })
}

/// Longest display name and description an index entry may state, in chars.
const MAX_NAME_CHARS: usize = 64;
const MAX_DESCRIPTION_CHARS: usize = 1000;

/// The text for the first locale of `chain` the map has, then English, then
/// any. `None` when the map is empty.
pub fn localized<'a>(texts: &'a BTreeMap<String, String>, chain: &[String]) -> Option<&'a str> {
    let find = |l: &str| texts.iter().find(|(k, _)| k.eq_ignore_ascii_case(l));
    chain
        .iter()
        .find_map(|l| find(l))
        .or_else(|| find("en"))
        .or_else(|| texts.iter().next())
        .map(|(_, t)| t.as_str())
}

impl IndexAddon {
    /// The artifact that installs on this machine, if any.
    pub fn artifact_for(&self, os: Os, arch: Arch) -> Option<&Artifact> {
        self.artifacts
            .iter()
            .find(|a| a.platform == Platform::Any || a.platform == Platform::Target(os, arch))
    }

    /// A manifest with what the index declares, for the badge computation
    /// only: one native "binary" per artifact. Strings and paths are empty.
    pub fn badge_manifest(&self) -> Manifest {
        Manifest {
            manifest_version: crate::manifest::MANIFEST_VERSION,
            id: self.id.clone(),
            version: self.version.clone(),
            name: String::new(),
            description: String::new(),
            authors: Vec::new(),
            license: None,
            homepage: None,
            icon: String::new(),
            tier: self.tier,
            api: self.api.clone(),
            required: self.required.clone(),
            optional: self.optional.clone(),
            entry_module: None,
            binaries: self
                .artifacts
                .iter()
                .filter_map(|a| match a.platform {
                    Platform::Target(os, arch) => Some(crate::manifest::NativeBinary {
                        os,
                        arch,
                        path: String::new(),
                        entry: crate::binary::NATIVE_ENTRY.into(),
                    }),
                    Platform::Any => None,
                })
                .collect(),
            settings: Vec::new(),
            wings: Vec::new(),
            default_locale: String::new(),
            resources: String::new(),
        }
    }

    /// The update this entry offers asks for nothing `installed` does not
    /// already have: same tier, same capabilities and scopes.
    pub fn asks_nothing_new(&self, installed: &Manifest) -> bool {
        permissions(self.tier, &self.required, &self.optional)
            == permissions(installed.tier, &installed.required, &installed.optional)
    }

    /// The downloaded package must be what the index announced: same id,
    /// version, tier and capability names. Otherwise the user would confirm
    /// something the store did not show.
    pub fn matches(&self, m: &Manifest) -> bool {
        let names = |l: &[CapabilityEntry]| -> BTreeSet<String> {
            l.iter().map(|c| c.name.clone()).collect()
        };
        m.id == self.id
            && m.version == self.version
            && m.tier == self.tier
            && names(&m.required) == names(&self.required)
            && names(&m.optional) == names(&self.optional)
    }
}

// ---- artifacts ----

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Unpacks a `.tar.gz` package into `dest`, an empty directory. Only regular
/// files and directories, relative paths without `..`, within the size and
/// entry caps. Executable bits are kept, nothing else. On error the caller
/// deletes `dest`.
pub fn unpack(bytes: &[u8], dest: &Path) -> Result<(), UserMessage> {
    let bad = |detail: &str| {
        UserMessage::new("store.error.bad-archive").with("detail", detail.to_string())
    };
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes));
    let entries = archive.entries().map_err(|_| bad("not a tar.gz"))?;
    let mut total: u64 = 0;
    for (n, entry) in entries.enumerate() {
        if n >= MAX_ARCHIVE_ENTRIES {
            return Err(bad("too many entries"));
        }
        let mut entry = entry.map_err(|_| bad("unreadable entry"))?;
        let path = entry.path().map_err(|_| bad("bad path"))?.into_owned();
        let mut rel = std::path::PathBuf::new();
        for c in path.components() {
            match c {
                Component::Normal(p) => rel.push(p),
                Component::CurDir => {}
                _ => return Err(bad("path outside the package")),
            }
        }
        if rel.as_os_str().is_empty() {
            continue;
        }
        let target = dest.join(&rel);
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            std::fs::create_dir_all(&target).map_err(|_| bad("cannot write"))?;
            continue;
        }
        if !kind.is_file() {
            return Err(bad("links and special files are refused"));
        }
        let size = entry.header().size().map_err(|_| bad("bad size"))?;
        total = total.saturating_add(size);
        if total > MAX_UNPACKED_BYTES {
            return Err(bad("too large once unpacked"));
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|_| bad("cannot write"))?;
        }
        // create_new: a file listed twice is refused rather than replaced.
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|_| bad("duplicate or unwritable file"))?;
        let copied = std::io::copy(&mut (&mut entry).take(size), &mut file)
            .map_err(|_| bad("truncated archive"))?;
        if copied != size {
            return Err(bad("truncated archive"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = entry.header().mode().unwrap_or(0o644);
            let mode = if mode & 0o111 != 0 { 0o755 } else { 0o644 };
            std::fs::set_permissions(&target, std::fs::Permissions::from_mode(mode))
                .map_err(|_| bad("cannot write"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
