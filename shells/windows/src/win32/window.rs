//! The notch window: a layered, topmost window that never takes the focus,
//! and the loop around it.
//!
//! Nothing here runs while nothing changes. The loop blocks in
//! `GetMessageW`. The pointer comes from a low-level mouse hook that only
//! looks at where the pointer is and posts a message when it matters. A timer
//! exists only while the shape moves (one frame per tick) and for the one
//! pending hover deadline. See docs/DECISIONS.md, "Windows shell".

use std::{cell::Cell, fs::File, io::Write, path::PathBuf, sync::Arc, time::Instant};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint},
        System::{
            LibraryLoader::GetModuleHandleW,
            RemoteDesktop::{
                NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
                WTSUnRegisterSessionNotification,
            },
        },
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
                SetProcessDpiAwarenessContext,
            },
            WindowsAndMessaging::{
                CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
                EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, GWLP_USERDATA, GetCursorPos, GetMessageW,
                GetWindowLongPtrW, HHOOK, HWND_TOPMOST, IDC_ARROW, KillTimer, LoadCursorW,
                MA_NOACTIVATE, MSG, MSLLHOOKSTRUCT, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND,
                PostMessageW, PostQuitMessage, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE,
                SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetTimer, SetWindowDisplayAffinity,
                SetWindowLongPtrW, SetWindowPos, SetWindowsHookExW, ShowWindow, TranslateMessage,
                UnhookWindowsHookEx, WDA_EXCLUDEFROMCAPTURE, WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT,
                WM_APP, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_LBUTTONDOWN,
                WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_POWERBROADCAST,
                WM_RBUTTONDOWN, WM_SETTINGCHANGE, WM_TIMER, WM_WTSSESSION_CHANGE, WNDCLASSW,
                WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
                WS_EX_TRANSPARENT, WS_POPUP,
            },
        },
    },
    core::{Error, Result, w},
};

use pandore_core::Core;

use crate::{
    geometry::{self, Rect, Side, Size},
    hover::{Command, Hover, Sample},
    inbox::Inbox,
    log::FileLog,
    model::Model,
    palette::Look,
    panel::{OPEN_MAX_HEIGHT, Panel},
    platform::{self, ShellPlatform},
    win32::{
        render::{Renderer, Scene},
        system,
    },
};

/// What the command line can ask for. The shell has no other way to be
/// configured yet.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Show the wings with placeholder icons, to check how they look and
    /// take a click. Addons will bring their own.
    pub demo_wings: bool,
    /// Quit after this many seconds.
    pub seconds: Option<u32>,
    /// Write what happens to this file.
    pub log: Option<PathBuf>,
    /// Where the core keeps its files, instead of `%APPDATA%\pandore`.
    pub data_dir: Option<PathBuf>,
    /// The folder of bundled addons, instead of `addons` beside the executable.
    pub addons: Option<PathBuf>,
}

const WM_POINTER: u32 = WM_APP + 1;
const WM_ELSEWHERE: u32 = WM_APP + 2;
const WM_STRIP_CLICK: u32 = WM_APP + 3;
const WM_WING_CLICK: u32 = WM_APP + 4;
const WM_CORE: u32 = WM_APP + 5;

const TIMER_FRAME: usize = 1;
const TIMER_HOVER: usize = 2;
const TIMER_QUIT: usize = 3;
/// One frame about every 10 ms while the shape moves; Windows rounds it to its
/// clock tick. The spring does not depend on the rate.
const FRAME_MS: u32 = 10;
/// The longest step one frame may take, after a stall.
const MAX_STEP: f32 = 0.05;
/// A wing takes clicks once the shadow has grown this far.
const WINGS_SHOWN: f32 = 0.6;

const WTS_SESSION_LOCK: u32 = 7;
const WTS_SESSION_UNLOCK: u32 = 8;

