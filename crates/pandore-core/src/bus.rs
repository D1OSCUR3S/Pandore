//! Messages between the shell, the core and addon instances, and the bounded
//! queue that carries events to one addon.
//!
//! Addons cannot publish events to other addons (Q11). Lifecycle events are
//! never dropped. Widget events are dropped when the addon's queue is full
//! (Q10), so one slow addon cannot stall the core thread.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};

use serde::{Deserialize, Serialize};

use crate::UserMessage;
use crate::addon_settings::{SettingKind, SettingValues};
use crate::capabilities::{Grants, Os};
use crate::compatibility::Badge;
use crate::lifecycle::AddonState;
use crate::manifest::Tier;
use crate::tree::ShellNode;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetEventKind {
    Press,
    Change,
    Submit,
    Focus,
    Blur,
    /// Keys typed in a `terminal`, as text.
    Input,
    /// A `terminal`'s size changed: `value` is `<columns>x<rows>`.
    Resize,
    /// A tab shortcut typed in a `terminal`: `value` is `new`, `close`,
    /// `previous` or `next`.
    Shortcut,
}

/// A user action on a node, by node `id`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidgetEvent {
    pub node: String,
    pub kind: WidgetEventKind,
    /// The new text for `change` and `submit`, the keys for `input`, the
    /// size for `resize`, the tab action for `shortcut`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// From the core to one addon instance.
#[derive(Clone, Debug, PartialEq)]
pub enum AddonEvent {
    Start,
    Stop,
    Widget(WidgetEvent),
    GrantsChanged(Arc<Grants>),
    /// Every declared setting with its value: after `Start`, and again when
    /// the user changes one.
    Settings(Arc<SettingValues>),
    /// A timer of the base API fired (W2). Made on the instance thread.
    Timer(u32),
    /// Progress of one `net.http` request (W3).
    Http(HttpEvent),
}

/// One step of an HTTP response, in order: `Head`, any `Chunk`, then `End` or
/// `Error`. Bodies are text only (W8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HttpEvent {
    Head {
        request: u32,
        status: u16,
        headers: Vec<(String, String)>,
    },
    Chunk {
        request: u32,
        data: String,
    },
    End {
        request: u32,
    },
    Error {
        request: u32,
        reason: HttpFailure,
    },
}

impl HttpEvent {
    pub fn request(&self) -> u32 {
        match self {
            HttpEvent::Head { request, .. }
            | HttpEvent::Chunk { request, .. }
            | HttpEvent::End { request }
            | HttpEvent::Error { request, .. } => *request,
        }
    }

    pub fn is_final(&self) -> bool {
        matches!(self, HttpEvent::End { .. } | HttpEvent::Error { .. })
    }
}

/// Why a request ended without `End`. Sent to the addon as a short code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HttpFailure {
    /// The transport could not complete the request.
    Network,
    Timeout,
    /// The response passed the size limit.
    TooLarge,
    /// The response was not UTF-8 text.
    NotText,
}

impl HttpFailure {
    pub fn code(self) -> &'static str {
        match self {
            HttpFailure::Network => "network",
            HttpFailure::Timeout => "timeout",
            HttpFailure::TooLarge => "too-large",
            HttpFailure::NotText => "not-text",
        }
    }
}

/// What `recv_timeout` found.
#[derive(Debug, PartialEq)]
pub enum Received {
    Event(AddonEvent),
    Timeout,
    Closed,
}

/// The core's end of an addon's queue.
#[derive(Clone, Debug)]
pub struct AddonSender {
    tx: SyncSender<AddonEvent>,
}

/// The instance's end of its queue.
#[derive(Debug)]
pub struct AddonReceiver {
    rx: Receiver<AddonEvent>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SendError {
    /// The queue is full: the widget event was dropped.
    Full,
    /// The instance has ended.
    Closed,
}

/// A bounded queue for one addon. The capacity is a required host setting.
pub fn addon_queue(capacity: usize) -> (AddonSender, AddonReceiver) {
    let (tx, rx) = sync_channel(capacity.max(1));
    (AddonSender { tx }, AddonReceiver { rx })
}

impl AddonSender {
    /// Start, stop, grants changed: waits for room, never dropped. The wait is
    /// bounded by the fuel limit on each call into the addon.
    pub fn send_lifecycle(&self, event: AddonEvent) -> Result<(), SendError> {
        self.tx.send(event).map_err(|_| SendError::Closed)
    }

