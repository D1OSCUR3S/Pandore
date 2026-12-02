//! Terminal, a reference native addon for Pandore (Rust).
//!
//! It runs the user's login shell on pseudo-terminals (`process.pty`, taken
//! from the OS: Pandore cannot limit what the shells do) and streams what each
//! shell writes to a `terminal` node, which the shell draws as a full
//! terminal. Keys come back as `input` events and the size as `resize`.
//!
//! Several terminals can stay open, one tab each, in a tab row at the top of
//! its page. A terminal in a tab that is not shown, whose shell runs no
//! command, is closed after the delay the user set (`idle-close`, minutes).

use std::ffi::CStr;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use pandore_native_sdk::{call, render, run};
use serde_json::{Value, json};

/// Bytes sent per `terminal_write`, under the host's 64 KiB limit.
const CHUNK: usize = 48 * 1024;
/// Output held per terminal while the host catches up; its reader waits above it.
const MAX_PENDING: usize = 1024 * 1024;
/// Output is sent at most this often.
const FLUSH: Duration = Duration::from_millis(16);
/// Terminals open at once; the tab row has room for this many.
const MAX_SESSIONS: usize = 5;
/// How often idle terminals are looked for.
const IDLE_CHECK: Duration = Duration::from_secs(1);
/// `idle-close` until the settings event says otherwise.
const DEFAULT_IDLE: Duration = Duration::from_secs(60);

/// One terminal: a shell on its own pseudo-terminal.
struct Session {
    id: u32,
    /// Writes to the shell; `None` once it is closed.
    master: Option<File>,
    child: Option<Child>,
    /// Shell output not sent to the host yet.
    pending: Vec<u8>,
    ended: bool,
    failed: bool,
    /// Since when the shell has run no command, while it is not shown.
    idle_since: Option<Instant>,
}

impl Session {
    fn node(&self) -> String {
        node(self.id)
    }

    /// Whether a command runs: the terminal's foreground process group is
    /// not the shell's own.
    fn busy(&self) -> bool {
        let (Some(m), Some(c)) = (self.master.as_ref(), self.child.as_ref()) else {
            return false;
        };
        // SAFETY: a plain call on an open descriptor.
        let fg = unsafe { libc::tcgetpgrp(m.as_raw_fd()) };
        fg > 0 && fg as u32 != c.id()
    }

