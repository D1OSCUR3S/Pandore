//! Helper for Pandore WASM addons (unstable). It holds the ABI glue that every
//! addon would otherwise copy: buffer ownership, event decoding, tree
//! encoding, safe wrappers for the host imports, and [`export!`] for the
//! three exports. The ABI itself is documented in the `pandore-wasm` crate.

use std::cell::RefCell;
use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Map, Value, json};

/// Error codes returned by the host.
pub mod code {
    pub const NOT_FOUND: i32 = -1;
    pub const NOT_GRANTED: i32 = -2;
    pub const NOT_PROVIDED: i32 = -3;
    pub const BAD_INPUT: i32 = -4;
    pub const STORAGE: i32 = -5;
    pub const RATE_LIMITED: i32 = -6;
    pub const INVALID: i32 = -7;
    pub const NEEDS_USER_ACTION: i32 = -8;
    pub const BUSY: i32 = -9;
    pub const PLATFORM: i32 = -10;
}

// Built for wasm32-unknown-unknown only (see addons/Cargo.toml).
mod sys {
    #[link(wasm_import_module = "pandore")]
    unsafe extern "C" {
        pub fn log(p: *const u8, l: usize);
        pub fn granted(p: *const u8, l: usize) -> i32;
        pub fn timer_set(id: i32, ms: i32, repeat: i32) -> i32;
        pub fn timer_clear(id: i32) -> i32;
        pub fn kv_get(kp: *const u8, kl: usize, out: *mut u8, cap: usize) -> i32;
        pub fn kv_set(kp: *const u8, kl: usize, vp: *const u8, vl: usize) -> i32;
        pub fn kv_delete(kp: *const u8, kl: usize) -> i32;
        pub fn clipboard_write(p: *const u8, l: usize) -> i32;
        pub fn secret_get(kp: *const u8, kl: usize, out: *mut u8, cap: usize) -> i32;
        pub fn secret_set(kp: *const u8, kl: usize, vp: *const u8, vl: usize) -> i32;
        pub fn secret_delete(kp: *const u8, kl: usize) -> i32;
        pub fn metrics_read(kp: *const u8, kl: usize, out: *mut u8, cap: usize) -> i32;
        pub fn http_request(p: *const u8, l: usize) -> i32;
        pub fn http_cancel(id: i32) -> i32;
    }
}

// ---- events ----

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Press,
    Change,
    Submit,
    Focus,
    Blur,
}

/// An event from the host. Unknown event types are skipped by [`export!`].
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event {
    Start,
    Stop,
    GrantsChanged,
    /// Every setting the manifest declares, with its current value: after
    /// `Start`, and again when the user changes one.
    Settings {
        values: BTreeMap<String, Value>,
    },
    Widget {
        node: String,
        kind: Kind,
        #[serde(default)]
        value: Option<String>,
    },
    Timer {
        timer: u32,
    },
    HttpHead {
        request: u32,
        status: u16,
        #[serde(default)]
        headers: BTreeMap<String, String>,
    },
    HttpChunk {
        request: u32,
        data: String,
    },
    HttpEnd {
        request: u32,
    },
    HttpError {
        request: u32,
        reason: String,
    },
}

// ---- tree ----

/// A node of the widget tree, built with the functions below.
#[derive(Clone, Debug, PartialEq)]
pub struct Node(Value);

/// A visible string: an addon string key.
pub fn key(k: &str) -> Value {
    json!({ "key": k })
}

/// A visible string: text produced at runtime (user content).
pub fn value(v: &str) -> Value {
    json!({ "value": v })
}

fn node(kind: &str) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("type".into(), kind.into());
    m
}

fn with(kind: &str, fields: &[(&str, Value)]) -> Node {
    let mut m = node(kind);
    for (k, v) in fields {
        m.insert((*k).into(), v.clone());
    }
    Node(Value::Object(m))
}

fn list(children: Vec<Node>) -> Value {
    Value::Array(children.into_iter().map(|c| c.0).collect())
}

pub fn column(children: Vec<Node>) -> Node {
    with("column", &[("children", list(children))])
}

pub fn row(children: Vec<Node>) -> Node {
    with("row", &[("children", list(children))])
}

pub fn scroll(child: Node) -> Node {
    with("scroll", &[("child", child.0)])
}

/// `child` as one area the user can click: a `press` event with `id`. The
/// child may hold buttons, not a field, terminal or other pressable.
pub fn pressable(id: &str, child: Node) -> Node {
    with("pressable", &[("id", id.into()), ("child", child.0)])
}

/// A named symbol from the button icon set, decoration only.
pub fn symbol(name: &str) -> Node {
    with("icon", &[("name", name.into())])
}