    /// Host events that must not be lost (HTTP progress): waits for room. Only
    /// called from service threads, never from the core thread.
    pub fn send_reliable(&self, event: AddonEvent) -> Result<(), SendError> {
        self.tx.send(event).map_err(|_| SendError::Closed)
    }

    /// Dropped when the queue is full.
    pub fn send_widget(&self, event: WidgetEvent) -> Result<(), SendError> {
        self.tx
            .try_send(AddonEvent::Widget(event))
            .map_err(|e| match e {
                TrySendError::Full(_) => SendError::Full,
                TrySendError::Disconnected(_) => SendError::Closed,
            })
    }
}

impl AddonReceiver {
    /// The next event, in order. `None` once the core dropped its end.
    pub fn recv(&self) -> Option<AddonEvent> {
        self.rx.recv().ok()
    }

    /// The next event, waiting at most `wait`.
    pub fn recv_timeout(&self, wait: std::time::Duration) -> Received {
        match self.rx.recv_timeout(wait) {
            Ok(e) => Received::Event(e),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Received::Timeout,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Received::Closed,
        }
    }
}

/// From the shell to the core. A shell may send it as JSON (serde's default
/// externally tagged form).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum ShellInput {
    /// The user picked a package. `source` is what the shell observed (file
    /// location or download address), never taken from the manifest.
    Import {
        package: PathBuf,
        source: String,
    },
    Answer(ConfirmationAnswer),
    /// `warning_acknowledged` is needed to enable a quarantined addon.
    Enable {
        id: String,
        warning_acknowledged: bool,
    },
    Disable {
        id: String,
    },
    /// Imported addons only: stop it, forget its grants and history, delete
    /// its data. The package folder the user imported is left untouched.
    Uninstall {
        id: String,
    },
    /// A new value for one declared setting of an installed addon.
    SetSetting {
        id: String,
        setting: String,
        value: serde_json::Value,
    },
    Widget {
        id: String,
        event: WidgetEvent,
    },
    /// The user opened the store: the core sends `Store` from the cache, then
    /// fetches every enabled source. Nothing is fetched before this or
    /// `StoreRefresh`.
    StoreOpen,
    StoreRefresh,
    /// Asks to add a source: `owner/repo`, a GitHub repository URL, or the
    /// `https` URL of an index. Answered by `SourceConfirmation`, then
    /// `SourceAnswer`.
    SourceAdd {
        url: String,
    },
    SourceAnswer {
        token: u64,
        decision: Decision,
    },
    SourceRemove {
        source: String,
    },
    SourceSetEnabled {
        source: String,
        enabled: bool,
    },
    /// Puts the built-in official source back, if it was removed.
    SourceRestoreOfficial,
    /// Downloads, checks and unpacks that addon of that source, then shows
    /// the usual import confirmation.
    StoreInstall {
        source: String,
        id: String,
    },
    /// Updates an addon installed from a source to the newer version that
    /// source lists. Applied at once when it asks for nothing new, else
    /// through the confirmation.
    StoreUpdate {
        id: String,
    },
    /// `check`: fetch the sources of installed addons at launch and every
    /// few hours. `auto_update`: install updates that ask for nothing new
    /// without asking.
    StoreSetUpdates {
        check: bool,
        auto_update: bool,
    },
    /// Puts wing `wing` of addon `id` at `place` (`left-1` to `right-3`), or
    /// nowhere.
    SetWingPlace {
        id: String,
        wing: String,
        place: Option<crate::wings::WingPlace>,
    },
    /// The priority of the placed wings, first highest: it decides which
    /// conditional wing shows when two share a slot.
    SetWingOrder {
        order: Vec<WingRef>,
    },
}

/// Wing `wing` of addon `id`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct WingRef {
    pub id: String,
    pub wing: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Decision {
    Confirm,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ConfirmationAnswer {
    pub token: u64,
    pub decision: Decision,
    pub native_acknowledged: bool,
}

/// One permission line of the confirmation sheet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PermissionLine {
    pub capability: String,
    pub scope: Option<Vec<String>>,
    /// Host string keys: `permission.<capability>.title` and `.description`.
    pub title_key: String,
    pub description_key: String,
    /// The addon's own reason, resolved, shown below the host's description.
    pub addon_reason: Option<String>,
    /// Native addons take this capability from the OS: Pandore cannot limit
    /// it (`permission.disclosed-only`).
    pub disclosed_only: bool,
}

