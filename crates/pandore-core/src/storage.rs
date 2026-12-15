//! Everything the core persists, under a root directory the platform gives.
//!
//! Layout: `state.json` (installed addons, states, grants, failure history),
//! `markers/<id>` (crash markers), `addons/<id>/kv.json` (an addon's
//! `storage.kv`), `addons/<id>/settings.json` (its settings the user changed). JSON for files the machine writes (Q5). Writes go to a
//! temporary file that is then renamed over the old one. A file that does not
//! parse is renamed to `<name>.corrupt` and replaced by an empty value, and the
//! caller is told so it can notify the user.

use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::UserMessage;
use crate::capabilities::Grants;
use crate::manifest::is_valid_id;

#[derive(Debug)]
pub enum StorageError {
    Io { path: PathBuf, source: io::Error },
    InvalidId(String),
    Encode(String),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::InvalidId(id) => write!(f, "not a valid addon id: {id:?}"),
            Self::Encode(e) => write!(f, "cannot encode: {e}"),
        }
    }
}

impl std::error::Error for StorageError {}

impl StorageError {
    pub fn user_message(&self) -> UserMessage {
        UserMessage::new("storage.error.write")
    }
}

fn io_err(path: &Path) -> impl FnOnce(io::Error) -> StorageError + '_ {
    move |source| StorageError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// A value read from disk, and whether the file was corrupt and set aside.
#[derive(Debug)]
pub struct Loaded<T> {
    pub value: T,
    pub corrupt: bool,
    /// For the diagnostic log: which file was set aside, and why. Set exactly
    /// when `corrupt` is.
    pub detail: Option<String>,
}

/// One installed addon, as persisted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledAddon {
    pub package: PathBuf,
    pub bundled: bool,
    /// The user's choice: enabled or disabled.
    pub enabled: bool,
    pub quarantined: bool,
    pub grants: Grants,
    /// Failure times, seconds since the Unix epoch.
    pub failures: Vec<u64>,
    /// Native tier: the binary as the user confirmed it (N7). A different
    /// hash or a worse signature asks the user again before it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary: Option<PinnedBinary>,
    /// Installed from an addon source: which one. Its package lives in
    /// `packages/<id>` and is deleted on uninstall.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<crate::sources::Origin>,
    /// The manifest's default wing places were applied once.
    #[serde(default)]
    pub wings_placed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinnedBinary {
    pub sha256: String,
    pub signature: crate::services::Signature,
    /// Absent in state written before every package file was pinned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_sha256: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreState {
    pub addons: BTreeMap<String, InstalledAddon>,
    /// Where the user put each wing (docs/DECISIONS.md, "Wings").
    #[serde(default)]
    pub wings: Vec<crate::wings::Placement>,
}

