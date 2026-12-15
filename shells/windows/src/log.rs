//! The diagnostic log: what the core and the addons report, in a file.
//!
//! A graphical Windows app has no standard error. The file is kept small: when
//! it is over the limit at start, it becomes `<name>.old` and a new one
//! begins, so there are at most two files.

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

/// A log above this size is set aside when the shell starts.
pub const MAX_BYTES: u64 = 512 * 1024;

pub struct FileLog {
    file: Mutex<Option<File>>,
}

impl FileLog {
    /// Opens `path` for appending. If it cannot be opened, the log is silent:
    /// a missing log never stops the shell.
    pub fn open(path: &Path) -> Self {
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if fs::metadata(path).is_ok_and(|m| m.len() > MAX_BYTES) {
            let _ = fs::rename(path, old_path(path));
        }
        let file = OpenOptions::new().create(true).append(true).open(path).ok();
        Self {
            file: Mutex::new(file),
        }
    }

    pub fn line(&self, line: &str) {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if let Some(f) = self.file.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            let _ = writeln!(f, "{secs} {line}");
        }
    }
}

fn old_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".old");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pandore-log-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn lines_are_appended_with_the_time() {
        let dir = temp("append");
        let path = dir.join("shell.log");
        let log = FileLog::open(&path);
        log.line("one");
        log.line("two");
        let text = fs::read_to_string(&path).unwrap();
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].ends_with(" one") && lines[1].ends_with(" two"));
        assert!(lines[0].split(' ').next().unwrap().parse::<u64>().is_ok());
        // Opening again keeps what was there.
        FileLog::open(&path).line("three");
        assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 3);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_big_log_is_set_aside_at_start() {
        let dir = temp("rotate");
        let path = dir.join("shell.log");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        let log = FileLog::open(&path);
        log.line("fresh");
        assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 1);
        assert_eq!(
            fs::metadata(dir.join("shell.log.old")).unwrap().len(),
            MAX_BYTES + 1
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn an_unwritable_path_is_silent() {
        let dir = temp("nowhere");
        fs::create_dir_all(&dir).unwrap();
        // A directory where the file should be.
        let log = FileLog::open(&dir);
        log.line("lost");
        let _ = fs::remove_dir_all(dir);
    }
}
