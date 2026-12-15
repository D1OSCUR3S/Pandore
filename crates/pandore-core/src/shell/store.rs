//! The engine's side of addon sources (DECISIONS.md, "Addon sources"):
//! the user's list, fetching indexes when the store is opened or refreshed,
//! installing a listed addon through the one import path, and updating an
//! addon installed from a source (DECISIONS.md, "Addon update").
//!
//! Order of an install: download into memory, compare the SHA-256 with the
//! index, only then unpack into `staging/`, check the manifest against the
//! index entry, and hand over to the usual confirmation. Nothing runs before
//! the user confirms; a cancel deletes the staged package.

use std::collections::{BTreeMap, BTreeSet};

use std::path::PathBuf;

use super::{CoreMsg, Engine, Entry};
use crate::UserMessage;
use crate::bus::{
    ConfirmationAnswer, Decision, ShellInput, ShellMessage, SourceView, StoreEntry, StoreView,
};
use crate::capabilities::Catalog;
use crate::capabilities::Grants;
use crate::compatibility::badges;
use crate::lifecycle::AddonState;
use crate::manifest;
use crate::manifest::{Tier, Validated};
use crate::services::{FetchFailure, FetchSink};
use crate::sources::{
    self, Index, IndexAddon, MAX_ARTIFACT_BYTES, MAX_INDEX_BYTES, OFFICIAL_SOURCE_ID, Origin,
    Source, SourcesState,
};
use crate::storage::PinnedBinary;

/// A download in flight.
#[derive(Clone, Debug)]
pub(crate) enum Job {
    Index {
        source: String,
        url: String,
    },
    Artifact {
        source: String,
        url: String,
        sha256: String,
        /// The entry as listed when the user pressed install.
        addon: Box<IndexAddon>,
        /// An update of the installed addon, not a new install.
        update: bool,
    },
}

/// A downloaded update that asks for something new, waiting for the
/// user's confirmation. Its package is in `staging/`.
pub(super) struct PendingUpdate {
    entry: Box<Entry>,
}

#[derive(Default)]
struct Listing {
    index: Option<Index>,
    fetched_at: Option<u64>,
    fetching: bool,
    error: Option<UserMessage>,
}

#[derive(Default)]
pub(super) struct StoreState {
    sources: SourcesState,
    listings: BTreeMap<String, Listing>,
    /// `(source, id)` being downloaded.
    installing: BTreeSet<(String, String)>,
    /// Source additions waiting for the user: token to URL.
    pending: BTreeMap<u64, String>,
    /// Updates waiting for the user: token to update.
    updates: BTreeMap<u64, PendingUpdate>,
    /// `(id, version)` the user was told about in this run.
    notified: BTreeSet<(String, String)>,
    /// The store was opened once: from then on, changes are published.
    opened: bool,
    staged: u64,
}

impl StoreState {
    pub(super) fn has_update(&self, token: u64) -> bool {
        self.updates.contains_key(&token)
    }
}

fn fetch_message(f: FetchFailure) -> UserMessage {
    match f {
        FetchFailure::Network => UserMessage::new("store.error.network"),
        FetchFailure::Status(s) => {
            UserMessage::new("store.error.status").with("status", s.to_string())
        }
        FetchFailure::TooLarge => UserMessage::new("store.error.too-large"),
    }
}

impl Engine {
    /// At launch: the list only, never the network.
    pub(super) fn load_sources(&mut self) {
        match self.store.load_sources() {
            Ok(loaded) => {
                self.store_state.sources = loaded.value;
                if loaded.corrupt {
                    if let Some(detail) = &loaded.detail {
                        self.log(detail.clone());
                    }
                    self.notice(None, UserMessage::new("storage.corrupt"));
                }
            }
            Err(e) => {
                self.log(format!("pandore-core: cannot read sources: {e}"));
                self.notice(None, e.user_message());
            }
        }
    }