#[derive(Clone, Debug)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn open(root: impl Into<PathBuf>) -> Result<Store, StorageError> {
        let root = root.into();
        for dir in [root.clone(), root.join("markers"), root.join("addons")] {
            std::fs::create_dir_all(&dir).map_err(io_err(&dir))?;
        }
        Ok(Store { root })
    }

    pub fn load_state(&self) -> Result<Loaded<CoreState>, StorageError> {
        read_json(&self.root.join("state.json"))
    }

    pub fn save_state(&self, state: &CoreState) -> Result<(), StorageError> {
        write_json(&self.root.join("state.json"), state)
    }

    fn marker_path(&self, id: &str) -> Result<PathBuf, StorageError> {
        checked_id(id)?;
        Ok(self.root.join("markers").join(id))
    }

    /// Written before a phase that can take the app down. Must survive a
    /// process crash, not a power loss, so no sync.
    pub fn set_marker(&self, id: &str) -> Result<(), StorageError> {
        let path = self.marker_path(id)?;
        std::fs::write(&path, b"").map_err(io_err(&path))
    }

    pub fn clear_marker(&self, id: &str) -> Result<(), StorageError> {
        let path = self.marker_path(id)?;
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(io_err(&path)(e)),
            _ => Ok(()),
        }
    }

    /// Markers left behind, sorted. Files that are not valid ids are ignored.
    pub fn markers(&self) -> Result<Vec<String>, StorageError> {
        let dir = self.root.join("markers");
        let mut ids = Vec::new();
        for entry in std::fs::read_dir(&dir).map_err(io_err(&dir))? {
            let entry = entry.map_err(io_err(&dir))?;
            if let Some(name) = entry.file_name().to_str()
                && is_valid_id(name)
            {
                ids.push(name.to_string());
            }
        }
        ids.sort();
        Ok(ids)
    }

    /// The `storage.kv` store of one addon. There is no way to name another
    /// addon's store from inside an addon: the core opens it by the addon's id.
    /// Deletes everything stored for one addon (its `addons/<id>` folder).
    pub fn remove_addon_data(&self, id: &str) -> Result<(), StorageError> {
        checked_id(id)?;
        let dir = self.root.join("addons").join(id);
        match std::fs::remove_dir_all(&dir) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(io_err(&dir)(e)),
            _ => Ok(()),
        }
    }

    pub fn kv(&self, id: &str) -> Result<Loaded<KvStore>, StorageError> {
        checked_id(id)?;
        let dir = self.root.join("addons").join(id);
        std::fs::create_dir_all(&dir).map_err(io_err(&dir))?;
        let path = dir.join("kv.json");
        let Loaded {
            value,
            corrupt,
            detail,
        } = read_json::<BTreeMap<String, String>>(&path)?;
        Ok(Loaded {
            value: KvStore { path, map: value },
            corrupt,
            detail,
        })
    }
}

/// Addon sources: `sources.json`, the last good index of each source in
/// `cache/sources/<source id>.json`, downloads being confirmed in `staging/`,
/// and installed store packages in `packages/<addon id>`.
impl Store {
    pub fn load_sources(&self) -> Result<Loaded<crate::sources::SourcesState>, StorageError> {
        read_json(&self.root.join("sources.json"))
    }

    pub fn save_sources(&self, sources: &crate::sources::SourcesState) -> Result<(), StorageError> {
        write_json(&self.root.join("sources.json"), sources)
    }

    fn cache_path(&self, source_id: &str) -> Result<PathBuf, StorageError> {
        // Source ids are `official` or `s-<hex>`, both valid file names.
        if source_id.is_empty()
            || !source_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(StorageError::InvalidId(source_id.to_string()));
        }
        Ok(self
            .root
            .join("cache/sources")
            .join(format!("{source_id}.json")))
    }

    /// The raw bytes of the last index that validated, and when it was fetched.
    pub fn cached_index(&self, source_id: &str) -> Option<(Vec<u8>, u64)> {
        let path = self.cache_path(source_id).ok()?;
        let bytes = std::fs::read(&path).ok()?;
        let at = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        Some((bytes, at))
    }

    pub fn save_index(&self, source_id: &str, bytes: &[u8]) -> Result<(), StorageError> {
        let path = self.cache_path(source_id)?;
        let dir = path.parent().expect("under the root");
        std::fs::create_dir_all(dir).map_err(io_err(dir))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, bytes).map_err(io_err(&tmp))?;
        std::fs::rename(&tmp, &path).map_err(io_err(&path))
    }

    pub fn staging_dir(&self) -> PathBuf {
        self.root.join("staging")
    }

    pub fn packages_dir(&self) -> PathBuf {
        self.root.join("packages")
    }
}

impl Store {
    /// The setting values the user chose for one addon, unchecked.
    pub fn settings(
        &self,
        id: &str,
    ) -> Result<Loaded<crate::addon_settings::SettingValues>, StorageError> {
        checked_id(id)?;
        read_json(&self.root.join("addons").join(id).join("settings.json"))
    }

    pub fn save_settings(
        &self,
        id: &str,
        values: &crate::addon_settings::SettingValues,
    ) -> Result<(), StorageError> {
        checked_id(id)?;
        let dir = self.root.join("addons").join(id);
        std::fs::create_dir_all(&dir).map_err(io_err(&dir))?;
        write_json(&dir.join("settings.json"), values)
    }
}

