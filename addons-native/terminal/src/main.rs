//! Terminal, a reference native addon for Pandore (Rust).
//!
//! It runs the user's shell on a pseudo-terminal (`process.pty`, taken from
//! the OS: Pandore cannot limit what the shell does) and shows its output as
//! lines. A command is typed in a text field and sent on Return. It is a line
//! terminal: full-screen programs such as editors do not display well.

mod screen;

use std::ffi::CStr;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::FromRawFd;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pandore_native_sdk::{call, render, run};
use screen::Screen;
use serde_json::{Value, json};

#[derive(Default)]
struct State {
    screen: Screen,
    /// Writes to the shell.
    master: Option<File>,
    child: Option<Child>,
    ended: bool,
    failed: bool,
    dirty: bool,
}

type Shared = Arc<Mutex<State>>;

fn key(k: &str) -> Value {
    json!({"key": k})
}

fn tree(state: &State, copy: bool) -> Value {
    let lines: Vec<Value> = state
        .screen
        .lines()
        .into_iter()
        .map(|l| json!({"type": "text", "text": {"value": l}, "monospace": true}))
        .collect();
    let mut actions = Vec::new();
    if copy {
        actions.push(json!({"type": "button", "id": "copy", "label": key("terminal.copy")}));
    }
    if state.ended || state.failed {
        actions.push(json!({"type": "button", "id": "restart", "label": key("terminal.restart")}));
    }
    let mut children = vec![
        json!({"type": "header",
               "leading": [{"type": "text", "text": key("addon.name"), "weight": "bold"}],
               "trailing": [{"type": "button", "id": "interrupt", "label": key("terminal.interrupt")}]}),
        json!({"type": "scroll", "child": {"type": "column", "children": lines}}),
    ];
    if state.failed {
        children.push(json!({"type": "text", "text": key("terminal.failed"), "color": "error"}));
    } else if state.ended {
        children.push(json!({"type": "text", "text": key("terminal.ended"), "color": "secondary"}));
    }
    children.push(json!({"type": "text-input", "id": "line", "value": "",
                         "placeholder": key("terminal.placeholder")}));
    if !actions.is_empty() {
        children.push(json!({"type": "row", "children": actions}));
    }
    json!({"type": "column", "children": children})
}

fn show(shared: &Shared) {
    let copy = matches!(
        call("granted", json!({"name": "clipboard.write"})),
        Ok(Value::Bool(true))
    );
    let mut s = shared.lock().unwrap();
    s.dirty = false;
    let _ = render(&tree(&s, copy));
}

/// Opens a pseudo-terminal and starts the shell on it, in its own session.
fn spawn_shell() -> std::io::Result<(File, Child)> {
    let err = std::io::Error::last_os_error;
    // SAFETY: plain POSIX calls; every fd is checked and owned by a File.
    let (master, slave) = unsafe {
        let m = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
        if m < 0 {
            return Err(err());
        }
        let master = File::from_raw_fd(m);
        if libc::grantpt(m) != 0 || libc::unlockpt(m) != 0 {
            return Err(err());
        }
        // ptsname uses a static buffer; only this thread calls it.
        let name = libc::ptsname(m);
        if name.is_null() {
            return Err(err());
        }
        let name = CStr::from_ptr(name).to_owned();
        let s = libc::open(name.as_ptr(), libc::O_RDWR | libc::O_NOCTTY);
        if s < 0 {
            return Err(err());
        }
        let size = libc::winsize {
            ws_row: 40,
            ws_col: 100,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        libc::ioctl(m, libc::TIOCSWINSZ as _, &size);
        (master, File::from_raw_fd(s))
    };
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    // No startup files: a predictable prompt without escape-heavy themes.
    let args: &[&str] = match shell.rsplit('/').next() {
        Some("zsh") => &["-f", "-i"],
        Some("bash") => &["--norc", "--noprofile", "-i"],
        _ => &["-i"],
    };
    let mut command = Command::new(&shell);
    command
        .args(args)
        .stdin(slave.try_clone()?)
        .stdout(slave.try_clone()?)
        .stderr(slave)
        // The core starts addons in their package folder; a shell starts home.
        .current_dir(std::env::var_os("HOME").unwrap_or_else(|| "/".into()))
        .env("TERM", "dumb")
        .env("PS1", "$ ");
    // SAFETY: only async-signal-safe calls between fork and exec.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = command.spawn()?;
    Ok((master, child))
}

fn start_shell(shared: &Shared) {
    let mut s = shared.lock().unwrap();
    s.ended = false;
    s.failed = false;
    s.dirty = true;
    match spawn_shell() {
        Ok((master, child)) => {
            let reader = master.try_clone();
            s.master = Some(master);
            s.child = Some(child);
            let Ok(mut reader) = reader else {
                s.failed = true;
                return;
            };
            let shared = shared.clone();
            std::thread::spawn(move || {
                let mut buf = [0u8; 8192];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            let mut s = shared.lock().unwrap();
                            s.screen.feed(&buf[..n]);
                            s.dirty = true;
                        }
                    }
                }
                let mut s = shared.lock().unwrap();
                s.ended = true;
                s.dirty = true;
                if let Some(mut c) = s.child.take() {
                    let _ = c.wait();
                }
            });
        }
        Err(e) => {
            pandore_native_sdk::log(&format!("cannot start the shell: {e}"));
            s.failed = true;
        }
    }
}

fn stop_shell(shared: &Shared) {
    let mut s = shared.lock().unwrap();
    s.master = None; // the shell gets a hangup
    if let Some(mut c) = s.child.take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

fn write(shared: &Shared, bytes: &[u8]) {
    if let Some(m) = shared.lock().unwrap().master.as_mut() {
        let _ = m.write_all(bytes);
    }
}

fn main() {
    let shared: Shared = Arc::default();
    // Output arrives between events: re-render at most 20 times a second.
    let painter = shared.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(50));
            if painter.lock().unwrap().dirty {
                show(&painter);
            }
        }
    });
    let code = run(|event| {
        match (
            event["type"].as_str(),
            event["node"].as_str(),
            event["kind"].as_str(),
        ) {
            (Some("start"), _, _) => start_shell(&shared),
            (Some("stop"), _, _) => return stop_shell(&shared),
            (Some("widget"), Some("line"), Some("submit")) => {
                let line = event["value"].as_str().unwrap_or_default();
                write(&shared, format!("{line}\n").as_bytes());
            }
            (Some("widget"), Some("interrupt"), Some("press")) => write(&shared, b"\x03"),
            (Some("widget"), Some("restart"), Some("press")) => {
                stop_shell(&shared);
                shared.lock().unwrap().screen = Screen::default();
                start_shell(&shared);
            }
            (Some("widget"), Some("copy"), Some("press")) => {
                let text = shared.lock().unwrap().screen.lines().join("\n");
                let _ = call("clipboard_write", json!({"text": text}));
            }
            _ => {}
        }
        show(&shared);
    });
    stop_shell(&shared);
    std::process::exit(code);
}