    pub(super) fn store_input(&mut self, input: ShellInput) {
        match input {
            ShellInput::StoreOpen => {
                self.store_state.opened = true;
                let ids: Vec<String> = self.source_ids();
                for id in &ids {
                    self.load_cache(id);
                }
                self.fetch_all();
                self.publish_store();
            }
            ShellInput::StoreRefresh => {
                self.fetch_all();
                self.publish_store();
            }
            ShellInput::SourceAdd { url } => self.source_add(&url),
            ShellInput::SourceAnswer { token, decision } => {
                let Some(url) = self.store_state.pending.remove(&token) else {
                    return;
                };
                if decision == Decision::Cancel || self.has_url(&url) {
                    return;
                }
                let source = Source::custom(&url);
                let id = source.id.clone();
                self.store_state.sources.sources.push(source);
                self.save_sources();
                self.load_cache(&id);
                self.fetch_one(&id);
                self.publish_store();
            }
            ShellInput::SourceRemove { source } => {
                self.store_state.sources.sources.retain(|s| s.id != source);
                self.store_state.listings.remove(&source);
                self.save_sources();
                self.publish_store();
            }
            ShellInput::SourceSetEnabled { source, enabled } => {
                let Some(s) = self.source_mut(&source) else {
                    return;
                };
                s.enabled = enabled;
                self.save_sources();
                if enabled {
                    self.load_cache(&source);
                    self.fetch_one(&source);
                }
                self.publish_store();
            }
            ShellInput::SourceRestoreOfficial => {
                if self.source(OFFICIAL_SOURCE_ID).is_some() {
                    return;
                }
                self.store_state
                    .sources
                    .sources
                    .insert(0, Source::official());
                self.save_sources();
                self.load_cache(OFFICIAL_SOURCE_ID);
                self.fetch_one(OFFICIAL_SOURCE_ID);
                self.publish_store();
            }
            ShellInput::StoreInstall { source, id } => self.store_install(&source, &id),
            ShellInput::StoreUpdate { id } => self.store_update(&id),
            ShellInput::StoreSetUpdates { check, auto_update } => {
                let s = &mut self.store_state.sources;
                s.check_updates = check;
                s.auto_update = auto_update;
                self.save_sources();
                self.publish_store();
                if auto_update {
                    self.auto_update_all();
                }
            }
            // Every other input is handled by `handle`.
            _ => {}
        }
    }

    fn source_ids(&self) -> Vec<String> {
        let s = &self.store_state.sources.sources;
        s.iter().map(|s| s.id.clone()).collect()
    }

    fn source(&self, id: &str) -> Option<&Source> {
        self.store_state.sources.sources.iter().find(|s| s.id == id)
    }

    fn source_mut(&mut self, id: &str) -> Option<&mut Source> {
        let s = &mut self.store_state.sources.sources;
        s.iter_mut().find(|s| s.id == id)
    }

    fn has_url(&self, url: &str) -> bool {
        let s = &self.store_state.sources.sources;
        s.iter().any(|s| s.url == url)
    }

    fn store_error(&self, message: UserMessage) {
        self.platform.deliver(ShellMessage::StoreError { message });
    }

    fn save_sources(&mut self) {
        if let Err(e) = self.store.save_sources(&self.store_state.sources) {
            self.log(format!("pandore-core: cannot save sources: {e}"));
            self.notice(None, e.user_message());
        }
    }

    fn source_add(&mut self, input: &str) {
        let Some(url) = sources::source_url(input) else {
            return self.store_error(UserMessage::new("store.error.bad-url"));
        };
        let url = url.as_str();
        if self.has_url(url) {
            return self.store_error(UserMessage::new("store.error.source-exists"));
        }
        let token = self.next_token;
        self.next_token += 1;
        self.store_state.pending.insert(token, url.to_string());
        self.platform.deliver(ShellMessage::SourceConfirmation {
            token,
            name: sources::source_name(url),
            url: url.to_string(),
            warning: UserMessage::new("store.warning.unreviewed"),
        });
    }