    fn kill(&mut self) {
        self.master = None; // the shell gets a hangup
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

struct State {
    sessions: Vec<Session>,
    /// The id of the terminal shown.
    current: u32,
    next_id: u32,
    size: (u16, u16),
    /// `None`: idle terminals stay open.
    idle_after: Option<Duration>,
}

impl Default for State {
    fn default() -> Self {
        State {
            sessions: Vec::new(),
            current: 0,
            next_id: 1,
            size: (80, 24),
            idle_after: Some(DEFAULT_IDLE),
        }
    }
}

impl State {
    fn session(&mut self, id: u32) -> Option<&mut Session> {
        self.sessions.iter_mut().find(|s| s.id == id)
    }
}

type Shared = Arc<Mutex<State>>;

/// Wakes the flusher when output arrives, so it sleeps while every terminal is quiet.
static OUTPUT: Condvar = Condvar::new();

fn node(id: u32) -> String {
    format!("term-{id}")
}

fn key(k: &str) -> Value {
    json!({"key": k})
}

/// The tab row at the top of the page (no wing): on the left arrows
/// to the terminal on either side and which one is shown (`2/3`); on the
/// right a new terminal and closing the shown one. When the shown shell has
/// stopped, a line above the terminal says why and offers a restart.
fn tree(state: &State) -> Value {
    let count = state.sessions.len();
    let shown = state
        .sessions
        .iter()
        .position(|s| s.id == state.current)
        .map_or(0, |i| i + 1);
    let position =
        json!({"type": "text", "text": {"value": format!("{shown}/{count}")}, "monospace": true});
    let leading = if count > 1 {
        vec![
            json!({"type": "button", "id": "prev", "icon": "back", "label": key("terminal.previous")}),
            position,
            json!({"type": "button", "id": "next", "icon": "forward", "label": key("terminal.next")}),
        ]
    } else {
        vec![position]
    };
    let mut trailing = Vec::new();
    if count < MAX_SESSIONS {
        trailing.push(
            json!({"type": "button", "id": "add", "icon": "add", "label": key("terminal.new")}),
        );
    }
    trailing.push(
        json!({"type": "button", "id": "close", "icon": "delete", "label": key("terminal.close")}),
    );
    let mut tabs = leading;
    tabs.push(json!({"type": "spacer"}));
    tabs.extend(trailing);
    let mut children = vec![json!({"type": "row", "children": tabs})];
    if let Some(s) = state.sessions.iter().find(|s| s.id == state.current) {
        if s.ended || s.failed {
            let status = if s.failed {
                json!({"type": "text", "text": key("terminal.failed"), "size": "small", "color": "error"})
            } else {
                json!({"type": "text", "text": key("terminal.ended"), "size": "small", "color": "secondary"})
            };
            children.push(json!({"type": "row", "children": [
                status,
                {"type": "spacer"},
                {"type": "button", "id": "restart", "icon": "restart", "label": key("terminal.restart")},
            ]}));
        }
        children.push(json!({"type": "terminal", "id": s.node()}));
    }
    json!({"type": "column", "children": children})
}

fn show(shared: &Shared) {
    let s = shared.lock().unwrap();
    let _ = render(&tree(&s));
}

/// Takes at most `max` bytes of `pending` as text, leaving an unfinished
/// UTF-8 sequence at the end for the next read. Invalid bytes become U+FFFD.
fn take_text(pending: &mut Vec<u8>, max: usize) -> Option<String> {
    if pending.is_empty() {
        return None;
    }
    let mut end = pending.len().min(max);
    if let Err(e) = std::str::from_utf8(&pending[..end])
        && e.error_len().is_none()
    {
        // Cut short inside a character: keep its start for later, unless
        // nothing else is there (then it is sent as is, replaced).
        if e.valid_up_to() > 0 || (end == pending.len() && end < 4) {
            end = e.valid_up_to();
        }
    }
    if end == 0 {
        return None;
    }
    let text = String::from_utf8_lossy(&pending[..end]).into_owned();
    pending.drain(..end);
    Some(text)
}

fn set_size(master: &File, (cols, rows): (u16, u16)) {
    let size = libc::winsize {
        ws_row: rows,
        ws_col: cols,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: a plain ioctl on an open descriptor with a valid struct.
    unsafe { libc::ioctl(master.as_raw_fd(), libc::TIOCSWINSZ as _, &size) };
}

/// Opens a pseudo-terminal and starts the login shell on it, in its own
/// session.
fn spawn_shell(size: (u16, u16)) -> std::io::Result<(File, Child)> {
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
        (master, File::from_raw_fd(s))
    };
    set_size(&master, size);
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let mut command = Command::new(&shell);
    // A login shell, as Terminal starts it: the user's own configuration.
    command
        .arg("-l")
        .stdin(slave.try_clone()?)
        .stdout(slave.try_clone()?)
        .stderr(slave)
        // The core starts addons in their package folder; a shell starts home.
        .current_dir(std::env::var_os("HOME").unwrap_or_else(|| "/".into()))
        .env("TERM", "xterm-256color")
        .env("COLORTERM", "truecolor");
    // An app started from the Finder may have no locale; the shell then
    // shows non-ASCII text as escaped bytes.
    if ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .all(|v| std::env::var_os(v).is_none())
    {
        command.env("LC_CTYPE", "UTF-8");
    }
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

/// Starts a new terminal and shows it.
fn open_session(shared: &Shared) {
    let mut st = shared.lock().unwrap();
    let id = st.next_id;
    st.next_id += 1;
    st.current = id;
    let mut session = Session {
        id,
        master: None,
        child: None,
        pending: Vec::new(),
        ended: false,
        failed: false,
        idle_since: None,
    };
    match spawn_shell(st.size) {
        Ok((master, child)) => match master.try_clone() {
            Ok(reader) => {
                session.master = Some(master);
                session.child = Some(child);
                read_output(shared.clone(), id, reader);
            }
            Err(_) => session.failed = true,
        },
        Err(e) => {
            pandore_native_sdk::log(&format!("cannot start the shell: {e}"));
            session.failed = true;
        }
    }
    st.sessions.push(session);
}

/// Moves the shell's output into its session until the shell ends or the
/// session is closed.
fn read_output(shared: Shared, id: u32, mut reader: File) {
    std::thread::spawn(move || {
        let mut buf = [0u8; 16 * 1024];
        loop {
            while shared
                .lock()
                .unwrap()
                .session(id)
                .is_some_and(|s| s.pending.len() > MAX_PENDING)
            {
                std::thread::sleep(FLUSH);
            }
            let n = match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            let mut st = shared.lock().unwrap();
            let Some(s) = st.session(id) else { return };
            s.pending.extend_from_slice(&buf[..n]);
            OUTPUT.notify_one();
        }
        let mut st = shared.lock().unwrap();
        let Some(s) = st.session(id) else { return };
        s.ended = true;
        if let Some(mut c) = s.child.take() {
            let _ = c.wait();
        }
        drop(st);
        show(&shared);
    });
}

/// Ends a terminal and tells the shell to forget its screen. Showing another
/// one is the caller's choice.
fn close_session(shared: &Shared, id: u32) {
    let mut st = shared.lock().unwrap();
    let Some(i) = st.sessions.iter().position(|s| s.id == id) else {
        return;
    };
    let mut s = st.sessions.remove(i);
    drop(st);
    s.kill();
    let _ = call("terminal_close", json!({"node": s.node()}));
}

/// Closes the terminal shown, then shows its neighbour, or a new one when it
/// was the last.
fn close_current(shared: &Shared) {
    let (id, next) = {
        let st = shared.lock().unwrap();
        let i = st.sessions.iter().position(|s| s.id == st.current);
        let next = i.and_then(|i| {
            st.sessions
                .get(i + 1)
                .or_else(|| i.checked_sub(1).and_then(|j| st.sessions.get(j)))
                .map(|s| s.id)
        });
        (st.current, next)
    };
    close_session(shared, id);
    match next {
        Some(n) => shared.lock().unwrap().current = n,
        None => open_session(shared),
    }
}

/// Closes the terminals that are not shown and have run no command for the
/// set delay. Returns whether any was closed.
fn close_idle(shared: &Shared, now: Instant) -> bool {
    let stale: Vec<u32> = {
        let mut st = shared.lock().unwrap();
        let (current, after) = (st.current, st.idle_after);
        st.sessions
            .iter_mut()
            .filter_map(|s| {
                if s.id == current || s.busy() {
                    s.idle_since = None;
                    return None;
                }
                let since = *s.idle_since.get_or_insert(now);
                after
                    .filter(|a| now.duration_since(since) >= *a)
                    .map(|_| s.id)
            })
            .collect()
    };
    for id in &stale {
        close_session(shared, *id);
    }
    !stale.is_empty()
}

fn write(shared: &Shared, id: u32, bytes: &[u8]) {
    if let Some(m) = shared
        .lock()
        .unwrap()
        .session(id)
        .and_then(|s| s.master.as_mut())
    {
        let _ = m.write_all(bytes);
    }
}

/// Sends each terminal's output in order, in chunks the host accepts. The
/// lock is held across each write, so a terminal closed meanwhile gets no
/// write after its `terminal_close`.
fn flush(shared: &Shared) {
    let mut st = shared.lock().unwrap();
    for s in &mut st.sessions {
        while let Some(text) = take_text(&mut s.pending, CHUNK) {
            if call("terminal_write", json!({"node": s.node(), "data": text})).is_err() {
                // Rate limited or refused: put it back and wait a tick.
                let mut back = text.into_bytes();
                back.extend_from_slice(&s.pending);
                s.pending = back;
                break;
            }
        }
    }
}

/// `<columns>x<rows>`, both at least 1.
fn parse_size(value: &str) -> Option<(u16, u16)> {
    let (c, r) = value.split_once('x')?;
    let size = (c.parse().ok()?, r.parse().ok()?);
    (size.0 > 0 && size.1 > 0).then_some(size)
}

fn main() {
    let shared: Shared = Arc::default();
    let flusher = shared.clone();
    std::thread::spawn(move || {
        loop {
            // Waits for output, then lets a frame's worth gather before sending.
            drop(
                OUTPUT
                    .wait_while(flusher.lock().unwrap(), |st| {
                        st.sessions.iter().all(|s| s.pending.is_empty())
                    })
                    .unwrap(),
            );
            std::thread::sleep(FLUSH);
            flush(&flusher);
        }
    });
    let watcher = shared.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(IDLE_CHECK);
            if close_idle(&watcher, Instant::now()) {
                show(&watcher);
            }
        }
    });
    let code = run(|event| {
        let current = shared.lock().unwrap().current;
        let on_current = event["node"].as_str() == Some(node(current).as_str());
        match (
            event["type"].as_str(),
            event["node"].as_str(),
            event["kind"].as_str(),
        ) {
            (Some("start"), _, _) => open_session(&shared),
            (Some("stop"), _, _) => {
                let ids: Vec<u32> = shared
                    .lock()
                    .unwrap()
                    .sessions
                    .iter()
                    .map(|s| s.id)
                    .collect();
                for id in ids {
                    if let Some(s) = shared.lock().unwrap().session(id) {
                        s.kill();
                    }
                }
                return;
            }
            (Some("settings"), _, _) => {
                let minutes = event["values"]["idle-close"].as_f64().unwrap_or(1.0);
                shared.lock().unwrap().idle_after =
                    (minutes > 0.0).then(|| Duration::from_secs_f64(minutes * 60.0));
                return;
            }
            (Some("widget"), _, Some("input")) if on_current => {
                write(
                    &shared,
                    current,
                    event["value"].as_str().unwrap_or_default().as_bytes(),
                );
                return;
            }
            (Some("widget"), _, Some("resize")) if on_current => {
                if let Some(size) = event["value"].as_str().and_then(parse_size) {
                    let mut st = shared.lock().unwrap();
                    st.size = size;
                    // Every terminal has the same size in the panel.
                    for s in &st.sessions {
                        if let Some(m) = s.master.as_ref() {
                            set_size(m, size);
                        }
                    }
                }
                return;
            }
            (Some("widget"), Some("add"), Some("press")) => {
                if shared.lock().unwrap().sessions.len() < MAX_SESSIONS {
                    open_session(&shared);
                }
            }
            (Some("widget"), Some("close"), Some("press")) => close_current(&shared),
            (Some("widget"), Some("restart"), Some("press")) => {
                // A new shell in the same tab.
                let at = shared
                    .lock()
                    .unwrap()
                    .sessions
                    .iter()
                    .position(|s| s.id == current);
                close_session(&shared, current);
                open_session(&shared);
                let mut st = shared.lock().unwrap();
                if let (Some(at), Some(new)) = (at, st.sessions.pop()) {
                    st.sessions.insert(at, new);
                }
            }
            (Some("widget"), Some(dir @ ("prev" | "next")), Some("press")) => {
                // To the terminal on that side, wrapping around.
                let mut st = shared.lock().unwrap();
                let n = st.sessions.len();
                if let Some(i) = st.sessions.iter().position(|s| s.id == current) {
                    let j = if dir == "next" {
                        (i + 1) % n
                    } else {
                        (i + n - 1) % n
                    };
                    st.current = st.sessions[j].id;
                }
            }
            _ => {}
        }
        show(&shared);
    });
    let mut st = shared.lock().unwrap();
    for s in &mut st.sessions {
        s.kill();
    }
    drop(st);
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle(id: u32) -> Session {
        Session {
            id,
            master: None,
            child: None,
            pending: Vec::new(),
            ended: false,
            failed: false,
            idle_since: None,
        }
    }