pub fn text(label: Value) -> Node {
    with("text", &[("text", label)])
}

pub fn button(id: &str, label: Value) -> Node {
    with("button", &[("id", id.into()), ("label", label)])
}

pub fn text_input(id: &str, current: &str) -> Node {
    with(
        "text-input",
        &[("id", id.into()), ("value", current.into())],
    )
}

/// Clamped to 0..1, so a rounding error is not a bad tree.
pub fn meter(v: f64) -> Node {
    let v = if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    };
    with("meter", &[("value", v.into())])
}

/// A file of the addon package, as a square of `size` points.
pub fn image(path: &str, size: f64) -> Node {
    with("image", &[("path", path.into()), ("size", size.into())])
}

/// Encoded image bytes in base64 (an SVG or PNG the addon draws), as a
/// square of `size` points.
pub fn image_data(base64: &str, size: f64) -> Node {
    with("image", &[("data", base64.into()), ("size", size.into())])
}

/// A line the shell shakes harder as `level` rises. Clamped to 0..1 like
/// [`meter`].
pub fn wave(level: f64) -> Node {
    let v = if level.is_finite() {
        level.clamp(0.0, 1.0)
    } else {
        0.0
    };
    with("wave", &[("level", v.into())])
}

pub fn spacer() -> Node {
    with("spacer", &[])
}

/// Draws nothing. While the shown page has one, the open panel stays open
/// when the pointer leaves or the user clicks elsewhere.
pub fn keep_open() -> Node {
    with("keep-open", &[])
}

/// Wing `id`, declared in the manifest, shown beside the notch where the
/// user placed it. Only as a direct child of the root `column`, each `id`
/// once. Its children send no events.
pub fn wing(id: &str, children: Vec<Node>) -> Node {
    with("wing", &[("id", id.into()), ("children", list(children))])
}

impl Node {
    fn set(mut self, k: &str, v: Value) -> Node {
        if let Value::Object(m) = &mut self.0 {
            m.insert(k.into(), v);
        }
        self
    }
    /// `small`, `normal` or `large`.
    pub fn size(self, s: &str) -> Node {
        self.set("size", s.into())
    }
    pub fn bold(self) -> Node {
        self.set("weight", "bold".into())
    }
    /// `default`, `secondary` or `error`.
    pub fn color(self, c: &str) -> Node {
        self.set("color", c.into())
    }
    /// One line that scrolls sideways when it does not fit.
    pub fn marquee(self) -> Node {
        self.set("marquee", true.into())
    }
    /// A button's named icon: `play`, `pause`, `previous`, `next`, `add`,
    /// `back`, `forward`, `copy`, `delete`, `pin`, `unpin`, `restart`,
    /// `expand` or `collapse`.
    pub fn icon(self, name: &str) -> Node {
        self.set("icon", name.into())
    }
    /// A `pressable` drawn as the chosen one.
    pub fn selected(self) -> Node {
        self.set("selected", true.into())
    }
    /// A `pressable` drawn as its child alone, without the card. Pandore 0.1.8.
    pub fn plain(self) -> Node {
        self.set("plain", true.into())
    }
    /// A `scroll` with a fixed visible height in points. Pandore 0.1.7.
    pub fn height(self, points: f64) -> Node {
        self.set("height", points.into())
    }
    pub fn multiline(self) -> Node {
        self.set("multiline", true.into())
    }
    pub fn secure(self) -> Node {
        self.set("secure", true.into())
    }
    pub fn placeholder(self, label: Value) -> Node {
        self.set("placeholder", label)
    }
    pub fn json(&self) -> &Value {
        &self.0
    }
}

// ---- host calls ----

/// Calls `f` with a buffer, growing it to the length the host reports.
fn read_out(f: impl Fn(*mut u8, usize) -> i32) -> Result<Vec<u8>, i32> {
    let mut cap = 256;
    loop {
        let mut buf = vec![0u8; cap];
        let n = f(buf.as_mut_ptr(), cap);
        if n < 0 {
            return Err(n);
        }
        let n = n as usize;
        if n <= cap {
            buf.truncate(n);
            return Ok(buf);
        }
        cap = n;
    }
}

fn status(n: i32) -> Result<(), i32> {
    if n < 0 { Err(n) } else { Ok(()) }
}

fn text_of(bytes: Vec<u8>) -> Result<String, i32> {
    String::from_utf8(bytes).map_err(|_| code::BAD_INPUT)
}

pub fn log(s: &str) {
    unsafe { sys::log(s.as_ptr(), s.len()) }
}

pub fn granted(capability: &str) -> bool {
    unsafe { sys::granted(capability.as_ptr(), capability.len()) == 1 }
}