    /// The last good index of a source, when nothing newer is in memory.
    fn load_cache(&mut self, source: &str) {
        let listing = self
            .store_state
            .listings
            .entry(source.to_string())
            .or_default();
        if listing.index.is_some() {
            return;
        }
        let Some((bytes, at)) = self.store.cached_index(source) else {
            return;
        };
        match sources::parse_index(&bytes) {
            Ok(index) => {
                listing.index = Some(index);
                listing.fetched_at = Some(at);
            }
            // A cache written by a newer Pandore, or damaged: ignored.
            Err(e) => self.log(format!("pandore-core: cached index of {source}: {}", e.key)),
        }
    }

    fn fetch_all(&mut self) {
        let enabled: Vec<String> = self
            .store_state
            .sources
            .sources
            .iter()
            .filter(|s| s.enabled)
            .map(|s| s.id.clone())
            .collect();
        for id in enabled {
            self.fetch_one(&id);
        }
    }

    fn fetch_one(&mut self, source: &str) {
        let Some(url) = self.source(source).map(|s| s.url.clone()) else {
            return;
        };
        let fetcher = self.services.fetcher.clone();
        let listing = self
            .store_state
            .listings
            .entry(source.to_string())
            .or_default();
        let Some(fetcher) = fetcher else {
            listing.error = Some(UserMessage::new("store.error.network"));
            return;
        };
        if listing.fetching {
            return;
        }
        listing.fetching = true;
        let job = Job::Index {
            source: source.to_string(),
            url: url.clone(),
        };
        let tx = self.tx.clone();
        fetcher.fetch(
            &url,
            FetchSink::new(MAX_INDEX_BYTES, move |result| {
                let _ = tx.send(CoreMsg::Fetched { job, result });
            }),
        );
    }

    pub(super) fn on_fetched(&mut self, job: Job, result: Result<Vec<u8>, FetchFailure>) {
        match job {
            Job::Index { source, url } => {
                let current = self.source(&source).is_some_and(|s| s.url == url);
                let now = self.platform.now_unix_secs();
                let Some(listing) = self.store_state.listings.get_mut(&source) else {
                    return;
                };
                listing.fetching = false;
                if !current {
                    return;
                }
                let parsed = result
                    .map_err(fetch_message)
                    .and_then(|bytes| sources::parse_index(&bytes).map(|i| (i, bytes)));
                match parsed {
                    Ok((index, bytes)) => {
                        listing.index = Some(index);
                        listing.fetched_at = Some(now);
                        listing.error = None;
                        if let Err(e) = self.store.save_index(&source, &bytes) {
                            self.log(format!("pandore-core: cannot cache index of {source}: {e}"));
                        }
                        self.found_updates(&source);
                    }
                    // The cached index, if any, stays shown with the error.
                    Err(message) => listing.error = Some(message),
                }
                self.publish_store();
            }
            Job::Artifact {
                source,
                url,
                sha256,
                addon,
                update,
            } => {
                self.store_state
                    .installing
                    .remove(&(source.clone(), addon.id.clone()));
                match result {
                    Ok(bytes) if update => {
                        self.finish_update(&source, &url, &sha256, &addon, &bytes)
                    }
                    Ok(bytes) => self.finish_install(&source, &url, &sha256, &addon, &bytes),
                    Err(f) => self.store_error(fetch_message(f)),
                }
                self.publish_store();
            }
        }
    }

    /// Imported and waiting for its first confirmation: not installed until
    /// the user confirms it.
    pub(super) fn pending_import(&self, id: &str, e: &Entry) -> bool {
        !e.bundled && !self.persisted.addons.contains_key(id)
    }

    fn listed(&self, source: &str, id: &str) -> Option<&IndexAddon> {
        let listing = self.store_state.listings.get(source)?;
        let index = listing.index.as_ref()?;
        index.addons.iter().find(|a| a.id == id)
    }

