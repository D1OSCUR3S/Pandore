//! The interface to the shell (unstable): the `Platform` trait the shell
//! implements, and the `Core` facade it drives. One core thread owns all state;
//! everything reaches it through a channel. Nothing here is `extern "C"`: the C
//! ABI comes with the first shell (Step 5).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use crate::UserMessage;
use crate::addon_settings::{SettingKind, SettingOption, SettingValues, effective};
use crate::bus::{
    AddonEvent, AddonSender, AddonSummary, BinaryLine, ConfirmationAnswer, ConfirmationRequest,
    Decision, PermissionLine, SendError, SettingView, ShellInput, ShellMessage, WidgetEvent,
    WingRef, WingView, addon_queue,
};
use crate::capabilities::{Arch, CapabilityEntry, Catalog, Grants, Os, ProvidedSet, StaticTable};
use crate::compatibility::{Badge, Local, badges};
use crate::crash_guard::{QuarantinePolicy, check_markers_at_launch, record_failure};
use crate::host::HostLimits;
use crate::l10n::locale_chain;
use crate::lifecycle::{AddonState, Event, next};
use crate::manifest::{self, Manifest, Tier, Validated, host_api};
use crate::runtime::{AddonContext, AddonInstance, AddonRuntime, Failure, Report, ReportSink};
use crate::services::Services;
use crate::storage::{CoreState, InstalledAddon, PinnedBinary, StorageError, Store};
use crate::tree::{ShellNode, TreeContext, TreeLimits, resolve, resolve_transient, split_wings};
use crate::wings::{Available, Placement, ShownWings, WingPlace};

mod store;

/// What the core needs from the platform. Implemented by each shell, and by a
/// fake in tests.
pub trait Platform: Send + Sync + 'static {
    /// Where the core keeps its files.
    fn data_dir(&self) -> PathBuf;
    /// Bundled addons, one package directory each.
    fn bundled_dir(&self) -> Option<PathBuf>;
    /// The user's locales, most preferred first.
    fn user_locales(&self) -> Vec<String>;
    fn local_target(&self) -> (Os, Arch);
    /// The capabilities this shell provides on this machine (data, not code).
    fn provided_capabilities(&self) -> Vec<String>;
    fn now_unix_secs(&self) -> u64;
    /// Called on the core thread, never on the main thread.
    fn deliver(&self, message: ShellMessage);
    /// The services behind capabilities. None by default.
    fn services(&self) -> Services {
        Services::default()
    }
    /// A line for the diagnostic log: a failure the core handles by itself, or
    /// a line an addon wrote. Called on the core thread. The default writes to
    /// standard error. A shell with no standard error (an application with a
    /// graphical subsystem on Windows) keeps the lines in a file instead.
    fn log(&self, line: &str) {
        eprintln!("{line}");
    }
}

/// Host settings. Defaults: docs/DECISIONS.md, "WASM tier from Step 4".
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub queue_capacity: usize,
    pub quarantine: QuarantinePolicy,
    pub tree: TreeLimits,
    pub host: HostLimits,
    /// How often the sources of installed addons are checked for updates,
    /// when the user keeps that on (DECISIONS.md, "Addon update").
    pub update_check: std::time::Duration,
}

impl Settings {
    pub const DEFAULT_QUEUE_CAPACITY: usize = 64;

    pub fn new(queue_capacity: usize) -> Self {
        Self {
            queue_capacity,
            quarantine: QuarantinePolicy::default(),
            tree: TreeLimits::DEFAULT,
            host: HostLimits::DEFAULT,
            update_check: std::time::Duration::from_secs(6 * 3600),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::new(Self::DEFAULT_QUEUE_CAPACITY)
    }
}

pub(crate) enum CoreMsg {
    Shell(ShellInput),
    Report {
        id: Arc<str>,
        generation: u64,
        report: Report,
    },
    /// A store download finished (index or package).
    Fetched {
        job: store::Job,
        result: Result<Vec<u8>, crate::services::FetchFailure>,
    },
    /// Time to look for updates: at launch, then every `update_check`.
    UpdateCheck,
    Shutdown,
}

/// The running core. Dropping it shuts it down and joins every thread.
pub struct Core {
    tx: Sender<CoreMsg>,
    thread: Option<JoinHandle<()>>,
}

impl Core {
    pub fn start(
        platform: Arc<dyn Platform>,
        runtimes: Vec<Box<dyn AddonRuntime>>,
        settings: Settings,
    ) -> Result<Core, StorageError> {
        let store = Store::open(platform.data_dir())?;
        let (tx, rx) = channel();
        let engine_tx = tx.clone();
        let thread = std::thread::Builder::new()
            .name("pandore-core".into())
            .spawn(move || Engine::new(platform, store, runtimes, settings, engine_tx).run(rx))
            .map_err(|e| StorageError::Io {
                path: PathBuf::from("<core thread>"),
                source: e,
            })?;
        Ok(Core {
            tx,
            thread: Some(thread),
        })
    }

    pub fn send(&self, input: ShellInput) {
        let _ = self.tx.send(CoreMsg::Shell(input));
    }

    /// Stops every addon and joins the core thread.
    pub fn shutdown(mut self) {
        self.stop();
    }

