//! What the core asks of the shell (`Platform`), for Windows.
//!
//! The shell links `pandore-core` as a Rust crate (docs/DECISIONS.md,
//! "Windows shell"): no JSON and no C ABI between them. Messages the core
//! delivers go to an `Inbox`, which the UI thread reads. This type holds no
//! Win32 call: the shell reads the folders and the locales from Windows and
//! gives them here, so it tests on every OS.

use std::{
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use pandore_core::{
    Core, Platform, Settings,
    bus::ShellMessage,
    capabilities::{Arch, Os},
    runtime::AddonRuntime,
    storage::StorageError,
};
use pandore_wasm::{WasmRuntime, WasmSettings};

use crate::{inbox::Inbox, log::FileLog};

pub struct ShellPlatform {
    pub data_dir: PathBuf,
    pub bundled_dir: Option<PathBuf>,
    pub locales: Vec<String>,
    /// The capabilities this shell provides. None until the widgets for them
    /// exist.
    pub provided: Vec<String>,
    pub inbox: Arc<Inbox>,
    pub log: FileLog,
}

impl Platform for ShellPlatform {
    fn data_dir(&self) -> PathBuf {
        self.data_dir.clone()
    }

    fn bundled_dir(&self) -> Option<PathBuf> {
        self.bundled_dir.clone()
    }

    fn user_locales(&self) -> Vec<String> {
        self.locales.clone()
    }

    fn local_target(&self) -> (Os, Arch) {
        host_target()
    }

    fn provided_capabilities(&self) -> Vec<String> {
        self.provided.clone()
    }

    fn now_unix_secs(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    fn deliver(&self, message: ShellMessage) {
        self.inbox.push(message);
    }

    fn log(&self, line: &str) {
        self.log.line(line);
    }
}

/// `%APPDATA%\pandore`, where the core keeps its files (docs/PORTING.md
/// section 3). `env` reads an environment variable.
pub fn data_dir(env: impl Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    let roaming = env("APPDATA")
        .map(PathBuf::from)
        .or_else(|| env("USERPROFILE").map(|p| PathBuf::from(p).join("AppData").join("Roaming")))
        .unwrap_or_else(std::env::temp_dir);
    roaming.join("pandore")
}

/// The addons shipped with the app: an `addons` folder beside the executable.
pub fn bundled_dir(exe: &std::path::Path) -> Option<PathBuf> {
    let dir = exe.parent()?.join("addons");
    dir.is_dir().then_some(dir)
}

/// The OS and CPU this build runs on.
pub fn host_target() -> (Os, Arch) {
    let os = if cfg!(windows) {
        Os::Windows
    } else if cfg!(target_os = "macos") {
        Os::Macos
    } else {
        Os::Linux
    };
    let arch = if cfg!(target_arch = "aarch64") {
        Arch::Arm64
    } else {
        Arch::X86_64
    };
    (os, arch)
}

/// The runtimes of this shell. The native tier is not here: on Windows it
/// needs a job object and an environment allow list first
/// (docs/PORTING.md section 4), so a native addon shows as not runnable.
pub fn runtimes() -> Vec<Box<dyn AddonRuntime>> {
    vec![Box::new(WasmRuntime::new(WasmSettings::default()))]
}

/// Starts the core. Dropping the result stops every addon and joins the core
/// thread; `deliver` never waits for the UI thread, so that is safe anywhere.
pub fn start(platform: Arc<ShellPlatform>) -> Result<Core, StorageError> {
    Core::start(platform, runtimes(), Settings::default())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn the_core_starts_and_sends_its_addon_list() {
        let dir = std::env::temp_dir().join(format!("pandore-platform-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let inbox = Arc::new(Inbox::new(|| {}));
        let platform = Arc::new(ShellPlatform {
            data_dir: dir.join("data"),
            bundled_dir: None,
            locales: vec!["en-US".into()],
            provided: Vec::new(),
            inbox: inbox.clone(),
            log: FileLog::open(&dir.join("shell.log")),
        });
        let core = start(platform).expect("the core starts on an empty data dir");
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut listed = None;
        while listed.is_none() && Instant::now() < deadline {
            for m in inbox.drain() {
                if let ShellMessage::Addons(list) = m {
                    listed = Some(list);
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        drop(core);
        let list = listed.expect("the core sent its addons");
        assert!(list.is_empty(), "nothing is installed: {list:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_data_dir_is_under_appdata() {
        let env = |k: &str| match k {
            "APPDATA" => Some("C:\\Users\\a\\AppData\\Roaming".into()),
            _ => None,
        };
        assert_eq!(
            data_dir(env),
            PathBuf::from("C:\\Users\\a\\AppData\\Roaming").join("pandore")
        );
        let only_profile = |k: &str| (k == "USERPROFILE").then(|| "/home/a".into());
        assert_eq!(
            data_dir(only_profile),
            PathBuf::from("/home/a/AppData/Roaming/pandore")
        );
        assert!(data_dir(|_| None).ends_with("pandore"));
    }

    #[test]
    fn bundled_addons_are_found_beside_the_executable() {
        let dir = std::env::temp_dir().join(format!("pandore-bundled-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("pandore.exe");
        assert_eq!(bundled_dir(&exe), None);
        std::fs::create_dir(dir.join("addons")).unwrap();
        assert_eq!(bundled_dir(&exe), Some(dir.join("addons")));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_host_target_is_this_machine() {
        let (os, _) = host_target();
        if cfg!(windows) {
            assert_eq!(os, Os::Windows);
        } else {
            assert_ne!(os, Os::Windows);
        }
    }
}