    fn store_install(&mut self, source: &str, id: &str) {
        if !self.source(source).is_some_and(|s| s.enabled) {
            return self.store_error(UserMessage::new("store.error.unknown-addon").with("id", id));
        }
        let Some(addon) = self.listed(source, id).cloned() else {
            return self.store_error(UserMessage::new("store.error.unknown-addon").with("id", id));
        };
        // Whatever installed it (another source, a folder, the bundle), a
        // source never replaces it.
        if self.addons.contains_key(id) {
            return self
                .store_error(UserMessage::new("import.error.already-installed").with("id", id));
        }
        self.download(source, addon, false);
    }

    fn download(&mut self, source: &str, addon: IndexAddon, update: bool) {
        let id = addon.id.clone();
        let Some(artifact) = addon.artifact_for(self.local.os, self.local.arch).cloned() else {
            return self.store_error(
                UserMessage::new("store.error.no-artifact")
                    .with("os", self.local.os.name_key())
                    .with("arch", self.local.arch.as_str()),
            );
        };
        let Some(fetcher) = self.services.fetcher.clone() else {
            return self.store_error(UserMessage::new("store.error.network"));
        };
        if !self
            .store_state
            .installing
            .insert((source.to_string(), id.to_string()))
        {
            return;
        }
        let job = Job::Artifact {
            source: source.to_string(),
            url: artifact.url.clone(),
            sha256: artifact.sha256,
            addon: Box::new(addon),
            update,
        };
        let tx = self.tx.clone();
        fetcher.fetch(
            &artifact.url,
            FetchSink::new(MAX_ARTIFACT_BYTES, move |result| {
                let _ = tx.send(CoreMsg::Fetched { job, result });
            }),
        );
        self.publish_store();
    }

    fn finish_install(
        &mut self,
        source: &str,
        url: &str,
        sha256: &str,
        addon: &IndexAddon,
        bytes: &[u8],
    ) {
        // Fail closed, before anything is written.
        if sources::sha256_hex(bytes) != sha256 {
            return self
                .store_error(UserMessage::new("store.error.hash-mismatch").with("id", &addon.id));
        }
        if self.addons.contains_key(&addon.id) {
            return self.store_error(
                UserMessage::new("import.error.already-installed").with("id", &addon.id),
            );
        }
        let Some(source_url) = self.source(source).map(|s| s.url.clone()) else {
            return;
        };
        let Some((validated, dir)) = self.stage(addon, bytes) else {
            return;
        };
        let origin = Origin {
            source_id: source.to_string(),
            source_url,
            artifact_url: url.to_string(),
        };
        self.import_validated(validated, dir, url.to_string(), Some(origin));
    }

    /// Unpacks a checked download into `staging/` and validates it against
    /// its index entry. Reports the problem and deletes the folder on error.
    fn stage(&mut self, addon: &IndexAddon, bytes: &[u8]) -> Option<(Validated, PathBuf)> {
        self.store_state.staged += 1;
        let dir = self
            .store
            .staging_dir()
            .join(format!("{}-{}", addon.id, self.store_state.staged));
        let _ = std::fs::remove_dir_all(&dir);
        if std::fs::create_dir_all(&dir).is_err() {
            self.store_error(UserMessage::new("store.error.cannot-write"));
            return None;
        }
        if let Err(message) = sources::unpack(bytes, &dir) {
            let _ = std::fs::remove_dir_all(&dir);
            self.store_error(message);
            return None;
        }
        let validated = match manifest::load(&dir, Catalog::builtin()) {
            Ok(v) => v,
            Err(issues) => {
                let _ = std::fs::remove_dir_all(&dir);
                let errors = issues.into_iter().map(|i| i.message).collect();
                self.platform
                    .deliver(ShellMessage::ImportRejected { errors });
                return None;
            }
        };
        if !addon.matches(&validated.manifest) {
            let _ = std::fs::remove_dir_all(&dir);
            self.store_error(
                UserMessage::new("store.error.manifest-mismatch").with("id", &addon.id),
            );
            return None;
        }
        Some((validated, dir))
    }