/// Where the pointer is, as far as the hook cares.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Region {
    Outside,
    Strip,
    Panel,
    Wing(u8),
}

/// What the mouse hook knows. It is a copy: the hook never touches the shell.
#[derive(Clone, Copy)]
struct HookView {
    hwnd: HWND,
    active: bool,
    open: bool,
    strip: Rect,
    panel: Rect,
    wings: Option<[Rect; 2]>,
    region: Region,
    swallowing: bool,
}

impl HookView {
    const NONE: HookView = HookView {
        hwnd: HWND(std::ptr::null_mut()),
        active: false,
        open: false,
        strip: Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        panel: Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        wings: None,
        region: Region::Outside,
        swallowing: false,
    };

    fn region_at(&self, x: i32, y: i32) -> Region {
        if self.open {
            return if self.panel.contains(x, y) {
                Region::Panel
            } else {
                Region::Outside
            };
        }
        if let Some(w) = &self.wings
            && let Some(i) = w.iter().position(|r| r.contains(x, y))
        {
            return Region::Wing(i as u8);
        }
        if self.strip.contains(x, y) {
            Region::Strip
        } else {
            Region::Outside
        }
    }
}

thread_local! {
    static VIEW: Cell<HookView> = const { Cell::new(HookView::NONE) };
}

fn post(msg: u32, w: usize, l: isize) {
    let hwnd = VIEW.get().hwnd;
    // SAFETY: posting to our own window; a failure only means it is gone.
    unsafe {
        let _ = PostMessageW(Some(hwnd), msg, WPARAM(w), LPARAM(l));
    }
}

/// Returns true to swallow the event: the app below never sees it.
fn on_mouse(msg: u32, pt: POINT) -> bool {
    let mut v = VIEW.get();
    if !v.active {
        return false;
    }
    let region = v.region_at(pt.x, pt.y);
    let mut swallow = false;
    match msg {
        WM_MOUSEMOVE => {
            // Moves inside the strip all count: resting restarts when it moves.
            if region != v.region || region == Region::Strip {
                v.region = region;
                post(WM_POINTER, pt.x as u32 as usize, pt.y as isize);
            }
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => match region {
            Region::Wing(i) if msg == WM_LBUTTONDOWN => {
                v.swallowing = true;
                swallow = true;
                post(WM_WING_CLICK, i as usize, 0);
            }
            Region::Strip => post(WM_STRIP_CLICK, 0, 0),
            Region::Outside if v.open => post(WM_ELSEWHERE, 0, 0),
            _ => {}
        },
        WM_LBUTTONUP if v.swallowing => {
            v.swallowing = false;
            swallow = true;
        }
        _ => {}
    }
    VIEW.set(v);
    swallow
}

unsafe extern "system" fn mouse_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: for an action code of 0 or more, `lp` points to a
        // MSLLHOOKSTRUCT that is valid during the call.
        let info = unsafe { &*(lp.0 as *const MSLLHOOKSTRUCT) };
        if on_mouse(wp.0 as u32, info.pt) {
            return LRESULT(1);
        }
    }
    // SAFETY: passing the call on, as a hook must.
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

