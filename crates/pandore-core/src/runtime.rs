//! The interface a tier implements to run addons. The core never depends on a
//! tier: the WASM tier is `pandore-wasm`, a native tier would be another crate.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use crate::UserMessage;
use crate::bus::{AddonReceiver, AddonSender};
use crate::capabilities::{CallRefused, Grants, ProvidedSet, check_call};
use crate::host::HostLimits;
use crate::manifest::{Manifest, Tier};
use crate::services::Services;
use crate::storage::KvStore;
use crate::tree::Node;
use crate::tree::TreeLimits;

/// What an instance is given at load. The kv store is present only when
/// `storage.kv` is declared, granted and provided.
pub struct AddonContext {
    pub package: PathBuf,
    pub manifest: Arc<Manifest>,
    pub grants: Arc<Grants>,
    pub provided: Arc<ProvidedSet>,
    pub kv: Option<KvStore>,
    /// The platform services; each call is still checked against grants.
    pub services: Services,
    /// The instance's own queue, for HTTP progress events.
    pub sender: AddonSender,
    pub limits: HostLimits,
    pub tree: TreeLimits,
    /// The diagnostic log of the platform, for what the host handles by itself.
    pub log: Arc<dyn Fn(&str) + Send + Sync>,
}

impl AddonContext {
    /// The same check as every other capability call, for every tier.
    pub fn check(&self, capability: &str) -> Result<(), CallRefused> {
        check_call(
            self.manifest.declared(),
            &self.grants,
            &self.provided,
            capability,
        )
    }
}

/// Why an instance stopped on its own. Every kind counts as a failure for the
/// crash guard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Load(String),
    Trap(String),
    OutOfFuel,
    MemoryLimit,
    StackOverflow,
    BadTree(UserMessage),
    HostPanic,
    /// Native: the process ended without being asked to, with this code.
    Exited(i32),
    /// Native: the process was ended by this signal.
    Signaled(i32),
    /// Native: an event was not handled before the deadline.
    Unresponsive,
    /// Native: no answer to the handshake in time. A slow start, or macOS
    /// holding the binary (Gatekeeper); the core cannot tell them apart.
    NotStarted,
    /// Native: a frame or message that breaks the protocol.
    Protocol(String),
    /// Native: the system refused to start the binary.
    OsRefused(String),
}

impl Failure {
    pub fn user_message(&self) -> UserMessage {
        match self {
            Failure::Load(_) => UserMessage::new("addon.failure.load"),
            Failure::Trap(_) => UserMessage::new("addon.failure.trap"),
            Failure::OutOfFuel => UserMessage::new("addon.failure.too-slow"),
            Failure::MemoryLimit => UserMessage::new("addon.failure.memory"),
            Failure::StackOverflow => UserMessage::new("addon.failure.stack"),
            Failure::BadTree(m) => {
                UserMessage::new("addon.failure.bad-tree").with("reason", m.key.clone())
            }
            Failure::HostPanic => UserMessage::new("addon.failure.host"),
            Failure::Exited(code) => {
                UserMessage::new("addon.failure.exited").with("code", code.to_string())
            }
            Failure::Signaled(signal) => {
                UserMessage::new("addon.failure.signaled").with("signal", signal.to_string())
            }
            Failure::Unresponsive => UserMessage::new("addon.failure.unresponsive"),
            Failure::NotStarted => UserMessage::new("addon.failure.not-started"),
            Failure::Protocol(_) => UserMessage::new("addon.failure.protocol"),
            Failure::OsRefused(_) => UserMessage::new("addon.failure.os-refused"),
        }
    }
}

/// From an instance to the core.
#[derive(Debug, PartialEq)]
pub enum Report {
    /// Start handled and the first tree sent.
    Started,
    Tree(Node),
    /// Output for a `terminal` node (`terminal_write`).
    Terminal {
        node: String,
        data: String,
    },
    /// A `terminal` node's screen is no longer needed (`terminal_close`).
    TerminalClosed {
        node: String,
    },
    /// Nodes for the closed notch wings (`transient_show`), not yet checked.
    Transient {
        leading: Vec<Node>,
        trailing: Vec<Node>,
        duration_ms: u32,
    },
    Log(String),
    /// The instance ended on its own and will send nothing more.
    Failed(Failure),
}

/// Where an instance sends its reports. Tagged with the addon id and the
/// instance generation, so reports of a stopped instance are ignored.
#[derive(Clone)]
pub struct ReportSink {
    pub(crate) id: Arc<str>,
    pub(crate) generation: u64,
    pub(crate) tx: Sender<crate::shell::CoreMsg>,
}

impl ReportSink {
    pub fn send(&self, report: Report) {
        let _ = self.tx.send(crate::shell::CoreMsg::Report {
            id: self.id.clone(),
            generation: self.generation,
            report,
        });
    }

    pub fn addon_id(&self) -> &str {
        &self.id
    }
}

/// A running instance. The core sends `Stop` through the queue, then joins.
pub trait AddonInstance: Send {
    fn join(self: Box<Self>);
}

pub trait AddonRuntime: Send {
    fn tier(&self) -> Tier;

    /// Starts an instance. Slow work (compiling the module) happens on the
    /// instance's own thread; problems arrive as `Report::Failed`.
    fn load(
        &mut self,
        context: AddonContext,
        events: AddonReceiver,
        sink: ReportSink,
    ) -> Result<Box<dyn AddonInstance>, String>;
}