    // ---- updates ----

    /// The newer entry that the source of installed addon `id` lists, with
    /// that source. Only for an addon installed from a source, from that
    /// same enabled source, never an equal or lower version, and only with a
    /// package for this machine.
    fn update_for(&self, id: &str) -> Option<(String, IndexAddon)> {
        let e = self.addons.get(id)?;
        if e.bundled || e.token.is_some() {
            return None;
        }
        let origin = self.persisted.addons.get(id)?.origin.as_ref()?;
        if !self.source(&origin.source_id).is_some_and(|s| s.enabled) {
            return None;
        }
        let listed = self.listed(&origin.source_id, id)?;
        (listed.version > e.manifest.version
            && listed
                .artifact_for(self.local.os, self.local.arch)
                .is_some())
        .then(|| (origin.source_id.clone(), listed.clone()))
    }

    /// At launch and every `update_check`, when the user keeps checking on:
    /// fetches the sources that installed addons came from. With no addon
    /// from a source, nothing goes on the network.
    pub(super) fn check_updates(&mut self) {
        if !self.store_state.sources.check_updates {
            return;
        }
        let sources: BTreeSet<String> = self
            .persisted
            .addons
            .values()
            .filter_map(|i| i.origin.as_ref().map(|o| o.source_id.clone()))
            .filter(|s| self.source(s).is_some_and(|s| s.enabled))
            .collect();
        for s in sources {
            self.load_cache(&s);
            self.fetch_one(&s);
        }
    }

