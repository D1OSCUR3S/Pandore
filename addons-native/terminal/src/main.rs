//! Terminal, a reference native addon for Pandore (Rust).
//!
//! It runs the user's login shell on pseudo-terminals (`process.pty`, taken
//! from the OS: Pandore cannot limit what the shells do) and streams what each
//! shell writes to a `terminal` node, which the shell draws as a full
//! terminal. Keys come back as `input` events and the size as `resize`.
//!
//! Several terminals can stay open, one tab each, in a tab row at the top of
//! its page. A terminal in a tab that is not shown, whose shell runs no
//! command and whose last output was seen, is closed after the delay the
//! user set (`idle-close`, minutes).

use std::ffi::CStr;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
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
const DEFAULT_IDLE: Duration = Duration::from_secs(10 * 60);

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
    /// A command wrote while the tab was hidden, and the tab was not shown
    /// since: the terminal is not closed for being idle.
    unseen: bool,
    /// The shell's working directory, as last seen: a restart starts there.
    cwd: Option<PathBuf>,
    /// The shell starts once the panel's size is known.
    waiting: bool,
}

impl Session {
    fn node(&self) -> String {
        node(self.id)
    }

    fn new(id: u32) -> Self {
        Session {
            id,
            master: None,
            child: None,
            pending: Vec::new(),
            ended: false,
            failed: false,
            idle_since: None,
            unseen: false,
            cwd: None,
            waiting: false,
        }
    }