fn checked_id(id: &str) -> Result<(), StorageError> {
    if is_valid_id(id) {
        Ok(())
    } else {
        Err(StorageError::InvalidId(id.to_string()))
    }
}

/// An addon's key-value data: string keys, string values (Q6). Every change is
/// written to disk before it returns.
#[derive(Debug)]
pub struct KvStore {
    path: PathBuf,
    map: BTreeMap<String, String>,
}

impl KvStore {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.map.get(key).map(String::as_str)
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<(), StorageError> {
        let old = self.map.insert(key.to_string(), value.to_string());
        self.persist_or_restore(key, old)
    }

    pub fn delete(&mut self, key: &str) -> Result<bool, StorageError> {
        let old = self.map.remove(key);
        let existed = old.is_some();
        self.persist_or_restore(key, old)?;
        Ok(existed)
    }

    pub fn keys(&self) -> Vec<&str> {
        self.map.keys().map(String::as_str).collect()
    }

    /// Keeps memory and disk in step: on a failed write, the change is undone.
    fn persist_or_restore(&mut self, key: &str, old: Option<String>) -> Result<(), StorageError> {
        let result = write_json(&self.path, &self.map);
        if result.is_err() {
            match old {
                Some(v) => self.map.insert(key.to_string(), v),
                None => self.map.remove(key),
            };
        }
        result
    }
}