pub fn timer_set(id: u32, interval_ms: u32, repeat: bool) -> Result<(), i32> {
    status(unsafe { sys::timer_set(id as i32, interval_ms as i32, repeat as i32) })
}

pub fn timer_clear(id: u32) -> Result<(), i32> {
    status(unsafe { sys::timer_clear(id as i32) })
}

pub fn kv_get(k: &str) -> Result<String, i32> {
    text_of(read_out(|o, c| unsafe {
        sys::kv_get(k.as_ptr(), k.len(), o, c)
    })?)
}

pub fn kv_set(k: &str, v: &str) -> Result<(), i32> {
    status(unsafe { sys::kv_set(k.as_ptr(), k.len(), v.as_ptr(), v.len()) })
}

pub fn kv_delete(k: &str) -> Result<(), i32> {
    status(unsafe { sys::kv_delete(k.as_ptr(), k.len()) })
}

pub fn clipboard_write(text: &str) -> Result<(), i32> {
    status(unsafe { sys::clipboard_write(text.as_ptr(), text.len()) })
}

pub fn secret_get(k: &str) -> Result<String, i32> {
    text_of(read_out(|o, c| unsafe {
        sys::secret_get(k.as_ptr(), k.len(), o, c)
    })?)
}

pub fn secret_set(k: &str, v: &str) -> Result<(), i32> {
    status(unsafe { sys::secret_set(k.as_ptr(), k.len(), v.as_ptr(), v.len()) })
}

pub fn secret_delete(k: &str) -> Result<(), i32> {
    status(unsafe { sys::secret_delete(k.as_ptr(), k.len()) })
}

/// One sample as JSON. An empty list asks for every granted kind.
pub fn metrics_read(kinds: &[&str]) -> Result<Value, i32> {
    let asked = serde_json::to_vec(kinds).expect("strings encode");
    let bytes = read_out(|o, c| unsafe { sys::metrics_read(asked.as_ptr(), asked.len(), o, c) })?;
    serde_json::from_slice(&bytes).map_err(|_| code::BAD_INPUT)
}

/// Starts a request: `{"method","url","headers","body"}`. Returns its id.
pub fn http_request(request: &Value) -> Result<u32, i32> {
    let bytes = serde_json::to_vec(request).expect("request encodes");
    let n = unsafe { sys::http_request(bytes.as_ptr(), bytes.len()) };
    if n < 0 { Err(n) } else { Ok(n as u32) }
}

pub fn http_cancel(id: u32) -> Result<(), i32> {
    status(unsafe { sys::http_cancel(id as i32) })
}

// ---- exports ----

/// An addon: its state reacts to events and renders a tree.
pub trait Addon: Default {
    fn event(&mut self, event: Event);
    fn render(&self) -> Node;
}

thread_local! {
    static RENDERED: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[doc(hidden)]
pub fn __alloc(len: i32) -> i32 {
    let buf = vec![0u8; len.max(0) as usize].into_boxed_slice();
    Box::into_raw(buf) as *mut u8 as usize as i32
}

/// Takes back a buffer from [`__alloc`] and decodes the event in it.
///
/// # Safety
/// `ptr` and `len` must come from one earlier `__alloc` call.
#[doc(hidden)]
pub unsafe fn __event(ptr: i32, len: i32) -> Option<Event> {
    let slice = std::ptr::slice_from_raw_parts_mut(ptr as usize as *mut u8, len.max(0) as usize);
    let bytes = unsafe { Box::from_raw(slice) };
    serde_json::from_slice(&bytes).ok()
}

#[doc(hidden)]
pub fn __render(tree: &Node) -> i64 {
    RENDERED.with(|r| {
        let mut r = r.borrow_mut();
        *r = serde_json::to_vec(&tree.0).expect("tree encodes");
        ((r.as_ptr() as usize as i64) << 32) | r.len() as i64
    })
}

/// Generates `pandore_alloc`, `pandore_event` and `pandore_render` for an
/// [`Addon`] type.
#[macro_export]
macro_rules! export {
    ($addon:ty) => {
        thread_local! {
            static __PANDORE_STATE: ::std::cell::RefCell<$addon> =
                ::std::cell::RefCell::new(<$addon as ::std::default::Default>::default());
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn pandore_alloc(len: i32) -> i32 {
            $crate::__alloc(len)
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn pandore_event(ptr: i32, len: i32) {
            if let Some(e) = unsafe { $crate::__event(ptr, len) } {
                __PANDORE_STATE.with(|s| $crate::Addon::event(&mut *s.borrow_mut(), e));
            }
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn pandore_render() -> i64 {
            __PANDORE_STATE.with(|s| $crate::__render(&$crate::Addon::render(&*s.borrow())))
        }
    };
}