    #[test]
    fn a_hidden_idle_terminal_closes_after_the_delay_and_the_shown_one_stays() {
        let shared: Shared = Arc::default();
        {
            let mut st = shared.lock().unwrap();
            st.sessions = vec![idle(1), idle(2)];
            st.current = 1;
        }
        let t0 = Instant::now();
        assert!(!close_idle(&shared, t0));
        assert!(!close_idle(&shared, t0 + Duration::from_secs(59)));
        assert!(close_idle(&shared, t0 + Duration::from_secs(61)));
        let ids: Vec<u32> = shared
            .lock()
            .unwrap()
            .sessions
            .iter()
            .map(|s| s.id)
            .collect();
        assert_eq!(ids, [1]);
        // 0 minutes: never.
        shared.lock().unwrap().sessions.push(idle(3));
        shared.lock().unwrap().idle_after = None;
        assert!(!close_idle(&shared, t0));
        assert!(!close_idle(&shared, t0 + Duration::from_secs(3600)));
    }

    #[test]
    fn a_running_command_makes_a_terminal_busy() {
        let (mut master, child) = spawn_shell((80, 24)).unwrap();
        // The output must be read, or a chatty shell start could block.
        let mut reader = master.try_clone().unwrap();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while matches!(reader.read(&mut buf), Ok(n) if n > 0) {}
        });
        let mut s = idle(1);
        master.write_all(b"/bin/sleep 30\n").unwrap();
        s.master = Some(master);
        s.child = Some(child);
        let deadline = Instant::now() + Duration::from_secs(10);
        while !s.busy() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(s.busy(), "sleep runs in the foreground");
        // Ctrl-C ends it: the shell is at its prompt again.
        s.master.as_mut().unwrap().write_all(b"\x03").unwrap();
        while s.busy() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!s.busy(), "back at the prompt");
        s.kill();
    }

    #[test]
    fn take_text_keeps_an_unfinished_character_for_later() {
        let mut p = "aé".as_bytes()[..2].to_vec(); // "a" and half of "é"
        assert_eq!(take_text(&mut p, 100).as_deref(), Some("a"));
        assert_eq!(p.len(), 1);
        p.extend_from_slice(&"é".as_bytes()[1..]);
        assert_eq!(take_text(&mut p, 100).as_deref(), Some("é"));
        assert!(take_text(&mut p, 100).is_none());
    }

    #[test]
    fn take_text_cuts_at_the_limit_and_replaces_invalid_bytes() {
        let mut p = b"abcdef".to_vec();
        assert_eq!(take_text(&mut p, 4).as_deref(), Some("abcd"));
        assert_eq!(take_text(&mut p, 4).as_deref(), Some("ef"));
        let mut bad = vec![b'x', 0xff, b'y'];
        assert_eq!(take_text(&mut bad, 100).as_deref(), Some("x\u{fffd}y"));
        // A lone unfinished start with nothing after it waits.
        let mut half = vec![0xc3];
        assert!(take_text(&mut half, 100).is_none());
        assert_eq!(half, [0xc3]);
    }

    #[test]
    fn sizes_parse_as_columns_by_rows() {
        assert_eq!(parse_size("120x40"), Some((120, 40)));
        assert_eq!(parse_size("0x40"), None);
        assert_eq!(parse_size("120"), None);
        assert_eq!(parse_size("ax4"), None);
    }
}