fn read_json<T: DeserializeOwned + Default>(path: &Path) -> Result<Loaded<T>, StorageError> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Ok(Loaded {
                value: T::default(),
                corrupt: false,
                detail: None,
            });
        }
        Err(e) => return Err(io_err(path)(e)),
    };
    match serde_json::from_slice(&bytes) {
        Ok(value) => Ok(Loaded {
            value,
            corrupt: false,
            detail: None,
        }),
        Err(e) => {
            let aside = path.with_extension("json.corrupt");
            std::fs::rename(path, &aside).map_err(io_err(path))?;
            Ok(Loaded {
                value: T::default(),
                corrupt: true,
                detail: Some(format!(
                    "pandore-core: {} is corrupt ({e}), moved to {}",
                    path.display(),
                    aside.display()
                )),
            })
        }
    }
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), StorageError> {
    let bytes =
        serde_json::to_vec_pretty(value).map_err(|e| StorageError::Encode(e.to_string()))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, bytes).map_err(io_err(&tmp))?;
    std::fs::rename(&tmp, path).map_err(io_err(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::open(crate::test_dir("storage")).unwrap()
    }

    #[test]
    fn state_round_trip() {
        let s = store();
        assert_eq!(s.load_state().unwrap().value, CoreState::default());
        let mut state = CoreState::default();
        let mut grants = Grants::default();
        grants
            .granted
            .insert("net.http".into(), Some(vec!["api.example.org".into()]));
        state.addons.insert(
            "org.example.a".into(),
            InstalledAddon {
                package: "/p".into(),
                enabled: true,
                grants,
                failures: vec![5],
                ..Default::default()
            },
        );
        s.save_state(&state).unwrap();
        let back = s.load_state().unwrap();
        assert!(!back.corrupt);
        assert_eq!(back.value, state);
    }

    #[test]
    fn leftover_temporary_file_is_ignored() {
        let s = store();
        s.save_state(&CoreState::default()).unwrap();
        std::fs::write(s.root.join("state.json.tmp"), b"{ half writ").unwrap();
        assert!(!s.load_state().unwrap().corrupt);
    }

    #[test]
    fn corrupt_state_is_set_aside_and_reported() {
        let s = store();
        std::fs::write(s.root.join("state.json"), b"{ not json").unwrap();
        let loaded = s.load_state().unwrap();
        assert!(loaded.corrupt);
        assert_eq!(loaded.value, CoreState::default());
        assert!(s.root.join("state.json.corrupt").exists());
        assert!(!s.root.join("state.json").exists());
        // The next read starts clean.
        assert!(!s.load_state().unwrap().corrupt);
    }

    // On Windows a rename over a file that another handle holds open can fail
    // (access denied) where Unix replaces it. These run on every OS and are
    // checked on a real Windows machine.
    #[test]
    fn saving_over_a_file_held_open_replaces_it() {
        let s = store();
        let mut kv = s.kv("org.example.a").unwrap().value;
        kv.set("k", "1").unwrap();
        let _held = std::fs::File::open(s.root.join("addons/org.example.a/kv.json")).unwrap();
        kv.set("k", "2").unwrap();
        assert_eq!(s.kv("org.example.a").unwrap().value.get("k"), Some("2"));
        // The state file goes through the same write.
        s.save_state(&CoreState::default()).unwrap();
        let _held_state = std::fs::File::open(s.root.join("state.json")).unwrap();
        s.save_state(&CoreState::default()).unwrap();
    }

    #[test]
    fn a_corrupt_file_held_open_is_still_set_aside() {
        let s = store();
        let path = s.root.join("state.json");
        std::fs::write(&path, b"{ not json").unwrap();
        let _held = std::fs::File::open(&path).unwrap();
        assert!(s.load_state().unwrap().corrupt);
        assert!(s.root.join("state.json.corrupt").exists());
    }

    #[test]
    fn a_second_corrupt_file_replaces_the_first_set_aside() {
        let s = store();
        std::fs::write(s.root.join("state.json.corrupt"), b"older").unwrap();
        std::fs::write(s.root.join("state.json"), b"{ newer").unwrap();
        assert!(s.load_state().unwrap().corrupt);
        assert_eq!(
            std::fs::read(s.root.join("state.json.corrupt")).unwrap(),
            b"{ newer"
        );
    }

    #[test]
    fn markers() {
        let s = store();
        s.set_marker("org.example.b").unwrap();
        s.set_marker("org.example.a").unwrap();
        std::fs::write(s.root.join("markers/.DS_Store"), b"").unwrap();
        assert_eq!(s.markers().unwrap(), ["org.example.a", "org.example.b"]);
        s.clear_marker("org.example.a").unwrap();
        s.clear_marker("org.example.a").unwrap();
        assert_eq!(s.markers().unwrap(), ["org.example.b"]);
    }

    #[test]
    fn ids_that_are_not_valid_never_reach_a_path() {
        let s = store();
        for bad in ["../x", "a/b", "", "single"] {
            assert!(
                matches!(s.set_marker(bad), Err(StorageError::InvalidId(_))),
                "{bad}"
            );
            assert!(
                matches!(s.kv(bad), Err(StorageError::InvalidId(_))),
                "{bad}"
            );
        }
    }

    #[test]
    fn kv_persists_and_is_per_addon() {
        let s = store();
        let mut a = s.kv("org.example.a").unwrap().value;
        a.set("count", "3").unwrap();
        a.set("name", "x").unwrap();
        assert!(a.delete("name").unwrap());
        assert!(!a.delete("name").unwrap());
        let a2 = s.kv("org.example.a").unwrap().value;
        assert_eq!(a2.get("count"), Some("3"));
        assert_eq!(a2.keys(), ["count"]);
        assert_eq!(s.kv("org.example.b").unwrap().value.get("count"), None);
    }

    #[test]
    fn corrupt_kv_is_reported() {
        let s = store();
        s.kv("org.example.a").unwrap();
        std::fs::write(s.root.join("addons/org.example.a/kv.json"), b"[").unwrap();
        let loaded = s.kv("org.example.a").unwrap();
        assert!(loaded.corrupt);
        assert!(loaded.value.keys().is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn failed_write_leaves_memory_unchanged() {
        use std::os::unix::fs::PermissionsExt;
        let s = store();
        let mut kv = s.kv("org.example.a").unwrap().value;
        kv.set("k", "1").unwrap();
        let dir = s.root.join("addons/org.example.a");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
        let result = kv.set("k", "2");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(result.is_err());
        assert_eq!(kv.get("k"), Some("1"));
    }
}
