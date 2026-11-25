//! The worker thread. It alone owns the wasmi store and the addon instance.
//! Every output reaches the sink on this worker thread, never on the caller's.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;

use crate::manifest;
use crate::runtime::Addon;
use crate::tree::ShellNode;

#[derive(Debug, PartialEq)]
pub enum Output {
    /// A new tree for the shell, already resolved to display text.
    Tree(ShellNode),
    /// A host string key describing a failure.
    Error(&'static str),
}

enum Command {
    Event { node: String, kind: String },
    Stop,
}

pub struct Host {
    tx: Sender<Command>,
    thread: Option<JoinHandle<()>>,
}

impl Host {
    /// Starts the worker. Loading happens on the worker, so a load failure
    /// arrives through `sink` like any other output.
    pub fn start(package: PathBuf, locale: String, sink: impl Fn(Output) + Send + 'static) -> Host {
        let (tx, rx) = channel::<Command>();
        let thread = std::thread::Builder::new()
            .name("pandore-addon-worker".into())
            .spawn(move || {
                let addon = catch_unwind(AssertUnwindSafe(|| {
                    let validated = manifest::load(&package, &locale).map_err(|e| {
                        eprintln!("manifest rejected: {} ({})", e.key, e.detail);
                        e.key
                    })?;
                    for w in &validated.warnings {
                        eprintln!("manifest warning: {w}");
                    }
                    Addon::load(validated).map_err(|e| e.key())
                }));
                let mut addon = match addon {
                    Ok(Ok(a)) => a,
                    Ok(Err(key)) => return sink(Output::Error(key)),
                    Err(_) => return sink(Output::Error("host.error.internal")),
                };
                emit(&mut addon, &sink);
                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        Command::Stop => break,
                        Command::Event { node, kind } => {
                            let r = catch_unwind(AssertUnwindSafe(|| addon.send_event(&node, &kind)));
                            match r {
                                Ok(Ok(())) => emit(&mut addon, &sink),
                                Ok(Err(e)) => sink(Output::Error(e.key())),
                                Err(_) => sink(Output::Error("host.error.internal")),
                            }
                        }
                    }
                }
            })
            .expect("spawn worker thread");
        Host { tx, thread: Some(thread) }
    }

    /// Never blocks on the addon: queues the event and returns.
    pub fn send_event(&self, node: &str, kind: &str) {
        let _ = self.tx.send(Command::Event { node: node.into(), kind: kind.into() });
    }
}

fn emit(addon: &mut Addon, sink: &impl Fn(Output)) {
    match catch_unwind(AssertUnwindSafe(|| addon.render())) {
        Ok(Ok(tree)) => sink(Output::Tree(tree)),
        Ok(Err(e)) => sink(Output::Error(e.key())),
        Err(_) => sink(Output::Error("host.error.internal")),
    }
}

impl Drop for Host {
    /// Stops the worker and waits for it, so no callback runs after drop.
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