/// Another window came to the front: take the top place again, so a full
/// screen app or another topmost window does not cover the shadow.
unsafe extern "system" fn foreground_changed(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    let v = VIEW.get();
    if v.active {
        // SAFETY: our own window; no move, no size, no activation.
        unsafe {
            let _ = SetWindowPos(
                v.hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

struct Shell {
    hwnd: HWND,
    renderer: Renderer,
    panel: Panel,
    hover: Hover,
    look: Look,
    monitor: Rect,
    scale: f32,
    started: Instant,
    last_frame: Instant,
    animating: bool,
    wing_hover: Option<Side>,
    hidden: bool,
    /// Our window is kept out of screen captures, so the backdrop can be read.
    can_capture: bool,
    log: Option<File>,
    inbox: Arc<Inbox>,
    model: Model,
    /// Held to keep the core running; dropped before the window's state.
    core: Option<Core>,
    /// Wings are shown for the demo, whatever the core says.
    demo_wings: bool,
}

impl Shell {
    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn log(&mut self, what: &str) {
        let ms = self.started.elapsed().as_millis();
        if let Some(f) = &mut self.log {
            let _ = writeln!(f, "[{ms:>7}] {what}");
            let _ = f.flush();
        }
    }

    /// The primary monitor and its scale: the notch sits at its top edge.
    fn refresh_monitor(&mut self) {
        // SAFETY: plain queries with local out-parameters.
        unsafe {
            let m = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(m, &mut info).as_bool() {
                let r: RECT = info.rcMonitor;
                self.monitor = Rect {
                    left: r.left,
                    top: r.top,
                    right: r.right,
                    bottom: r.bottom,
                };
            }
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            self.scale = dx as f32 / 96.0;
            self.renderer.set_dpi(dx as f32);
        }
        let (m, s) = (self.monitor, self.scale);
        self.log(&format!(
            "monitor ({}, {}, {}, {}) scale {s}",
            m.left, m.top, m.right, m.bottom
        ));
    }

    fn shape(&self) -> Rect {
        geometry::shape_rect(self.monitor, self.panel.size(), self.scale)
    }

    /// Tells the mouse hook where things are now.
    fn sync_view(&self) {
        let shape = self.shape();
        let w = self.panel.size().w;
        let open = self.panel.is_open();
        let wings =
            (!open && !self.hidden && geometry::wings_progress(w) > WINGS_SHOWN).then(|| {
                [Side::Left, Side::Right].map(|s| geometry::wing_rect(shape, s, w, self.scale))
            });
        let mut v = VIEW.get();
        v.hwnd = self.hwnd;
        v.active = !self.hidden;
        v.open = open;
        v.strip = geometry::hot_strip(self.monitor, self.scale);
        v.panel = shape;
        v.wings = wings;
        VIEW.set(v);
    }

    fn draw(&mut self, moving: bool) {
        if self.hidden {
            return;
        }
        let scene = Scene {
            size: self.panel.size(),
            look: self.look,
            wing_hover: self.wing_hover,
            title: "Pandore",
        };
        let shape = self.shape();
        if let Err(e) = self
            .renderer
            .draw(self.hwnd, &scene, shape, self.scale, moving)
        {
            self.log(&format!("draw failed: {e}"));
        }
    }

    /// Moves the shape `dt` seconds, draws it, and keeps the frame timer for
    /// as long as it is moving.
    fn frame(&mut self, dt: f32) {
        let f = self.panel.tick(dt);
        self.draw(f.animating);
        self.sync_view();
        if f.animating && !self.animating {
            self.last_frame = Instant::now();
            // SAFETY: a timer on our window.
            unsafe { SetTimer(Some(self.hwnd), TIMER_FRAME, FRAME_MS, None) };
        } else if !f.animating && self.animating {
            // SAFETY: as above.
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_FRAME);
            }
            if !self.panel.is_open() {
                self.renderer.clear_backdrop();
            }
        }
        self.animating = f.animating;
    }

    fn on_frame_timer(&mut self) {
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_frame)
            .as_secs_f32()
            .min(MAX_STEP);
        self.last_frame = now;
        self.frame(dt);
    }

    fn click_through(&self, on: bool) {
        // SAFETY: a style change on our own window.
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let flag = WS_EX_TRANSPARENT.0 as isize;
            SetWindowLongPtrW(
                self.hwnd,
                GWL_EXSTYLE,
                if on { ex | flag } else { ex & !flag },
            );
        }
    }

    fn open(&mut self, why: &str) {
        if self.panel.is_open() || self.hidden {
            return;
        }
        self.log(&format!("open ({why})"));
        self.capture_backdrop();
        self.hover.set_open(true);
        self.panel.set_open(true);
        self.click_through(false);
        self.wing_hover = None;
        self.frame(0.0);
    }

    fn close(&mut self, why: &str) {
        if !self.panel.is_open() {
            return;
        }
        self.log(&format!("close ({why})"));
        self.hover.set_open(false);
        self.panel.set_open(false);
        self.click_through(true);
        self.frame(0.0);
    }

    /// With transparency on, copy the desktop under the panel once, now.
    fn capture_backdrop(&mut self) {
        self.renderer.clear_backdrop();
        if !self.look.transparency || !self.can_capture {
            return;
        }
        let covers = Size {
            w: geometry::OPEN_WIDTH,
            h: OPEN_MAX_HEIGHT,
        };
        let mut area = geometry::shape_rect(self.monitor, covers, self.scale);
        area.bottom = area.bottom.min(self.monitor.bottom);
        if let Err(e) = self.renderer.capture_backdrop(area, covers) {
            self.log(&format!("backdrop failed: {e}"));
        }
    }

    fn wing_at(&self, x: i32, y: i32) -> Option<Side> {
        let w = self.panel.size().w;
        if self.panel.is_open() || geometry::wings_progress(w) <= WINGS_SHOWN {
            return None;
        }
        let shape = self.shape();
        [Side::Left, Side::Right]
            .into_iter()
            .find(|&s| geometry::wing_rect(shape, s, w, self.scale).contains(x, y))
    }

    fn on_pointer(&mut self, x: i32, y: i32) {
        let wing = self.wing_at(x, y);
        if wing != self.wing_hover {
            self.wing_hover = wing;
            if !self.animating {
                self.draw(false);
            }
        }
        let open = self.panel.is_open();
        let sample = Sample {
            now: self.now(),
            x,
            y,
            in_strip: geometry::hot_strip(self.monitor, self.scale).contains(x, y),
            in_panel: open && self.shape().contains(x, y),
            keyboard: false,
        };
        match self.hover.update(sample) {
            Some(Command::Open) => self.open("pointer rested"),
            Some(Command::Close) => self.close("pointer left"),
            None => {}
        }
        self.schedule_hover();
    }

    /// One timer, for the one moment the hover rules need to look again.
    fn schedule_hover(&self) {
        // SAFETY: a timer on our window.
        unsafe {
            match self.hover.deadline() {
                Some(t) => {
                    let ms = ((t - self.now()).max(0.0) * 1000.0).ceil() as u32;
                    SetTimer(Some(self.hwnd), TIMER_HOVER, ms.max(1), None);
                }
                None => {
                    let _ = KillTimer(Some(self.hwnd), TIMER_HOVER);
                }
            }
        }
    }

    fn on_hover_timer(&mut self) {
        let mut p = POINT::default();
        // SAFETY: a local out-parameter.
        if unsafe { GetCursorPos(&mut p) }.is_ok() {
            self.on_pointer(p.x, p.y);
        }
    }

    /// The core has messages: take them all and show what changed.
    fn on_core(&mut self) {
        let mut changed = crate::model::Changed::default();
        for message in self.inbox.drain() {
            changed.merge(self.model.apply(message));
        }
        if changed.addons {
            let n = self.model.addons.len();
            self.log(&format!("addons: {n}"));
        }
        if changed.wings {
            let wings = self.demo_wings || self.has_wings();
            self.panel.set_wings(wings);
        }
        if changed.any() {
            self.frame(0.0);
        }
    }

    fn has_wings(&self) -> bool {
        !self.model.wings.left.is_empty() || !self.model.wings.right.is_empty()
    }

    fn on_settings(&mut self) {
        let look = system::read_look();
        let reduced = system::reduced_motion();
        let _ = self.renderer.set_font(&system::read_font());
        let changed = look != self.look;
        self.look = look;
        self.panel.set_reduced_motion(reduced);
        if changed {
            self.log("the system look changed");
        }
        self.frame(0.0);
    }

    fn hide(&mut self, why: &str) {
        self.close(why);
        self.hidden = true;
        self.sync_view();
        // SAFETY: our own window and timers.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            let _ = KillTimer(Some(self.hwnd), TIMER_HOVER);
        }
        self.renderer.release_surface();
    }

    fn reveal(&mut self, why: &str) {
        self.log(why);
        self.hidden = false;
        self.refresh_monitor();
        self.frame(0.0);
        // SAFETY: our own window.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
    }
}