    /// Whether a command runs: in the foreground (the terminal's foreground
    /// process group is not the shell's own), in the background or stopped
    /// (the shell has a child process).
    fn busy(&self) -> bool {
        let (Some(m), Some(c)) = (self.master.as_ref(), self.child.as_ref()) else {
            return false;
        };
        // SAFETY: a plain call on an open descriptor.
        let fg = unsafe { libc::tcgetpgrp(m.as_raw_fd()) };
        if fg > 0 && fg as u32 != c.id() {
            return true;
        }
        // Helpers a prompt starts detached (p10k's gitstatusd) are not the
        // shell's children, so they do not count.
        has_children(c.id())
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
    /// Whether `size` came from the panel, not the default.
    sized: bool,
    /// `None`: idle terminals stay open.
    idle_after: Option<Duration>,
    /// Closing the shown terminal, which runs a command, waits for the user
    /// to confirm.
    confirm_close: bool,
    /// The font family the user set (`font`); `None`: the shell's own.
    font: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        State {
            sessions: Vec::new(),
            current: 0,
            next_id: 1,
            size: (80, 24),
            sized: false,
            idle_after: Some(DEFAULT_IDLE),
            confirm_close: false,
            font: None,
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
    let mut leading = leading;
    // Another tab has output not seen yet.
    if state
        .sessions
        .iter()
        .any(|s| s.id != state.current && s.unseen)
    {
        leading.push(json!({"type": "text", "text": {"value": "\u{25CF}"}, "size": "small"}));
    }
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
    if state.confirm_close {
        children.push(json!({"type": "row", "children": [
            {"type": "text", "text": key("terminal.close-busy"), "size": "small", "color": "error"},
            {"type": "spacer"},
            {"type": "button", "id": "close-cancel", "label": key("terminal.cancel")},
            {"type": "button", "id": "close-confirm", "icon": "delete", "label": key("terminal.close-confirm")},
        ]}));
    }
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
        let mut terminal = json!({"type": "terminal", "id": s.node()});
        if let Some(f) = &state.font {
            terminal["font"] = json!(f);
        }
        children.push(terminal);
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

/// Whether a process has a child process.
#[cfg(target_os = "macos")]
fn has_children(pid: u32) -> bool {
    let mut pids = [0 as libc::pid_t; 4];
    // SAFETY: the buffer and its size in bytes match.
    let n = unsafe {
        libc::proc_listchildpids(
            pid as _,
            pids.as_mut_ptr().cast(),
            std::mem::size_of_val(&pids) as _,
        )
    };
    n > 0
}

/// Whether a process has a child process (CI builds the addon on Linux).
#[cfg(not(target_os = "macos"))]
fn has_children(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"))
        .is_ok_and(|c| !c.trim().is_empty())
}

/// The working directory of a running process.
#[cfg(target_os = "macos")]
fn cwd(pid: u32) -> Option<PathBuf> {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    // SAFETY: a plain struct of integers and bytes, filled by the call.
    let mut info: libc::proc_vnodepathinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of_val(&info) as libc::c_int;
    // SAFETY: the buffer and its size match.
    let n = unsafe {
        libc::proc_pidinfo(
            pid as _,
            libc::PROC_PIDVNODEPATHINFO,
            0,
            (&raw mut info).cast(),
            size,
        )
    };
    if n != size {
        return None;
    }
    // SAFETY: the kernel ends the path with a NUL inside the buffer.
    let path = unsafe { CStr::from_ptr(info.pvi_cdir.vip_path.as_ptr().cast()) };
    Some(PathBuf::from(OsStr::from_bytes(path.to_bytes())))
}

/// The working directory of a running process (CI builds the addon on Linux).
#[cfg(not(target_os = "macos"))]
fn cwd(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// Opens a pseudo-terminal and starts the login shell on it, in its own
/// session, in `dir` when it still exists, else at home.
fn spawn_shell(size: (u16, u16), dir: Option<&Path>) -> std::io::Result<(File, Child)> {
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
        .current_dir(dir.filter(|d| d.is_dir()).map_or_else(
            || PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/".into())),
            Path::to_path_buf,
        ))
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

/// Starts a new terminal in `dir` (home when `None`) and shows it.
fn open_session(shared: &Shared, dir: Option<&Path>) {
    let mut st = shared.lock().unwrap();
    let id = st.next_id;
    st.next_id += 1;
    st.current = id;
    let mut session = Session::new(id);
    session.cwd = dir.map(Path::to_path_buf);
    // Started at the default size, the shell would draw its prompt for 80x24
    // and again on the panel's resize: it waits for the real size. The
    // session exists meanwhile, so the tree has the node that reports it.
    if st.sized {
        start_shell(shared, &mut session, st.size);
    } else {
        session.waiting = true;
    }
    st.sessions.push(session);
}

/// Starts the session's shell in its folder, at this size.
fn start_shell(shared: &Shared, session: &mut Session, size: (u16, u16)) {
    session.waiting = false;
    match spawn_shell(size, session.cwd.as_deref()) {
        Ok((master, child)) => match master.try_clone() {
            Ok(reader) => {
                session.master = Some(master);
                session.child = Some(child);
                read_output(shared.clone(), session.id, reader);
            }
            Err(_) => session.failed = true,
        },
        Err(e) => {
            pandore_native_sdk::log(&format!("cannot start the shell: {e}"));
            session.failed = true;
        }
    }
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
            let current = st.current;
            let Some(s) = st.session(id) else { return };
            s.pending.extend_from_slice(&buf[..n]);
            // Only a command's output counts: the shell redraws its prompt
            // in every tab on a resize.
            let marked = s.id != current && !s.unseen && s.busy();
            if marked {
                s.unseen = true;
            }
            OUTPUT.notify_one();
            drop(st);
            if marked {
                show(&shared);
            }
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
        let mut st = shared.lock().unwrap();
        st.confirm_close = false;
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
        None => open_session(shared, None),
    }
}

/// Closes the terminals that are not shown, have run no command for the set
/// delay and have no output left unseen. Returns whether any was closed.
fn close_idle(shared: &Shared, now: Instant) -> bool {
    let stale: Vec<u32> = {
        let mut st = shared.lock().unwrap();
        let (current, after) = (st.current, st.idle_after);
        st.sessions
            .iter_mut()
            .filter_map(|s| {
                if s.id == current {
                    s.unseen = false;
                }
                if s.id == current || s.unseen || s.busy() {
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

/// Notes where each running shell is, for a restart once it has ended.
fn remember_cwd(shared: &Shared) {
    for s in &mut shared.lock().unwrap().sessions {
        if let Some(dir) = s.child.as_ref().and_then(|c| cwd(c.id())) {
            s.cwd = Some(dir);
        }
    }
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
            remember_cwd(&watcher);
            if close_idle(&watcher, Instant::now()) {
                show(&watcher);
            }
        }
    });
    let code = run(|event| {
        let current = shared.lock().unwrap().current;
        let on_current = event["node"].as_str() == Some(node(current).as_str());
        // A tab shortcut typed in the shown terminal acts as its button.
        let (target, kind) = match (event["kind"].as_str(), on_current) {
            (Some("shortcut"), true) => {
                let button = match event["value"].as_str() {
                    Some("new") => "add",
                    Some("close") => "close",
                    Some("previous") => "prev",
                    Some("next") => "next",
                    _ => return,
                };
                (Some(button), Some("press"))
            }
            (kind, _) => (event["node"].as_str(), kind),
        };
        match (event["type"].as_str(), target, kind) {
            (Some("start"), _, _) => open_session(&shared, None),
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
                let minutes = event["values"]["idle-close"]
                    .as_str()
                    .and_then(|m| m.parse::<f64>().ok())
                    .unwrap_or(10.0);
                let font = event["values"]["font"].as_str().unwrap_or_default().trim();
                let mut st = shared.lock().unwrap();
                st.idle_after = (minutes > 0.0).then(|| Duration::from_secs_f64(minutes * 60.0));
                st.font = (!font.is_empty()).then(|| font.to_owned());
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
                    st.sized = true;
                    // Every terminal has the same size in the panel.
                    for s in &mut st.sessions {
                        if s.waiting {
                            start_shell(&shared, s, size);
                        } else if let Some(m) = s.master.as_ref() {
                            set_size(m, size);
                        }
                    }
                }
                return;
            }
            (Some("widget"), Some(id), Some("press")) if !id.starts_with("close") => {
                // Anything else pressed drops a pending close.
                shared.lock().unwrap().confirm_close = false;
                press(&shared, id, current);
            }
            (Some("widget"), Some("close"), Some("press")) => {
                // A running command is not killed on one press.
                let ask = {
                    let mut st = shared.lock().unwrap();
                    let busy = st.session(current).is_some_and(|s| s.busy());
                    let ask = busy && !st.confirm_close;
                    st.confirm_close = ask;
                    ask
                };
                if !ask {
                    close_current(&shared);
                }
            }
            (Some("widget"), Some("close-confirm"), Some("press")) => close_current(&shared),
            (Some("widget"), Some("close-cancel"), Some("press")) => {
                shared.lock().unwrap().confirm_close = false;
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

/// A button of the tab row other than closing.
fn press(shared: &Shared, id: &str, current: u32) {
    match id {
        "add" => {
            // In the folder of the terminal shown, like a new tab in Terminal.
            let dir = {
                let mut st = shared.lock().unwrap();
                if st.sessions.len() >= MAX_SESSIONS {
                    return;
                }
                st.session(current).and_then(|s| {
                    s.child
                        .as_ref()
                        .and_then(|c| cwd(c.id()))
                        .or_else(|| s.cwd.clone())
                })
            };
            open_session(shared, dir.as_deref());
        }
        "restart" => {
            // A new shell in the same tab, where the old one was.
            let (at, dir) = {
                let mut st = shared.lock().unwrap();
                let at = st.sessions.iter().position(|s| s.id == current);
                (at, st.session(current).and_then(|s| s.cwd.clone()))
            };
            close_session(shared, current);
            open_session(shared, dir.as_deref());
            let mut st = shared.lock().unwrap();
            if let (Some(at), Some(new)) = (at, st.sessions.pop()) {
                st.sessions.insert(at, new);
            }
        }
        "prev" | "next" => {
            // To the terminal on that side, wrapping around.
            let mut st = shared.lock().unwrap();
            let n = st.sessions.len();
            if let Some(i) = st.sessions.iter().position(|s| s.id == current) {
                let j = if id == "next" {
                    (i + 1) % n
                } else {
                    (i + n - 1) % n
                };
                st.current = st.sessions[j].id;
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle(id: u32) -> Session {
        Session::new(id)
    }

    #[test]
    fn a_hidden_idle_terminal_closes_after_the_delay_and_the_shown_one_stays() {
        let shared: Shared = Arc::default();
        {
            let mut st = shared.lock().unwrap();
            st.sessions = vec![idle(1), idle(2)];
            st.current = 1;
            st.idle_after = Some(Duration::from_secs(60));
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
        // Output nobody saw keeps a terminal open, until its tab is shown.
        let mut unseen = idle(2);
        unseen.unseen = true;
        shared.lock().unwrap().sessions.push(unseen);
        assert!(!close_idle(&shared, t0));
        assert!(!close_idle(&shared, t0 + Duration::from_secs(61)));
        shared.lock().unwrap().current = 2;
        assert!(!close_idle(&shared, t0 + Duration::from_secs(62)));
        shared.lock().unwrap().current = 1;
        assert!(!close_idle(&shared, t0 + Duration::from_secs(63)));
        assert!(close_idle(&shared, t0 + Duration::from_secs(124)));
        // 0 minutes: never.
        shared.lock().unwrap().sessions.push(idle(3));
        shared.lock().unwrap().idle_after = None;
        assert!(!close_idle(&shared, t0));
        assert!(!close_idle(&shared, t0 + Duration::from_secs(3600)));
    }

    #[test]
    fn a_running_command_makes_a_terminal_busy() {
        let (mut master, child) = spawn_shell((80, 24), None).unwrap();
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
        // A job in the background is a command too.
        s.master
            .as_mut()
            .unwrap()
            .write_all(b"/bin/sleep 30 &\n")
            .unwrap();
        while !s.busy() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(s.busy(), "sleep runs in the background");
        s.master.as_mut().unwrap().write_all(b"kill $!\n").unwrap();
        while s.busy() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!s.busy(), "the job is gone");
        s.kill();
    }

    #[test]
    fn a_shell_starts_in_the_given_folder_and_its_folder_is_seen() {
        let dir = std::fs::canonicalize(std::env::temp_dir()).unwrap();
        let (master, mut child) = spawn_shell((80, 24), Some(&dir)).unwrap();
        let mut reader = master.try_clone().unwrap();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while matches!(reader.read(&mut buf), Ok(n) if n > 0) {}
        });
        assert_eq!(cwd(child.id()), Some(dir));
        let _ = child.kill();
        let _ = child.wait();
        // A folder that is gone: home.
        let gone = Path::new("/nonexistent-pandore");
        let (_m, mut child) = spawn_shell((80, 24), Some(gone)).unwrap();
        let home = std::fs::canonicalize(std::env::var_os("HOME").unwrap()).unwrap();
        assert_eq!(cwd(child.id()), Some(home));
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn the_tab_row_marks_unseen_output_of_another_tab() {
        let mut st = State {
            sessions: vec![idle(1), idle(2)],
            current: 1,
            ..Default::default()
        };
        assert!(!tree(&st).to_string().contains('\u{25CF}'));
        st.sessions[1].unseen = true;
        assert!(tree(&st).to_string().contains('\u{25CF}'));
        // The tab with the output is the one shown: no mark.
        st.current = 2;
        assert!(!tree(&st).to_string().contains('\u{25CF}'));
        // The font the user set goes with the terminal node.
        assert!(!tree(&st).to_string().contains("font"));
        st.font = Some("MesloLGS NF".into());
        assert!(tree(&st).to_string().contains(r#""font":"MesloLGS NF""#));
    }

    #[test]
    fn a_shell_waits_for_the_panel_size() {
        let shared: Shared = Arc::default();
        open_session(&shared, None);
        {
            let st = shared.lock().unwrap();
            let s = &st.sessions[0];
            assert!(s.waiting && s.child.is_none() && !s.failed);
        }
        // Once the size is known, a new terminal starts at once.
        shared.lock().unwrap().sized = true;
        open_session(&shared, None);
        let mut st = shared.lock().unwrap();
        assert!(!st.sessions[1].waiting && st.sessions[1].child.is_some());
        st.sessions[1].kill();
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