/// One shipped binary, for the confirmation sheet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BinaryLine {
    pub os: Os,
    pub arch: crate::capabilities::Arch,
    /// The one that would run on this machine.
    pub local: bool,
}

/// Everything the shell needs for the confirmation sheet (spec section 6).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ConfirmationRequest {
    pub token: u64,
    pub id: String,
    pub version: String,
    pub tier: Tier,
    /// Resolved addon text, declared by the author.
    pub name: String,
    pub description: String,
    /// Shown as declared, unverified.
    pub authors: Vec<String>,
    pub homepage: Option<String>,
    pub source: String,
    pub badges: BTreeMap<Os, Badge>,
    pub required: Vec<PermissionLine>,
    /// Granted with the required ones: confirming grants everything the
    /// addon declares. The addon works without them where they are missing.
    pub optional: Vec<PermissionLine>,
    /// Native addons only: shown above the list, and confirming needs one extra
    /// explicit action (`native_acknowledged`).
    pub native_warning: Option<UserMessage>,
    /// No package is signed today (Q16).
    pub unsigned_notice: UserMessage,
    /// Native addons: every binary shipped. Empty for WASM.
    pub binaries: Vec<BinaryLine>,
    /// Native addons: what the platform read from the local binary, when it
    /// can inspect binaries.
    pub inspection: Option<crate::services::BinaryInspection>,
    /// Native addons whose binary does not carry the OS sandbox entitlement
    /// (or was not inspected): `import.warning.native-unsandboxed`.
    pub unsandboxed_warning: Option<UserMessage>,
    /// Native addons whose binary carries the download quarantine: macOS may
    /// block it when it starts (`import.notice.may-be-blocked`).
    pub quarantine_notice: Option<UserMessage>,
    /// Installed from an addon source: which one. `None` for a folder import.
    pub origin: Option<OriginView>,
    /// An update of an installed addon: the version installed now.
    pub update_from: Option<String>,
}

/// The source an addon comes from, for the confirmation and the addon page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OriginView {
    pub source_id: String,
    /// `owner/repo`, or the URL for an index outside GitHub.
    pub source_name: String,
    pub source_url: String,
    /// A label only: an official source gets the same checks as any other.
    pub official: bool,
}

/// The store: the user's sources and what they list.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StoreView {
    /// Whether the official source is in the list (to offer restoring it).
    pub official_present: bool,
    pub sources: Vec<SourceView>,
    /// One line per addon and source. The same id from two sources is two
    /// lines: the user chooses.
    pub entries: Vec<StoreEntry>,
    /// Downloads in progress: `(source, id)`.
    pub installing: Vec<(String, String)>,
    pub check_updates: bool,
    pub auto_update: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SourceView {
    pub id: String,
    /// What the user sees: `owner/repo`, or the URL outside GitHub.
    pub name: String,
    pub url: String,
    pub official: bool,
    pub enabled: bool,
    pub fetching: bool,
    /// When the shown index was fetched, seconds since the Unix epoch.
    pub fetched_at: Option<u64>,
    /// The last fetch or parse failed; the cached index, if any, is shown.
    pub error: Option<UserMessage>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StoreEntry {
    pub source: String,
    pub source_name: String,
    pub official: bool,
    pub id: String,
    /// Display name in the user's language, the id when the index has none.
    pub name: String,
    /// Description in the user's language, empty when the index has none.
    pub description: String,
    /// The addon's SVG icon as the index carries it.
    pub icon: Option<String>,
    pub version: String,
    pub tier: Tier,
    /// The author's homepage or repository as the index states it.
    pub origin: String,
    pub badges: BTreeMap<Os, Badge>,
    /// A package exists for this OS and architecture.
    pub installable_here: bool,
    /// The id is installed: `installed_from` is the source it came from, or
    /// `None` when bundled or imported from a folder. Either way this entry
    /// cannot install over it.
    pub installed: bool,
    pub installed_from: Option<String>,
    /// The installed version, when installed.
    pub installed_version: Option<String>,
    /// This entry is a newer version of the addon installed from this source.
    pub update: bool,
    /// That update adds or widens a capability, or changes the tier: it
    /// needs the user's confirmation.
    pub update_asks: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AddonSummary {
    pub id: String,
    pub version: String,
    pub tier: Tier,
    pub name: String,
    /// Resolved addon text, declared by the author.
    pub description: String,
    pub state: AddonState,
    pub bundled: bool,
    /// The package directory, so a shell can find files a tree names (`image`).
    pub package: String,
    /// Full path of the addon's SVG icon, drawn in its circle.
    pub icon: String,
    pub badges: BTreeMap<Os, Badge>,
    /// Installed addons: their declared settings with current values.
    pub settings: Vec<SettingView>,
    /// Installed addons: their declared wings, where the user put them.
    pub wings: Vec<WingView>,
}

/// One declared wing on the Wings settings page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WingView {
    pub id: String,
    pub name: String,
    pub size: u8,
    pub conditional: bool,
    pub place: Option<crate::wings::WingPlace>,
    /// Placed wings only: rank among all placed wings, 0 first.
    pub priority: Option<usize>,
}

/// One setting as the shell draws it: titles resolved, `kind` flattened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SettingView {
    pub id: String,
    pub title: String,
    #[serde(flatten)]
    pub kind: SettingKind,
    pub value: serde_json::Value,
}