fn shell<'a>(hwnd: HWND) -> Option<&'a mut Shell> {
    // SAFETY: the pointer is the Box<Shell> `run` stored, set after creation
    // and cleared before the Box is dropped. Only the window's own thread
    // reaches it. Messages that Windows sends while the shell calls it are
    // not among the ones that read it (see `wndproc`).
    unsafe {
        let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Shell;
        p.as_mut()
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_DESTROY => {
            // SAFETY: ends the loop.
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        WM_CLOSE => {
            // SAFETY: our own window.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            return LRESULT(0);
        }
        _ => {}
    }
    let handled = matches!(
        msg,
        WM_TIMER
            | WM_POINTER
            | WM_ELSEWHERE
            | WM_STRIP_CLICK
            | WM_WING_CLICK
            | WM_CORE
            | WM_SETTINGCHANGE
            | WM_DISPLAYCHANGE
            | WM_DPICHANGED
            | WM_POWERBROADCAST
            | WM_WTSSESSION_CHANGE
    );
    // Messages the shell does not handle go straight to Windows: they can
    // arrive while the shell is in the middle of a call.
    if handled && let Some(s) = shell(hwnd) {
        match msg {
            WM_TIMER => match wp.0 {
                TIMER_FRAME => s.on_frame_timer(),
                TIMER_HOVER => {
                    // SAFETY: a timer of ours.
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_HOVER);
                    }
                    s.on_hover_timer();
                }
                TIMER_QUIT => {
                    // SAFETY: our own window.
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                }
                _ => {}
            },
            WM_POINTER => s.on_pointer(wp.0 as u32 as i32, lp.0 as i32),
            WM_ELSEWHERE => s.close("click elsewhere"),
            WM_STRIP_CLICK => {
                let now = s.now();
                s.hover.click_in_strip(now);
                s.schedule_hover();
            }
            WM_WING_CLICK => s.open("wing click"),
            WM_CORE => s.on_core(),
            WM_SETTINGCHANGE => s.on_settings(),
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                s.refresh_monitor();
                s.frame(0.0);
            }
            WM_POWERBROADCAST => {
                match wp.0 as u32 {
                    PBT_APMSUSPEND => s.hide("suspend"),
                    PBT_APMRESUMEAUTOMATIC => s.reveal("resume"),
                    _ => {}
                }
                return LRESULT(1);
            }
            WM_WTSSESSION_CHANGE => {
                match wp.0 as u32 {
                    WTS_SESSION_LOCK => s.hide("session lock"),
                    WTS_SESSION_UNLOCK => s.reveal("session unlock"),
                    _ => {}
                }
                return LRESULT(0);
            }
            _ => {}
        }
        return LRESULT(0);
    }
    // SAFETY: the default handling of a message we were given.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

