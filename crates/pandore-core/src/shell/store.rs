//! The engine's side of addon sources (DECISIONS.md, "Addon sources"):
//! the user's list, fetching indexes when the store is opened or refreshed,
//! and installing a listed addon through the one import path.
//!
//! Order of an install: download into memory, compare the SHA-256 with the
//! index, only then unpack into `staging/`, check the manifest against the
//! index entry, and hand over to the usual confirmation. Nothing runs before
//! the user confirms; a cancel deletes the staged package.

use std::collections::{BTreeMap, BTreeSet};

use super::{CoreMsg, Engine};
use crate::UserMessage;
use crate::bus::{Decision, ShellInput, ShellMessage, SourceView, StoreEntry, StoreView};
use crate::capabilities::Catalog;
use crate::compatibility::badges;
use crate::manifest;
use crate::services::{FetchFailure, FetchSink};
use crate::sources::{
    self, Index, IndexAddon, MAX_ARTIFACT_BYTES, MAX_INDEX_BYTES, OFFICIAL_SOURCE_ID, Origin,
    Source, SourcesState,
};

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
    },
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
    /// The store was opened once: from then on, changes are published.
    opened: bool,
    staged: u64,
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
                    self.notice(None, UserMessage::new("storage.corrupt"));
                }
            }
            Err(e) => {
                eprintln!("pandore-core: cannot read sources: {e}");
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
            eprintln!("pandore-core: cannot save sources: {e}");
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
            Err(e) => eprintln!("pandore-core: cached index of {source}: {}", e.key),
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
                            eprintln!("pandore-core: cannot cache index of {source}: {e}");
                        }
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
            } => {
                self.store_state
                    .installing
                    .remove(&(source.clone(), addon.id.clone()));
                match result {
                    Ok(bytes) => self.finish_install(&source, &url, &sha256, &addon, &bytes),
                    Err(f) => self.store_error(fetch_message(f)),
                }
                self.publish_store();
            }
        }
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
        let Some(artifact) = addon.artifact_for(self.local.os, self.local.arch).cloned() else {
            return self.store_error(
                UserMessage::new("store.error.no-artifact")
                    .with("os", self.local.os.as_str())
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
        self.store_state.staged += 1;
        let dir = self
            .store
            .staging_dir()
            .join(format!("{}-{}", addon.id, self.store_state.staged));
        let _ = std::fs::remove_dir_all(&dir);
        if std::fs::create_dir_all(&dir).is_err() {
            return self.store_error(UserMessage::new("store.error.cannot-write"));
        }
        if let Err(message) = sources::unpack(bytes, &dir) {
            let _ = std::fs::remove_dir_all(&dir);
            return self.store_error(message);
        }
        let validated = match manifest::load(&dir, Catalog::builtin()) {
            Ok(v) => v,
            Err(issues) => {
                let _ = std::fs::remove_dir_all(&dir);
                let errors = issues.into_iter().map(|i| i.message).collect();
                return self
                    .platform
                    .deliver(ShellMessage::ImportRejected { errors });
            }
        };
        if !addon.matches(&validated.manifest) {
            let _ = std::fs::remove_dir_all(&dir);
            return self.store_error(
                UserMessage::new("store.error.manifest-mismatch").with("id", &addon.id),
            );
        }
        let origin = Origin {
            source_id: source.to_string(),
            source_url,
            artifact_url: url.to_string(),
        };
        self.import_validated(validated, dir, url.to_string(), Some(origin));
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
                let installed = self.addons.get(&a.id);
                entries.push(StoreEntry {
                    source: s.id.clone(),
                    source_name: sources::source_name(&s.url),
                    official: s.official,
                    id: a.id.clone(),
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
                installing: st.installing.iter().cloned().collect(),
            })));
    }
}