/// From the core to the shell. Delivered on the core thread, never the main
/// thread (decided bridge rule).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum ShellMessage {
    Addons(Vec<AddonSummary>),
    ConfirmationRequest(Box<ConfirmationRequest>),
    ImportRejected {
        errors: Vec<UserMessage>,
    },
    Tree {
        id: String,
        tree: ShellNode,
    },
    /// Output for the `terminal` node `node` of addon `id`, in order. The
    /// node need not be in the current tree (a terminal in another tab).
    Terminal {
        id: String,
        node: String,
        data: String,
    },
    /// The addon closed that terminal: the shell drops its screen.
    TerminalClosed {
        id: String,
        node: String,
    },
    /// The wings to draw beside the notch, sent when they change.
    Wings(crate::wings::ShownWings),
    /// Nodes of addon `id` shown beside the closed notch for `duration_ms`,
    /// in place of every wing.
    Transient {
        id: String,
        leading: Vec<ShellNode>,
        trailing: Vec<ShellNode>,
        duration_ms: u32,
    },
    /// `id` is set when the notice is about one addon; the shell shows it in
    /// place of that addon's UI.
    Notice {
        id: Option<String>,
        message: UserMessage,
    },
    /// The core forgot the addon and deleted its data; the shell deletes what
    /// it stored for it (keychain items).
    Uninstalled {
        id: String,
    },
    Store(Box<StoreView>),
    /// Adding this source needs the user's yes: its addons are not reviewed
    /// by the Pandore team (`warning`).
    SourceConfirmation {
        token: u64,
        /// `owner/repo`, or the URL outside GitHub; `url` is what is fetched.
        name: String,
        url: String,
        warning: UserMessage,
    },
    /// A store action failed (bad URL, download, hash, archive, mismatch).
    StoreError {
        message: UserMessage,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(n: &str) -> WidgetEvent {
        WidgetEvent {
            node: n.into(),
            kind: WidgetEventKind::Press,
            value: None,
        }
    }

    #[test]
    fn widget_events_drop_when_full_lifecycle_waits() {
        let (tx, rx) = addon_queue(2);
        tx.send_widget(press("a")).unwrap();
        tx.send_widget(press("b")).unwrap();
        assert_eq!(tx.send_widget(press("c")), Err(SendError::Full));
        let t = std::thread::spawn(move || tx.send_lifecycle(AddonEvent::Stop));
        // In order, and the stop arrives once there is room.
        assert_eq!(rx.recv(), Some(AddonEvent::Widget(press("a"))));
        assert_eq!(rx.recv(), Some(AddonEvent::Widget(press("b"))));
        assert_eq!(rx.recv(), Some(AddonEvent::Stop));
        assert_eq!(t.join().unwrap(), Ok(()));
    }

    #[test]
    fn closed_queue() {
        let (tx, rx) = addon_queue(1);
        drop(rx);
        assert_eq!(tx.send_lifecycle(AddonEvent::Start), Err(SendError::Closed));
        assert_eq!(tx.send_widget(press("a")), Err(SendError::Closed));
        let (tx, rx) = addon_queue(1);
        drop(tx);
        assert_eq!(rx.recv(), None);
    }

    #[test]
    fn widget_event_encoding_omits_absent_value() {
        let json = serde_json::to_string(&press("inc")).unwrap();
        assert_eq!(json, r#"{"node":"inc","kind":"press"}"#);
    }
}