    fn stop(&mut self) {
        if let Some(t) = self.thread.take() {
            let _ = self.tx.send(CoreMsg::Shutdown);
            let _ = t.join();
        }
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The package path of the binary that would run on this machine.
fn local_binary(manifest: &Manifest, package: &Path, local: &Local) -> Option<PathBuf> {
    manifest
        .binaries
        .iter()
        .find(|b| b.os == local.os && b.arch == local.arch)
        .map(|b| package.join(&b.path))
}

struct Live {
    generation: u64,
    sender: AddonSender,
    instance: Box<dyn AddonInstance>,
    /// The last page sent to the shell, without its wings.
    tree: Option<ShellNode>,
    /// The wings in the last tree, by wing id.
    wings: BTreeMap<String, Vec<ShellNode>>,
}

struct Entry {
    validated: Validated,
    manifest: Arc<Manifest>,
    package: PathBuf,
    source: String,
    bundled: bool,
    state: AddonState,
    badges: BTreeMap<Os, Badge>,
    token: Option<u64>,
    live: Option<Live>,
    /// Native: the local binary as last inspected, for the pin at confirmation.
    inspection: Option<crate::services::BinaryInspection>,
    /// The value of every declared setting.
    settings: Arc<SettingValues>,
    /// From an addon source. Before confirmation its package is in `staging/`.
    origin: Option<crate::sources::Origin>,
}

struct Engine {
    platform: Arc<dyn Platform>,
    store: Store,
    persisted: CoreState,
    addons: BTreeMap<String, Entry>,
    runtimes: Vec<Box<dyn AddonRuntime>>,
    settings: Settings,
    local: Local,
    provided: Arc<ProvidedSet>,
    services: Services,
    table: StaticTable,
    chain: Vec<String>,
    tx: Sender<CoreMsg>,
    next_token: u64,
    next_generation: u64,
    store_state: store::StoreState,
    /// The wings last sent to the shell.
    shown_wings: ShownWings,
}

impl Engine {
    /// One line for the diagnostic log, through the platform.
    fn log(&self, line: String) {
        self.platform.log(&line);
    }

    fn new(
        platform: Arc<dyn Platform>,
        store: Store,
        runtimes: Vec<Box<dyn AddonRuntime>>,
        settings: Settings,
        tx: Sender<CoreMsg>,
    ) -> Engine {
        let (os, arch) = platform.local_target();
        let services = platform.services();
        let reported = services.adjust(&platform.provided_capabilities());
        let provided = ProvidedSet::local(host_api(), &reported);
        Engine {
            chain: platform.user_locales(),
            local: Local {
                os,
                arch,
                provided: provided.clone(),
            },
            provided: Arc::new(provided),
            services,
            table: StaticTable::builtin(),
            platform,
            store,
            persisted: CoreState::default(),
            addons: BTreeMap::new(),
            runtimes,
            settings,
            tx,
            next_token: 1,
            next_generation: 1,
            store_state: store::StoreState::default(),
            shown_wings: ShownWings::default(),
        }
    }

    fn run(mut self, rx: Receiver<CoreMsg>) {
        self.launch();
        self.update_wings();
        let tx = self.tx.clone();
        let every = self.settings.update_check;
        // Ends at the first send after the core is gone.
        let _ = std::thread::Builder::new()
            .name("pandore-updates".into())
            .spawn(move || {
                while tx.send(CoreMsg::UpdateCheck).is_ok() {
                    std::thread::sleep(every);
                }
            });
        for msg in rx {
            match msg {
                CoreMsg::Shell(input) => self.handle(input),
                CoreMsg::Report {
                    id,
                    generation,
                    report,
                } => self.on_report(&id, generation, report),
                CoreMsg::Fetched { job, result } => self.on_fetched(job, result),
                CoreMsg::UpdateCheck => self.check_updates(),
                CoreMsg::Shutdown => break,
            }
            self.update_wings();
        }
        let live: Vec<String> = self
            .addons
            .iter()
            .filter(|(_, e)| e.live.is_some())
            .map(|(id, _)| id.clone())
            .collect();
        for id in live {
            self.stop_instance(&id);
        }
    }

    // ---- launch ----

    fn launch(&mut self) {
        match self.store.load_state() {
            Ok(loaded) => {
                self.persisted = loaded.value;
                if loaded.corrupt {
                    if let Some(detail) = &loaded.detail {
                        self.log(detail.clone());
                    }
                    self.notice(None, UserMessage::new("storage.corrupt"));
                }
            }
            Err(e) => {
                self.log(format!("pandore-core: cannot read state: {e}"));
                self.notice(None, e.user_message());
            }
        }
        let now = self.platform.now_unix_secs();
        let failed_at_launch: Vec<String> = match check_markers_at_launch(
            &self.store,
            &mut self.persisted,
            now,
            self.settings.quarantine,
        ) {
            Ok(list) => list.into_iter().map(|f| f.id).collect(),
            Err(e) => {
                self.log(format!("pandore-core: crash markers: {e}"));
                Vec::new()
            }
        };

        self.load_sources();
        // Downloads never confirmed (the app quit or crashed meanwhile).
        let _ = std::fs::remove_dir_all(self.store.staging_dir());

        let installed: Vec<(String, InstalledAddon)> = self
            .persisted
            .addons
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut to_start = Vec::new();
        let bundled_dir = self.platform.bundled_dir();
        for (id, mut inst) in installed {
            // A bundled addon lives in the running app, not where the app was
            // when it was first enabled (a dev build, an older copy).
            if inst.bundled
                && let (Some(dir), Some(name)) = (&bundled_dir, inst.package.file_name())
            {
                inst.package = dir.join(name);
            }
            let validated = match self.validate(&inst.package, &id) {
                Ok(v) => v,
                Err(_) => {
                    self.notice(
                        Some(&id),
                        UserMessage::new("addon.notice.package-unreadable").with("id", &id),
                    );
                    continue;
                }
            };
            let state = if inst.quarantined {
                AddonState::Quarantined
            } else if failed_at_launch.contains(&id) {
                AddonState::Failed
            } else if inst.enabled {
                to_start.push(id.clone());
                AddonState::Disabled
            } else {
                AddonState::Disabled
            };
            let source = inst.origin.as_ref().map_or_else(
                || inst.package.display().to_string(),
                |o| o.artifact_url.clone(),
            );
            self.insert(validated, inst.package.clone(), source, inst.bundled, state);
            self.addons.get_mut(&id).unwrap().origin = inst.origin.clone();
            if failed_at_launch.contains(&id) {
                self.notice(
                    Some(&id),
                    UserMessage::new("addon.failure.crashed-last-launch").with("id", &id),
                );
            }
        }
        self.scan_bundled();
        self.publish();
        for id in to_start {
            self.enable(&id, false);
        }
    }

    fn scan_bundled(&mut self) {
        let Some(dir) = self.platform.bundled_dir() else {
            return;
        };
        let Ok(read) = std::fs::read_dir(&dir) else {
            return;
        };
        let mut packages: Vec<PathBuf> = read
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_dir())
            .collect();
        packages.sort();
        for package in packages {
            match manifest::load(&package, Catalog::builtin()) {
                Ok(v) => {
                    let id = v.manifest.id.clone();
                    if self.addons.contains_key(&id) {
                        continue;
                    }
                    self.log_warnings(&v);
                    let source = package.display().to_string();
                    self.insert(v, package, source, true, AddonState::Validated);
                }
                Err(issues) => {
                    for i in &issues {
                        self.log(format!("pandore-core: bundled {}: {i}", package.display()));
                    }
                    let name = package
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    self.notice(
                        None,
                        UserMessage::new("addon.error.bundled-invalid").with("package", name),
                    );
                }
            }
        }
    }

    fn validate(&self, package: &Path, expected_id: &str) -> Result<Validated, ()> {
        match manifest::load(package, Catalog::builtin()) {
            Ok(v) if v.manifest.id == expected_id => {
                self.log_warnings(&v);
                Ok(v)
            }
            Ok(v) => {
                self.log(format!(
                    "pandore-core: {} now declares id {}",
                    package.display(),
                    v.manifest.id
                ));
                Err(())
            }
            Err(issues) => {
                for i in &issues {
                    self.log(format!("pandore-core: {}: {i}", package.display()));
                }
                Err(())
            }
        }
    }

    fn log_warnings(&self, v: &Validated) {
        for w in &v.warnings {
            self.log(format!("pandore-core: {}: {w}", v.manifest.id));
        }
    }

    fn insert(
        &mut self,
        validated: Validated,
        package: PathBuf,
        source: String,
        bundled: bool,
        state: AddonState,
    ) {
        let entry = self.make_entry(validated, package, source, bundled, state);
        self.addons.insert(entry.manifest.id.clone(), entry);
    }

    fn make_entry(
        &self,
        validated: Validated,
        package: PathBuf,
        source: String,
        bundled: bool,
        state: AddonState,
    ) -> Entry {
        let manifest = Arc::new(validated.manifest.clone());
        let mut badges = badges(&manifest, &self.local, &self.table, Catalog::builtin());
        // A local binary that cannot run here is "does not work", never spawned.
        if let Some(path) = local_binary(&manifest, &package, &self.local)
            && let Some(badge) = badges.get_mut(&self.local.os)
            && badge.state.can_run()
            && let Err(problem) = crate::binary::check(&path, self.local.os, self.local.arch)
        {
            *badge = crate::compatibility::Badge {
                state: crate::compatibility::BadgeState::DoesNotWork,
                reasons: vec![UserMessage::new(problem.key())],
            };
        }
        let id = manifest.id.clone();
        let stored = match self.store.settings(&id) {
            Ok(loaded) => {
                if loaded.corrupt {
                    if let Some(detail) = &loaded.detail {
                        self.log(detail.clone());
                    }
                    self.notice(
                        Some(&id),
                        UserMessage::new("storage.corrupt").with("id", &id),
                    );
                }
                loaded.value
            }
            Err(err) => {
                self.log(format!("pandore-core: {id}: {err}"));
                SettingValues::new()
            }
        };
        let settings = Arc::new(effective(&manifest.settings, &stored));
        Entry {
            validated,
            manifest,
            package,
            source,
            bundled,
            state,
            badges,
            token: None,
            live: None,
            inspection: None,
            settings,
            origin: None,
        }
    }

    // ---- shell inputs ----

    fn handle(&mut self, input: ShellInput) {
        match input {
            ShellInput::Import { package, source } => self.import(package, source),
            ShellInput::Answer(answer) => self.answer(answer),
            ShellInput::Enable {
                id,
                warning_acknowledged,
            } => self.enable(&id, warning_acknowledged),
            ShellInput::Disable { id } => self.disable(&id),
            ShellInput::Uninstall { id } => self.uninstall(&id),
            ShellInput::SetSetting { id, setting, value } => self.set_setting(&id, &setting, value),
            ShellInput::Widget { id, event } => self.widget(&id, event),
            ShellInput::SetWingPlace { id, wing, place } => self.set_wing_place(&id, &wing, place),
            ShellInput::SetWingOrder { order } => self.set_wing_order(order),
            other => self.store_input(other),
        }
    }

    fn import(&mut self, package: PathBuf, source: String) {
        match manifest::load(&package, Catalog::builtin()) {
            Ok(v) => self.import_validated(v, package, source, None),
            Err(issues) => {
                let errors = issues.into_iter().map(|i| i.message).collect();
                self.platform
                    .deliver(ShellMessage::ImportRejected { errors });
            }
        }
    }

    /// The one import path, for a picked folder and for a store download
    /// (`origin`, package in `staging/`).
    fn import_validated(
        &mut self,
        validated: Validated,
        package: PathBuf,
        source: String,
        origin: Option<crate::sources::Origin>,
    ) {
        let id = validated.manifest.id.clone();
        if self.addons.contains_key(&id) {
            // Updating an installed addon is open (addon removal and update).
            // A source never replaces an addon, whatever installed it.
            if origin.is_some() {
                let _ = std::fs::remove_dir_all(&package);
            }
            let errors = vec![UserMessage::new("import.error.already-installed").with("id", &id)];
            self.platform
                .deliver(ShellMessage::ImportRejected { errors });
            return;
        }
        self.log_warnings(&validated);
        self.insert(validated, package, source, false, AddonState::Validated);
        self.addons.get_mut(&id).unwrap().origin = origin;
        self.request_confirmation(&id);
    }

    /// Inspects the local native binary. `Err` when its signature is
    /// present but broken: such a binary is never confirmed or run.
    fn inspect(&mut self, id: &str) -> Result<(), ()> {
        let mut e = self.addons.remove(id).unwrap();
        let result = self.inspect_entry(&mut e);
        self.addons.insert(id.to_string(), e);
        result
    }

    fn inspect_entry(&self, e: &mut Entry) -> Result<(), ()> {
        let id = e.manifest.id.clone();
        let (Some(inspector), Some(path)) = (
            self.services.inspector.clone(),
            local_binary(&e.manifest, &e.package, &self.local),
        ) else {
            return Ok(());
        };
        let inspection = match inspector.inspect(&path, &e.package) {
            Ok(i) => Some(i),
            Err(err) => {
                self.log(format!(
                    "pandore-core: {id}: cannot inspect the binary: {}",
                    err.0
                ));
                None
            }
        };
        let invalid = inspection
            .as_ref()
            .is_some_and(|i| i.signature == crate::services::Signature::Invalid);
        e.inspection = inspection;
        if invalid { Err(()) } else { Ok(()) }
    }

    fn request_confirmation(&mut self, id: &str) {
        if self.addons[id].manifest.tier == Tier::Native && self.inspect(id).is_err() {
            let message = UserMessage::new("import.error.signature-invalid");
            if self.persisted.addons.contains_key(id) {
                self.transition(id, Event::Disable);
                if let Some(inst) = self.persisted.addons.get_mut(id) {
                    inst.enabled = false;
                }
                self.persist();
                self.notice(Some(id), message);
            } else if self.addons[id].bundled {
                self.notice(Some(id), message);
            } else {
                self.discard(id);
                self.platform.deliver(ShellMessage::ImportRejected {
                    errors: vec![message],
                });
            }
            self.publish();
            return;
        }
        if !self.transition(id, Event::RequestConfirmation) {
            return;
        }
        let token = self.next_token;
        self.next_token += 1;
        self.addons.get_mut(id).unwrap().token = Some(token);
        // A bundled addon ships with Pandore: enabling it is the consent, so
        // the core answers for the user (DECISIONS.md, "Addons"). A broken
        // signature was still refused above.
        if self.addons[id].bundled {
            return self.answer(ConfirmationAnswer {
                token,
                decision: Decision::Confirm,
                native_acknowledged: true,
            });
        }
        let request = self.confirmation_request(&self.addons[id], token, None);
        self.platform
            .deliver(ShellMessage::ConfirmationRequest(Box::new(request)));
        self.publish();
    }

    fn confirmation_request(
        &self,
        e: &Entry,
        token: u64,
        update_from: Option<String>,
    ) -> ConfirmationRequest {
        let m = &e.manifest;
        let native = m.tier == Tier::Native;
        let lines = |entries: &[CapabilityEntry]| {
            entries
                .iter()
                .map(|c| PermissionLine {
                    disclosed_only: crate::compatibility::from_os(m, &c.name, Catalog::builtin()),
                    capability: c.name.clone(),
                    scope: c.scope.clone(),
                    title_key: format!("permission.{}.title", c.name),
                    description_key: format!("permission.{}.description", c.name),
                    addon_reason: c.reason.as_deref().map(|k| self.text(e, k)),
                })
                .collect()
        };
        ConfirmationRequest {
            token,
            id: m.id.clone(),
            version: m.version.to_string(),
            tier: m.tier,
            name: self.text(e, &m.name),
            description: self.text(e, &m.description),
            authors: m.authors.clone(),
            homepage: m.homepage.clone(),
            source: e.source.clone(),
            badges: e.badges.clone(),
            required: lines(&m.required),
            optional: lines(&m.optional),
            native_warning: (m.tier == Tier::Native)
                .then(|| UserMessage::new("import.warning.native")),
            unsigned_notice: UserMessage::new("import.notice.unsigned"),
            binaries: m
                .binaries
                .iter()
                .map(|b| BinaryLine {
                    os: b.os,
                    arch: b.arch,
                    local: b.os == self.local.os && b.arch == self.local.arch,
                })
                .collect(),
            inspection: e.inspection.clone(),
            unsandboxed_warning: (native && !e.inspection.as_ref().is_some_and(|i| i.app_sandbox))
                .then(|| UserMessage::new("import.warning.native-unsandboxed")),
            quarantine_notice: e
                .inspection
                .as_ref()
                .is_some_and(|i| i.download_quarantine)
                .then(|| UserMessage::new("import.notice.may-be-blocked")),
            origin: e.origin.as_ref().map(|o| crate::bus::OriginView {
                source_id: o.source_id.clone(),
                source_name: crate::sources::source_name(&o.source_url),
                source_url: o.source_url.clone(),
                official: o.source_id == crate::sources::OFFICIAL_SOURCE_ID,
            }),
            update_from,
        }
    }

    fn answer(&mut self, a: ConfirmationAnswer) {
        if self.store_state.has_update(a.token) {
            return self.answer_update(a);
        }
        let Some(id) = self
            .addons
            .iter()
            .find(|(_, e)| e.token == Some(a.token))
            .map(|(id, _)| id.clone())
        else {
            self.notice(None, UserMessage::new("import.error.unknown-request"));
            return;
        };
        let e = &self.addons[&id];
        let bundled = e.bundled;
        if a.decision == Decision::Cancel && self.persisted.addons.contains_key(&id) {
            // A new confirmation of an installed addon (changed binary) was
            // cancelled: it stays installed, disabled.
            self.addons.get_mut(&id).unwrap().token = None;
            self.transition(&id, Event::Disable);
            self.persisted.addons.get_mut(&id).unwrap().enabled = false;
            self.persist();
            self.publish();
            return;
        }
        if a.decision == Decision::Cancel {
            self.addons.get_mut(&id).unwrap().token = None;
            match next(AddonState::AwaitingConfirmation, Event::Cancel { bundled }) {
                Ok(Some(state)) => self.addons.get_mut(&id).unwrap().state = state,
                _ => self.discard(&id),
            }
            self.publish();
            self.publish_store();
            return;
        }
        if e.manifest.tier == Tier::Native && !a.native_acknowledged {
            self.notice(
                Some(&id),
                UserMessage::new("import.error.native-not-acknowledged"),
            );
            return;
        }
        // A store package leaves `staging/` for good only now.
        if e.origin.is_some() && e.package.starts_with(self.store.staging_dir()) {
            let target = self.store.packages_dir().join(&id);
            let moved = std::fs::create_dir_all(self.store.packages_dir()).and_then(|()| {
                let _ = std::fs::remove_dir_all(&target);
                std::fs::rename(&e.package, &target)
            });
            if let Err(err) = moved {
                self.log(format!(
                    "pandore-core: {id}: cannot keep the package: {err}"
                ));
                self.discard(&id);
                self.notice(None, UserMessage::new("store.error.cannot-write"));
                self.publish();
                return;
            }
            let entry = self.addons.get_mut(&id).unwrap();
            entry.package = target;
        }
        let e = &self.addons[&id];
        let grants = Grants::from_confirmation(&e.manifest.required, &e.manifest.optional);
        let can_start = self.can_start(&id);
        let installed = InstalledAddon {
            package: e.package.clone(),
            bundled,
            enabled: can_start.is_ok(),
            quarantined: false,
            grants,
            // A new confirmation keeps the failure history of the crash guard.
            failures: self
                .persisted
                .addons
                .get(&id)
                .map(|i| i.failures.clone())
                .unwrap_or_default(),
            binary: e.inspection.as_ref().map(|i| PinnedBinary {
                sha256: i.sha256.clone(),
                package_sha256: Some(i.package_sha256.clone()),
                signature: i.signature,
            }),
            origin: e.origin.clone(),
            wings_placed: self
                .persisted
                .addons
                .get(&id)
                .is_some_and(|i| i.wings_placed),
        };
        self.persisted.addons.insert(id.clone(), installed);
        if !self.persist() {
            self.persisted.addons.remove(&id);
            return;
        }
        self.addons.get_mut(&id).unwrap().token = None;
        self.transition(
            &id,
            Event::Confirm {
                start: can_start.is_ok(),
            },
        );
        match can_start {
            Ok(()) => self.start_instance(&id),
            Err(message) => self.notice(Some(&id), message),
        }
        self.publish();
        self.publish_store();
    }

    /// Whether an installed addon can run here: a runtime for its tier and a
    /// badge that allows it. Missing grants ask for a new confirmation at start.
    fn can_start(&self, id: &str) -> Result<(), UserMessage> {
        let e = &self.addons[id];
        if !self.runtimes.iter().any(|r| r.tier() == e.manifest.tier) {
            let key = match e.manifest.tier {
                Tier::Native => "addon.notice.native-not-supported",
                Tier::Wasm => "addon.notice.tier-not-supported",
            };
            return Err(UserMessage::new(key));
        }
        let badge = &e.badges[&self.local.os];
        if !badge.state.can_run() {
            return Err(
                UserMessage::new("addon.notice.cannot-run-here").with("badge", badge.state.key())
            );
        }
        Ok(())
    }

    fn enable(&mut self, id: &str, warning_acknowledged: bool) {
        let Some(e) = self.addons.get(id) else { return };
        let event = match e.state {
            AddonState::Validated if e.bundled => return self.request_confirmation(id),
            AddonState::Quarantined if !warning_acknowledged => {
                return self.notice(Some(id), UserMessage::new("addon.warning.quarantined"));
            }
            AddonState::Quarantined => Event::EnableAfterWarning,
            _ => Event::Enable,
        };
        if !self.persisted.addons.contains_key(id) {
            return;
        }
        if let Err(message) = self.can_start(id) {
            return self.notice(Some(id), message);
        }
        if !self.transition(id, event) {
            return;
        }
        let inst = self.persisted.addons.get_mut(id).unwrap();
        inst.enabled = true;
        if event == Event::EnableAfterWarning {
            inst.quarantined = false;
            inst.failures.clear();
        }
        self.persist();
        self.start_instance(id);
        self.publish();
    }

    fn disable(&mut self, id: &str) {
        if !self
            .addons
            .get(id)
            .is_some_and(|e| matches!(next(e.state, Event::Disable), Ok(Some(_))))
        {
            return;
        }
        self.stop_instance(id);
        let _ = self.store.clear_marker(id);
        self.transition(id, Event::Disable);
        if let Some(inst) = self.persisted.addons.get_mut(id) {
            inst.enabled = false;
            self.persist();
        }
        self.publish();
    }

    fn uninstall(&mut self, id: &str) {
        let Some(e) = self.addons.get(id) else { return };
        if e.bundled {
            return self.notice(
                Some(id),
                UserMessage::new("addon.error.cannot-uninstall-bundled"),
            );
        }
        if e.token.is_some() {
            // A confirmation is open: answer it first.
            return;
        }
        self.stop_instance(id);
        let _ = self.store.clear_marker(id);
        if let Err(err) = self.store.remove_addon_data(id) {
            self.log(format!("pandore-core: {id}: {err}"));
            return self.notice(Some(id), err.user_message());
        }
        // A store package is ours to delete; a picked folder never is.
        let store_package = self
            .persisted
            .addons
            .get(id)
            .filter(|i| i.origin.is_some() && i.package.starts_with(self.store.packages_dir()))
            .map(|i| i.package.clone());
        if let Some(dir) = store_package
            && let Err(err) = std::fs::remove_dir_all(&dir)
        {
            self.log(format!(
                "pandore-core: {id}: cannot delete {}: {err}",
                dir.display()
            ));
        }
        self.persisted.addons.remove(id);
        self.persisted.wings.retain(|p| p.addon != id);
        self.persist();
        self.addons.remove(id);
        self.platform
            .deliver(ShellMessage::Uninstalled { id: id.to_string() });
        self.publish();
        self.publish_store();
    }

    fn set_setting(&mut self, id: &str, setting: &str, value: serde_json::Value) {
        let Some(e) = self
            .addons
            .get(id)
            .filter(|_| self.persisted.addons.contains_key(id))
        else {
            return;
        };
        if !e
            .manifest
            .settings
            .iter()
            .any(|d| d.id == setting && d.accepts(&value))
        {
            self.log(format!(
                "pandore-core: {id}: invalid value for setting {setting}, dropped"
            ));
            return;
        }
        let mut values = (*e.settings).clone();
        values.insert(setting.to_string(), value);
        if let Err(err) = self.store.save_settings(id, &values) {
            self.log(format!("pandore-core: {id}: {err}"));
            return self.notice(Some(id), err.user_message());
        }
        let values = Arc::new(values);
        let e = self.addons.get_mut(id).unwrap();
        e.settings = values.clone();
        if let Some(live) = &e.live {
            let _ = live.sender.send_lifecycle(AddonEvent::Settings(values));
        }
        self.publish();
    }

    fn widget(&mut self, id: &str, event: WidgetEvent) {
        let Some(live) = self
            .addons
            .get(id)
            // The first tree is shown before the addon reports `Started`.
            .filter(|e| matches!(e.state, AddonState::Running | AddonState::Starting))
            .and_then(|e| e.live.as_ref())
        else {
            return;
        };
        if !live.tree.as_ref().is_some_and(|t| t.has_id(&event.node)) {
            self.log(format!(
                "pandore-core: {id}: event for unknown node {}, dropped",
                event.node
            ));
            return;
        }
        if live.sender.send_widget(event) == Err(SendError::Full) {
            self.log(format!(
                "pandore-core: {id}: event queue full, widget event dropped"
            ));
        }
    }

    // ---- instances ----

    fn start_instance(&mut self, id: &str) {
        let bundled = self.addons[id].bundled;
        if self.addons[id].manifest.tier == Tier::Native && self.binary_changed(id) {
            if !bundled {
                self.notice(Some(id), UserMessage::new("addon.notice.binary-changed"));
            }
            self.request_confirmation(id);
            return;
        }
        let Some(inst) = self.persisted.addons.get(id) else {
            return;
        };
        // Confirming grants everything declared: anything missing comes from
        // a changed package (or an older Pandore), so the user is asked again.
        if self.addons[id]
            .manifest
            .declared()
            .any(|c| !inst.grants.is_granted(c))
        {
            if !bundled {
                self.notice(Some(id), UserMessage::new("addon.notice.package-changed"));
            }
            self.request_confirmation(id);
            return;
        }
        let grants = Arc::new(inst.grants.clone());
        let e = &self.addons[id];
        let Some(runtime) = self
            .runtimes
            .iter_mut()
            .find(|r| r.tier() == e.manifest.tier)
        else {
            return;
        };
        let kv = if e.manifest.declared().any(|c| c == "storage.kv")
            && grants.is_granted("storage.kv")
            && self.provided.provides("storage.kv")
        {
            match self.store.kv(id) {
                Ok(loaded) => {
                    if loaded.corrupt {
                        if let Some(detail) = &loaded.detail {
                            self.platform.log(detail);
                        }
                        self.platform.deliver(ShellMessage::Notice {
                            id: Some(id.to_string()),
                            message: UserMessage::new("storage.corrupt").with("id", id),
                        });
                    }
                    Some(loaded.value)
                }
                Err(err) => {
                    self.platform.log(&format!("pandore-core: {id}: {err}"));
                    None
                }
            }
        } else {
            None
        };
        let generation = self.next_generation;
        self.next_generation += 1;
        let (sender, receiver) = addon_queue(self.settings.queue_capacity);
        let context = AddonContext {
            package: e.package.clone(),
            manifest: e.manifest.clone(),
            grants,
            provided: self.provided.clone(),
            kv,
            services: self.services.clone(),
            sender: sender.clone(),
            limits: self.settings.host,
            tree: self.settings.tree,
            log: {
                let platform = self.platform.clone();
                Arc::new(move |line: &str| platform.log(line))
            },
        };
        let sink = ReportSink {
            id: Arc::from(id),
            generation,
            tx: self.tx.clone(),
        };
        if let Err(err) = self.store.set_marker(id) {
            self.platform.log(&format!(
                "pandore-core: {id}: cannot set crash marker: {err}"
            ));
        }
        match runtime.load(context, receiver, sink) {
            Ok(instance) => {
                let _ = sender.send_lifecycle(AddonEvent::Start);
                let settings = self.addons[id].settings.clone();
                if !settings.is_empty() {
                    let _ = sender.send_lifecycle(AddonEvent::Settings(settings));
                }
                self.addons.get_mut(id).unwrap().live = Some(Live {
                    generation,
                    sender,
                    instance,
                    tree: None,
                    wings: BTreeMap::new(),
                });
            }
            Err(err) => self.fail(id, Failure::Load(err)),
        }
    }

    /// Whether the local binary differs from the one the user confirmed: a
    /// new hash, or a worse signature. Without an inspector nothing is pinned.
    fn binary_changed(&mut self, id: &str) -> bool {
        let invalid = self.inspect(id).is_err();
        let now = self.addons[id].inspection.clone();
        let pinned = self.persisted.addons.get(id).and_then(|i| i.binary.clone());
        match (pinned, now) {
            _ if invalid => true,
            (Some(p), Some(n)) => {
                p.sha256 != n.sha256
                    || p.package_sha256.is_some_and(|h| h != n.package_sha256)
                    || n.signature.rank() < p.signature.rank()
            }
            // Pinned, but the binary can no longer be read or inspected.
            (Some(_), None) => self.services.inspector.is_some(),
            (None, Some(_)) => true,
            (None, None) => false,
        }
    }

    fn stop_instance(&mut self, id: &str) {
        if let Some(live) = self.addons.get_mut(id).and_then(|e| e.live.take()) {
            let _ = live.sender.send_lifecycle(AddonEvent::Stop);
            drop(live.sender);
            live.instance.join();
        }
    }

    fn on_report(&mut self, id: &str, generation: u64, report: Report) {
        let current = self
            .addons
            .get(id)
            .and_then(|e| e.live.as_ref())
            .is_some_and(|l| l.generation == generation);
        if !current {
            return;
        }
        match report {
            Report::Started => {
                let _ = self.store.clear_marker(id);
                self.transition(id, Event::Started);
                self.publish();
            }
            Report::Tree(node) => {
                let e = &self.addons[id];
                let text_input = self.persisted.addons.get(id).is_some_and(|inst| {
                    crate::capabilities::check_call(
                        e.manifest.declared(),
                        &inst.grants,
                        &self.provided,
                        "ui.text-input",
                    )
                    .is_ok()
                });
                let cx = TreeContext {
                    strings: &e.validated.strings,
                    chain: &self.chain_for(e),
                    text_input_available: text_input,
                    wings: &e.manifest.wings,
                    limits: self.settings.tree,
                };
                match resolve(&node, &cx) {
                    Ok(tree) => {
                        let (tree, wings) = split_wings(tree);
                        let live = self.addons.get_mut(id).unwrap().live.as_mut().unwrap();
                        live.wings = wings;
                        if live.tree.as_ref() == Some(&tree) {
                            return;
                        }
                        live.tree = Some(tree.clone());
                        self.platform.deliver(ShellMessage::Tree {
                            id: id.to_string(),
                            tree,
                        })
                    }
                    Err(reason) => self.fail(id, Failure::BadTree(reason)),
                }
            }
            // The host checked the node (open terminals, limits).
            Report::Terminal { node, data } => self.platform.deliver(ShellMessage::Terminal {
                id: id.to_string(),
                node,
                data,
            }),
            Report::TerminalClosed { node } => {
                self.platform.deliver(ShellMessage::TerminalClosed {
                    id: id.to_string(),
                    node,
                })
            }
            // The host checked the capability and the duration. The nodes
            // are checked as a header's; no text input in the wings.
            Report::Transient {
                leading,
                trailing,
                duration_ms,
            } => {
                let e = &self.addons[id];
                let cx = TreeContext {
                    strings: &e.validated.strings,
                    chain: &self.chain_for(e),
                    text_input_available: false,
                    wings: &[],
                    limits: self.settings.tree,
                };
                match resolve_transient(leading, trailing, &cx) {
                    Ok((leading, trailing)) => self.platform.deliver(ShellMessage::Transient {
                        id: id.to_string(),
                        leading,
                        trailing,
                        duration_ms,
                    }),
                    Err(reason) => self.fail(id, Failure::BadTree(reason)),
                }
            }
            Report::Log(line) => self.log(format!("[{id}] {line}")),
            Report::Failed(failure) => self.fail(id, failure),
        }
    }

    fn fail(&mut self, id: &str, failure: Failure) {
        self.log(format!("pandore-core: {id} failed: {failure:?}"));
        self.stop_instance(id);
        let _ = self.store.clear_marker(id);
        if !self.transition(id, Event::Failure) {
            return;
        }
        let now = self.platform.now_unix_secs();
        let mut quarantined = false;
        if let Some(inst) = self.persisted.addons.get_mut(id) {
            quarantined = record_failure(&mut inst.failures, now, self.settings.quarantine);
            inst.quarantined = quarantined;
            self.persist();
        }
        self.notice(Some(id), failure.user_message());
        if quarantined {
            self.transition(id, Event::ThresholdReached);
            self.notice(
                Some(id),
                UserMessage::new("addon.quarantined").with("id", id),
            );
        }
        self.publish();
    }

    // ---- helpers ----

    fn transition(&mut self, id: &str, event: Event) -> bool {
        let Some(e) = self.addons.get_mut(id) else {
            return false;
        };
        match next(e.state, event) {
            Ok(Some(state)) => {
                e.state = state;
                true
            }
            Ok(None) => {
                self.addons.remove(id);
                true
            }
            Err(refused) => {
                self.log(format!("pandore-core: {id}: {refused}"));
                false
            }
        }
    }

    /// Forgets an addon that was never installed, and its staged download.
    fn discard(&mut self, id: &str) {
        if let Some(e) = self.addons.remove(id)
            && e.origin.is_some()
            && e.package.starts_with(self.store.staging_dir())
        {
            let _ = std::fs::remove_dir_all(&e.package);
        }
    }

    fn persist(&mut self) -> bool {
        match self.store.save_state(&self.persisted) {
            Ok(()) => true,
            Err(err) => {
                self.log(format!("pandore-core: cannot save state: {err}"));
                self.notice(None, err.user_message());
                false
            }
        }
    }

    fn chain_for(&self, e: &Entry) -> Vec<String> {
        locale_chain(&self.chain, &e.manifest.default_locale)
    }

    fn text(&self, e: &Entry, key: &str) -> String {
        e.validated
            .strings
            .resolve(&self.chain_for(e), key)
            .unwrap_or(key)
            .to_string()
    }

    fn setting_views(&self, e: &Entry) -> Vec<SettingView> {
        e.manifest
            .settings
            .iter()
            .map(|d| SettingView {
                id: d.id.clone(),
                title: self.text(e, &d.title),
                kind: match &d.kind {
                    SettingKind::Choice { options } => SettingKind::Choice {
                        options: options
                            .iter()
                            .map(|o| SettingOption {
                                value: o.value.clone(),
                                title: self.text(e, &o.title),
                            })
                            .collect(),
                    },
                    other => other.clone(),
                },
                value: e.settings[&d.id].clone(),
            })
            .collect()
    }

    fn wing_views(&self, id: &str, e: &Entry) -> Vec<WingView> {
        e.manifest
            .wings
            .iter()
            .map(|w| WingView {
                id: w.id.clone(),
                name: self.text(e, &w.name),
                size: w.size,
                conditional: w.conditional,
                place: self
                    .persisted
                    .wings
                    .iter()
                    .find(|p| p.addon == id && p.wing == w.id)
                    .map(|p| p.place),
                priority: self
                    .persisted
                    .wings
                    .iter()
                    .position(|p| p.addon == id && p.wing == w.id),
            })
            .collect()
    }

    // ---- wings ----

    fn wing_decl(&self, addon: &str, wing: &str) -> Option<crate::wings::WingDecl> {
        let e = self.addons.get(addon)?;
        e.manifest.wings.iter().find(|w| w.id == wing).cloned()
    }

    /// Puts a wing where the user chose, if it fits there.
    fn set_wing_place(&mut self, id: &str, wing: &str, place: Option<WingPlace>) {
        if !self.persisted.addons.contains_key(id) {
            return;
        }
        let Some(decl) = self.wing_decl(id, wing) else {
            return;
        };
        if let Some(place) = place {
            let decls = |a: &str, w: &str| self.wing_decl(a, w);
            if !crate::wings::can_place(&self.persisted.wings, &decls, id, &decl, place) {
                return;
            }
        }
        let before = self.persisted.wings.clone();
        let at = self
            .persisted
            .wings
            .iter()
            .position(|p| p.addon == id && p.wing == wing);
        match (at, place) {
            // A moved wing keeps its priority; a new one comes last.
            (Some(i), Some(place)) => self.persisted.wings[i].place = place,
            (Some(i), None) => {
                self.persisted.wings.remove(i);
            }
            (None, Some(place)) => self.persisted.wings.push(Placement {
                addon: id.to_string(),
                wing: wing.to_string(),
                place,
            }),
            (None, None) => return,
        }
        if !self.persist() {
            self.persisted.wings = before;
        }
        self.publish();
    }

    /// Sets the priority of the placed wings: first in `order` wins a shared
    /// slot. Placed wings missing from `order` keep their order, after it.
    fn set_wing_order(&mut self, order: Vec<WingRef>) {
        let rank = |p: &Placement| {
            order
                .iter()
                .position(|r| r.id == p.addon && r.wing == p.wing)
                .unwrap_or(usize::MAX)
        };
        let before = self.persisted.wings.clone();
        // A stable sort keeps the relative order of the unranked ones.
        self.persisted.wings.sort_by_key(rank);
        if self.persisted.wings == before {
            return;
        }
        if !self.persist() {
            self.persisted.wings = before;
        }
        self.publish();
    }

    /// Applies default places once per installed addon, forgets places of
    /// addons and wings that are gone, then sends the shown wings if they
    /// changed. Runs after every core message.
    fn update_wings(&mut self) {
        let mut changed = false;
        let addons = &self.addons;
        let installed = &self.persisted.addons;
        let before = self.persisted.wings.len();
        // An addon whose package is unreadable keeps its places.
        self.persisted.wings.retain(|p| {
            installed.contains_key(&p.addon)
                && addons
                    .get(&p.addon)
                    .is_none_or(|e| e.manifest.wings.iter().any(|w| w.id == p.wing))
        });
        changed |= self.persisted.wings.len() != before;
        let unplaced: Vec<String> = installed
            .iter()
            .filter(|(id, i)| !i.wings_placed && addons.contains_key(*id))
            .map(|(id, _)| id.clone())
            .collect();
        for id in unplaced {
            let decls: Vec<_> = self.addons[&id].manifest.wings.clone();
            for d in decls {
                let Some(place) = d.place else { continue };
                let lookup = |a: &str, w: &str| self.wing_decl(a, w);
                let taken = self
                    .persisted
                    .wings
                    .iter()
                    .any(|p| p.addon == id && p.wing == d.id);
                if !taken && crate::wings::can_place(&self.persisted.wings, &lookup, &id, &d, place)
                {
                    self.persisted.wings.push(Placement {
                        addon: id.clone(),
                        wing: d.id.clone(),
                        place,
                    });
                }
            }
            self.persisted.addons.get_mut(&id).unwrap().wings_placed = true;
            changed = true;
        }
        if changed {
            self.persist();
            self.publish();
        }

        // The stored order is the user's priority.
        let placements = self.persisted.wings.clone();
        let mut available = BTreeMap::new();
        for (id, e) in &self.addons {
            let live = e.live.as_ref();
            for d in &e.manifest.wings {
                available.insert(
                    (id.clone(), d.id.clone()),
                    Available {
                        decl: d,
                        nodes: live.and_then(|l| l.wings.get(&d.id)),
                    },
                );
            }
        }
        let shown = crate::wings::layout(&placements, &available);
        if shown != self.shown_wings {
            self.shown_wings = shown.clone();
            self.platform.deliver(ShellMessage::Wings(shown));
        }
    }

    fn notice(&self, id: Option<&str>, message: UserMessage) {
        self.platform.deliver(ShellMessage::Notice {
            id: id.map(str::to_string),
            message,
        });
    }

    fn publish(&self) {
        let list = self
            .addons
            .iter()
            // Nothing shows before the user confirms an import.
            .filter(|(id, e)| !self.pending_import(id, e))
            .map(|(id, e)| AddonSummary {
                id: id.clone(),
                version: e.manifest.version.to_string(),
                tier: e.manifest.tier,
                name: self.text(e, &e.manifest.name),
                description: self.text(e, &e.manifest.description),
                state: e.state,
                bundled: e.bundled,
                package: e.package.display().to_string(),
                icon: e.package.join(&e.manifest.icon).display().to_string(),
                badges: e.badges.clone(),
                settings: if self.persisted.addons.contains_key(id) {
                    self.setting_views(e)
                } else {
                    Vec::new()
                },
                wings: if self.persisted.addons.contains_key(id) {
                    self.wing_views(id, e)
                } else {
                    Vec::new()
                },
            })
            .collect();
        self.platform.deliver(ShellMessage::Addons(list));
    }
}