    /// A fresh index of `source`: updates of the addons installed from it
    /// start at once when the user chose automatic updates and they ask for
    /// nothing new; otherwise the user is told, once per version and run.
    fn found_updates(&mut self, source: &str) {
        let ids: Vec<String> = self
            .persisted
            .addons
            .iter()
            .filter(|(_, i)| i.origin.as_ref().is_some_and(|o| o.source_id == source))
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            let Some((source, listed)) = self.update_for(&id) else {
                continue;
            };
            let e = &self.addons[&id];
            if self.store_state.sources.auto_update && listed.asks_nothing_new(&e.manifest) {
                self.download(&source, listed, true);
            } else if self
                .store_state
                .notified
                .insert((id.clone(), listed.version.to_string()))
            {
                let name = self.text(e, &e.manifest.name);
                self.notice(
                    None,
                    UserMessage::new("addon.notice.update-available")
                        .with("name", name)
                        .with("version", listed.version.to_string()),
                );
            }
        }
    }

    /// Automatic updates were just turned on: apply what the cached indexes
    /// already list.
    fn auto_update_all(&mut self) {
        let sources: Vec<String> = self.store_state.listings.keys().cloned().collect();
        for s in sources {
            self.found_updates(&s);
        }
    }

    fn store_update(&mut self, id: &str) {
        let Some((source, listed)) = self.update_for(id) else {
            return self.store_error(UserMessage::new("store.error.no-update").with("id", id));
        };
        self.download(&source, listed, true);
    }

    fn finish_update(
        &mut self,
        source: &str,
        url: &str,
        sha256: &str,
        addon: &IndexAddon,
        bytes: &[u8],
    ) {
        // Fail closed, before anything is written.
        if sources::sha256_hex(bytes) != sha256 {
            return self
                .store_error(UserMessage::new("store.error.hash-mismatch").with("id", &addon.id));
        }
        // Still the update of what is installed from this source.
        if !self
            .update_for(&addon.id)
            .is_some_and(|(s, l)| s == source && l.version == addon.version)
        {
            return self
                .store_error(UserMessage::new("store.error.no-update").with("id", &addon.id));
        }
        let Some(source_url) = self.source(source).map(|s| s.url.clone()) else {
            return;
        };
        let Some((validated, dir)) = self.stage(addon, bytes) else {
            return;
        };
        let old = &self.addons[&addon.id].manifest;
        let from = old.version.to_string();
        let m = &validated.manifest;
        let same = sources::permissions(m.tier, &m.required, &m.optional)
            == sources::permissions(old.tier, &old.required, &old.optional);
        let mut entry =
            self.make_entry(validated, dir, url.to_string(), false, AddonState::Disabled);
        entry.origin = Some(Origin {
            source_id: source.to_string(),
            source_url,
            artifact_url: url.to_string(),
        });
        if entry.manifest.tier == Tier::Native && self.inspect_entry(&mut entry).is_err() {
            let _ = std::fs::remove_dir_all(&entry.package);
            return self.store_error(UserMessage::new("import.error.signature-invalid"));
        }
        if same {
            return self.apply_update(entry, None);
        }
        let token = self.next_token;
        self.next_token += 1;
        let request = self.confirmation_request(&entry, token, Some(from));
        self.store_state.updates.insert(
            token,
            PendingUpdate {
                entry: Box::new(entry),
            },
        );
        self.platform
            .deliver(ShellMessage::ConfirmationRequest(Box::new(request)));
    }

    /// The answer to the confirmation of an update that asks for something
    /// new. Confirming grants what the new version declares, as an install.
    pub(super) fn answer_update(&mut self, a: ConfirmationAnswer) {
        let Some(p) = self.store_state.updates.remove(&a.token) else {
            return;
        };
        let entry = *p.entry;
        let id = entry.manifest.id.clone();
        if a.decision == Decision::Cancel || !self.persisted.addons.contains_key(&id) {
            let _ = std::fs::remove_dir_all(&entry.package);
            return self.publish_store();
        }
        if entry.manifest.tier == Tier::Native && !a.native_acknowledged {
            self.store_state.updates.insert(
                a.token,
                PendingUpdate {
                    entry: Box::new(entry),
                },
            );
            return self.notice(
                None,
                UserMessage::new("import.error.native-not-acknowledged"),
            );
        }
        let grants = Grants::from_confirmation(&entry.manifest.required, &entry.manifest.optional);
        self.apply_update(entry, Some(grants));
    }

    /// Puts the staged package of `entry` in place of the installed one.
    /// Data, settings and keychain items stay. Grants stay unless `grants`
    /// replaces them. The crash-guard quarantine is cleared: the new version
    /// starts fresh. The addon starts again if the user had it enabled.
    fn apply_update(&mut self, mut entry: Entry, grants: Option<Grants>) {
        let id = entry.manifest.id.clone();
        let Some(enabled) = self.persisted.addons.get(&id).map(|i| i.enabled) else {
            let _ = std::fs::remove_dir_all(&entry.package);
            return;
        };
        // Swap the folders first: a running instance keeps its open files,
        // and a failure leaves the installed version as it was.
        let target = self.store.packages_dir().join(&id);
        self.store_state.staged += 1;
        let backup = self
            .store
            .staging_dir()
            .join(format!("{id}-old-{}", self.store_state.staged));
        let swapped = std::fs::rename(&target, &backup)
            .or_else(|e| match e.kind() {
                std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(e),
            })
            .and_then(|()| {
                std::fs::create_dir_all(self.store.packages_dir())?;
                std::fs::rename(&entry.package, &target).inspect_err(|_| {
                    let _ = std::fs::rename(&backup, &target);
                })
            });
        if let Err(err) = swapped {
            self.log(format!(
                "pandore-core: {id}: cannot replace the package: {err}"
            ));
            let _ = std::fs::remove_dir_all(&entry.package);
            return self.store_error(UserMessage::new("store.error.cannot-write"));
        }
        self.stop_instance(&id);
        let _ = self.store.clear_marker(&id);
        let _ = std::fs::remove_dir_all(&backup);
        entry.package = target.clone();
        // The pin of the binary as it now lies, so the start does not ask again.
        if entry.manifest.tier == Tier::Native {
            let _ = self.inspect_entry(&mut entry);
        }
        let inst = self.persisted.addons.get_mut(&id).unwrap();
        inst.package = target;
        inst.origin = entry.origin.clone();
        inst.quarantined = false;
        inst.failures.clear();
        if let Some(g) = grants {
            inst.grants = g;
        }
        inst.binary = entry.inspection.as_ref().map(|i| PinnedBinary {
            sha256: i.sha256.clone(),
            package_sha256: Some(i.package_sha256.clone()),
            signature: i.signature,
        });
        let name = self.text(&entry, &entry.manifest.name);
        let version = entry.manifest.version.to_string();
        self.addons.insert(id.clone(), entry);
        self.persist();
        self.notice(
            None,
            UserMessage::new("addon.notice.updated")
                .with("name", name)
                .with("version", version),
        );
        self.publish();
        if enabled {
            self.enable(&id, false);
        }
        self.publish_store();
    }

    pub(super) fn publish_store(&self) {
        if !self.store_state.opened {
            return;
        }
        let st = &self.store_state;
        let mut entries = Vec::new();
        for s in st.sources.sources.iter().filter(|s| s.enabled) {
            let Some(index) = st.listings.get(&s.id).and_then(|l| l.index.as_ref()) else {
                continue;
            };
            for a in &index.addons {
                // An import waiting for its confirmation is not installed yet.
                let installed = self
                    .addons
                    .get(&a.id)
                    .filter(|e| !self.pending_import(&a.id, e));
                let update = self
                    .update_for(&a.id)
                    .is_some_and(|(src, l)| src == s.id && l.version == a.version);
                entries.push(StoreEntry {
                    source: s.id.clone(),
                    source_name: sources::source_name(&s.url),
                    official: s.official,
                    id: a.id.clone(),
                    name: sources::localized(&a.name, &self.chain)
                        .unwrap_or(&a.id)
                        .to_string(),
                    description: sources::localized(&a.description, &self.chain)
                        .unwrap_or_default()
                        .to_string(),
                    icon: a.icon.clone(),
                    version: a.version.to_string(),
                    tier: a.tier,
                    origin: a.origin.clone(),
                    badges: badges(
                        &a.badge_manifest(),
                        &self.local,
                        &self.table,
                        Catalog::builtin(),
                    ),
                    installable_here: a.artifact_for(self.local.os, self.local.arch).is_some(),
                    installed: installed.is_some(),
                    installed_from: installed
                        .and_then(|e| e.origin.as_ref())
                        .map(|o| o.source_id.clone()),
                    installed_version: installed.map(|e| e.manifest.version.to_string()),
                    update,
                    update_asks: update
                        && installed.is_some_and(|e| !a.asks_nothing_new(&e.manifest)),
                });
            }
        }
        let sources = st
            .sources
            .sources
            .iter()
            .map(|s| {
                let l = st.listings.get(&s.id);
                SourceView {
                    id: s.id.clone(),
                    name: sources::source_name(&s.url),
                    url: s.url.clone(),
                    official: s.official,
                    enabled: s.enabled,
                    fetching: l.is_some_and(|l| l.fetching),
                    fetched_at: l.and_then(|l| l.fetched_at),
                    error: l.and_then(|l| l.error.clone()),
                }
            })
            .collect();
        self.platform
            .deliver(ShellMessage::Store(Box::new(StoreView {
                official_present: self.source(OFFICIAL_SOURCE_ID).is_some(),
                sources,
                entries,
                // A download waiting for its confirmation still reads as installing.
                installing: st
                    .installing
                    .iter()
                    .cloned()
                    .chain(self.addons.iter().filter_map(|(id, e)| {
                        let o = e.origin.as_ref()?;
                        self.pending_import(id, e)
                            .then(|| (o.source_id.clone(), id.clone()))
                    }))
                    .collect(),
                check_updates: st.sources.check_updates,
                auto_update: st.sources.auto_update,
            })));
    }
}