/// Starts the core with this machine's folders. If it cannot start, the notch
/// stays up without addons and the log says why.
fn start_core(s: &mut Shell, inbox: Arc<Inbox>, options: &Options) {
    let data_dir = options
        .data_dir
        .clone()
        .unwrap_or_else(|| platform::data_dir(|k| std::env::var_os(k)));
    let bundled_dir = options.addons.clone().or_else(|| {
        std::env::current_exe()
            .ok()
            .and_then(|exe| platform::bundled_dir(&exe))
    });
    let platform = Arc::new(ShellPlatform {
        log: FileLog::open(&data_dir.join("pandore.log")),
        data_dir: data_dir.clone(),
        bundled_dir,
        locales: system::user_locales(),
        provided: Vec::new(),
        inbox,
    });
    match platform::start(platform) {
        Ok(core) => s.core = Some(core),
        Err(e) => s.log(&format!("the core did not start: {e}")),
    }
    let dir = data_dir.display();
    s.log(&format!("core started: {}, data {dir}", s.core.is_some()));
}

/// Opens the notch and runs until the window is closed.
pub fn run(options: Options) -> Result<()> {
    // SAFETY: setting the process's DPI mode before any window exists.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let look = system::read_look();
    let renderer = Renderer::new(&system::read_font())?;
    let log = options.log.as_ref().and_then(|p| File::create(p).ok());

    // SAFETY: standard window class and window creation; the class name is a
    // static string.
    let hwnd = unsafe {
        let hinst = GetModuleHandleW(None)?;
        let class = w!("PandoreNotch");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(Error::from_thread());
        }
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
            class,
            w!("Pandore"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(hinst.into()),
            None,
        )?
    };

    let now = Instant::now();
    let wake_target = hwnd.0 as isize;
    let inbox = Arc::new(Inbox::new(move || {
        // SAFETY: posting to a window that may be gone only fails.
        unsafe {
            let _ = PostMessageW(
                Some(HWND(wake_target as *mut _)),
                WM_CORE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }));
    let mut panel = Panel::new();
    panel.set_reduced_motion(system::reduced_motion());
    if options.demo_wings {
        panel.set_wings(true);
    }
    let mut state = Box::new(Shell {
        hwnd,
        renderer,
        panel,
        hover: Hover::new(),
        look,
        monitor: Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
        scale: 1.0,
        started: now,
        last_frame: now,
        animating: false,
        wing_hover: None,
        hidden: false,
        can_capture: false,
        log,
        inbox: inbox.clone(),
        model: Model::new(),
        core: None,
        demo_wings: options.demo_wings,
    });
    // SAFETY: affinity on our own window; Windows 10 version 2004 or later.
    state.can_capture = unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) }.is_ok();
    let (theme, accent, transparency, can_capture) = (
        state.look.theme,
        state.look.accent,
        state.look.transparency,
        state.can_capture,
    );
    state.log(&format!(
        "start: theme {theme:?}, accent ({:.2}, {:.2}, {:.2}), transparency {transparency}, capture {can_capture}",
        accent.r, accent.g, accent.b
    ));
    state.refresh_monitor();
    let ptr = Box::into_raw(state);
    // SAFETY: `ptr` stays valid until the Box is rebuilt below.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
    }
    let s = shell(hwnd).expect("just stored");
    s.sync_view();
    s.frame(0.0);
    start_core(s, inbox, &options);

    // SAFETY: hooks, session notice and timers on our own thread and window;
    // all are undone below.
    let (mouse, foreground) = unsafe {
        let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        let mouse: Option<HHOOK> = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), None, 0).ok();
        let foreground = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(foreground_changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        if let Some(secs) = options.seconds {
            SetTimer(Some(hwnd), TIMER_QUIT, secs.saturating_mul(1000), None);
        }
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        (mouse, foreground)
    };
    if mouse.is_none() {
        s.log("the mouse hook could not be installed");
    }

    let mut msg = MSG::default();
    // SAFETY: the standard loop. It ends when GetMessageW returns 0 or -1.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if let Some(h) = mouse {
            let _ = UnhookWindowsHookEx(h);
        }
        let _ = UnhookWinEvent(foreground);
        let _ = WTSUnRegisterSessionNotification(hwnd);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        VIEW.set(HookView::NONE);
        let mut state = Box::from_raw(ptr);
        // Stop the addons and join the core thread first: nothing waits for
        // the UI thread, and the window is gone.
        drop(state.core.take());
        drop(state);
    }
    Ok(())
}
