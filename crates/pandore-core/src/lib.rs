//! Pandore core: manifest, capabilities, permissions, compatibility badges,
//! storage, event bus, lifecycle and crash guard.
//!
//! Unstable: the API is 0.x and changes until a shell and a few addons have used
//! it. Platform-specific behaviour reaches the core only through [`Platform`].
//! Every string meant for a user is a [`UserMessage`]: a localization key plus
//! parameters, never a sentence.

pub mod addon_settings;
pub mod binary;
pub mod bus;
pub mod capabilities;
pub mod compatibility;
pub mod crash_guard;
pub mod host;
pub mod l10n;
pub mod lifecycle;
pub mod manifest;
pub mod runtime;
pub mod services;
pub mod shell;
pub mod sources;
pub mod storage;
pub mod tree;
pub mod wings;

pub use l10n::UserMessage;
pub use shell::{Core, Platform, Settings};

/// A fresh, empty directory for one test, under the target directory.
#[cfg(test)]
pub(crate) fn test_dir(name: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir()
        .join("pandore-core-tests")
        .join(format!("{}-{name}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
