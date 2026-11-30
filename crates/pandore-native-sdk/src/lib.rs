//! Addon side of the Pandore native tier (unstable 0.x API).
//!
//! A native addon is an executable that the core starts as a child process
//! and talks to over stdin and stdout ([`protocol`]). This crate speaks the
//! protocol for the addon: Rust addons use the functions below, C and Swift
//! addons use the C ABI in `include/pandore_native.h`, built from the same
//! code into `libpandore_native_sdk.a`.
//!
//! Rules for addon authors:
//! - stdout belongs to the protocol. Anything else written there breaks a
//!   frame and the core stops the addon. Use [`log`] or stderr.
//! - Events reach the handler one at a time, on the thread that called
//!   [`run`]. [`render`], [`call`] and [`log`] may be called from any thread.
//! - Host calls return the same codes as for WASM addons: -1 not found, -2 not
//!   declared or not granted, -3 not provided, -4 bad input, -5 storage error,
//!   -6 rate limited, -7 invalid argument, -8 needs a user action, -9 busy,
//!   -10 platform error, -11 the host is gone.
//!
//! Running in a separate process is not a sandbox: the addon runs with the
//! user's rights, and only what goes through the host is checked.

pub mod protocol;

use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};

use serde_json::{Value, json};

/// Returned by every call once the host has closed the connection.
pub const HOST_GONE: i32 = -11;
/// Frames from the host larger than this end the addon.
const MAX_FRAME: usize = 1024 * 1024;

/// What the host said in the handshake.
#[derive(Clone, Debug)]
pub struct Hello {
    pub id: String,
    pub api: String,
    pub locales: Vec<String>,
}

struct Sdk {
    out: Mutex<std::io::Stdout>,
    pending: Mutex<HashMap<u64, Sender<(i32, Value)>>>,
    seq: AtomicU64,
    hello: Hello,
}

static SDK: OnceLock<Sdk> = OnceLock::new();

fn sdk() -> Option<&'static Sdk> {
    SDK.get()
}

fn send(sdk: &Sdk, message: &Value) -> Result<(), i32> {
    let bytes = serde_json::to_vec(message).map_err(|_| -4)?;
    let mut out = sdk.out.lock().unwrap_or_else(|e| e.into_inner());
    protocol::write_frame(&mut *out, &bytes).map_err(|_| HOST_GONE)
}

/// The handshake, once [`run`] has started.
pub fn hello() -> Option<Hello> {
    sdk().map(|s| s.hello.clone())
}

/// Runs the protocol until the host sends `stop` or closes the connection.
/// `on_event` gets each event as JSON, the same shape as for WASM addons.
/// Returns 0 on a normal end, a negative code when the handshake fails.
pub fn run(mut on_event: impl FnMut(&Value)) -> i32 {
    let mut stdin = std::io::stdin().lock();
    let Ok(Some(first)) = protocol::read_frame(&mut stdin, MAX_FRAME) else {
        return HOST_GONE;
    };
    let Ok(hello) = serde_json::from_slice::<Value>(&first) else {
        return -4;
    };
    if hello["type"] != "hello" {
        return -4;
    }
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let parsed = Hello {
        id: text(&hello["id"]),
        api: text(&hello["api"]),
        locales: hello["locales"]
            .as_array()
            .map(|a| a.iter().map(text).collect())
            .unwrap_or_default(),
    };
    let sdk = SDK.get_or_init(|| Sdk {
        out: Mutex::new(std::io::stdout()),
        pending: Mutex::new(HashMap::new()),
        seq: AtomicU64::new(1),
        hello: parsed,
    });
    if send(
        sdk,
        &json!({"type": "hello", "protocol": protocol::PROTOCOL, "api": protocol::API}),
    )
    .is_err()
    {
        return HOST_GONE;
    }
    drop(stdin);

    let (events, inbox) = channel::<Value>();
    std::thread::Builder::new()
        .name("pandore-native-sdk-reader".into())
        .spawn(move || {
            let mut stdin = std::io::stdin().lock();
            while let Ok(Some(frame)) = protocol::read_frame(&mut stdin, MAX_FRAME) {
                let Ok(message) = serde_json::from_slice::<Value>(&frame) else {
                    break;
                };
                match message["type"].as_str() {
                    Some("event") => {
                        if events.send(message["event"].clone()).is_err() {
                            break;
                        }
                    }
                    Some("reply") => {
                        let seq = message["seq"].as_u64().unwrap_or(0);
                        let waiter = sdk.pending.lock().unwrap().remove(&seq);
                        if let Some(w) = waiter {
                            let code = message["code"].as_i64().unwrap_or(-7) as i32;
                            let _ = w.send((code, message["result"].clone()));
                        }
                    }
                    _ => break,
                }
            }
            // The host is gone: wake every waiting call.
            sdk.pending.lock().unwrap().clear();
        })
        .expect("reader thread starts");

    for event in inbox {
        on_event(&event);
        if send(sdk, &json!({"type": "done"})).is_err() {
            return 0;
        }
        if event["type"] == "stop" {
            return 0;
        }
    }
    0
}

/// Sends the whole widget tree, the WASM vocabulary.
pub fn render(tree: &Value) -> Result<(), i32> {
    let sdk = sdk().ok_or(HOST_GONE)?;
    send(sdk, &json!({"type": "render", "tree": tree}))
}

/// One host call, for example `call("kv_get", json!({"key": "a"}))`.
/// Blocks until the host replies.
pub fn call(name: &str, args: Value) -> Result<Value, i32> {
    let sdk = sdk().ok_or(HOST_GONE)?;
    let seq = sdk.seq.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = channel();
    sdk.pending.lock().unwrap().insert(seq, tx);
    if let Err(code) = send(
        sdk,
        &json!({"type": "call", "seq": seq, "name": name, "args": args}),
    ) {
        sdk.pending.lock().unwrap().remove(&seq);
        return Err(code);
    }
    match rx.recv() {
        Ok((0, result)) => Ok(result),
        Ok((code, _)) => Err(code),
        Err(_) => Err(HOST_GONE),
    }
}

/// One line for the developer log.
pub fn log(text: &str) {
    if let Some(sdk) = sdk() {
        let _ = send(sdk, &json!({"type": "log", "text": text}));
    } else {
        let _ = writeln!(std::io::stderr(), "{text}");
    }
}

// ---- C ABI, include/pandore_native.h ----

/// An addon for [`pandore_native_run`].
#[repr(C)]
pub struct PandoreNativeAddon {
    pub ctx: *mut c_void,
    pub on_event: Option<unsafe extern "C" fn(ctx: *mut c_void, json: *const u8, len: usize)>,
}

/// Bytes owned by the SDK. Free with [`pandore_native_bytes_free`].
#[repr(C)]
pub struct PandoreNativeBytes {
    pub ptr: *mut u8,
    pub len: usize,
}

fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(fallback)
}

/// # Safety
/// `bytes` must be null with `len` 0, or valid for `len` bytes.
unsafe fn slice<'a>(bytes: *const u8, len: usize) -> Option<&'a [u8]> {
    if bytes.is_null() {
        return (len == 0).then_some(&[]);
    }
    // SAFETY: the caller guarantees `bytes` is valid for `len` bytes.
    Some(unsafe { std::slice::from_raw_parts(bytes, len) })
}

/// Runs the protocol until stop. Returns 0 on a normal end.
///
/// # Safety
/// `addon` must point to a valid struct, and `ctx` must stay valid until this
/// returns. `on_event` is called on this thread with bytes borrowed for the
/// call only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_native_run(addon: *const PandoreNativeAddon) -> i32 {
    guard(-4, || {
        if addon.is_null() {
            return -4;
        }
        // SAFETY: checked non-null; the caller guarantees validity.
        let addon = unsafe { &*addon };
        let (ctx, Some(on_event)) = (addon.ctx, addon.on_event) else {
            return -4;
        };
        run(|event| {
            let bytes = serde_json::to_vec(event).unwrap_or_default();
            // SAFETY: the callback contract is documented in the header.
            unsafe { on_event(ctx, bytes.as_ptr(), bytes.len()) };
        })
    })
}

/// Sends a whole tree (JSON). Returns 0 or a negative code.
///
/// # Safety
/// `json` must be valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_native_render(json: *const u8, len: usize) -> i32 {
    guard(-4, || {
        // SAFETY: the caller guarantees `json` is valid for `len` bytes.
        let Some(bytes) = (unsafe { slice(json, len) }) else {
            return -4;
        };
        let Ok(tree) = serde_json::from_slice::<Value>(bytes) else {
            return -4;
        };
        render(&tree).map_or_else(|c| c, |()| 0)
    })
}

/// One host call. `args` is a JSON object (or empty for `{}`). On success the
/// result is written to `out` as JSON and must be freed.
///
/// # Safety
/// `name` must be a NUL-terminated string, `args` valid for `len` bytes, and
/// `out` null or valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_native_call(
    name: *const c_char,
    args: *const u8,
    len: usize,
    out: *mut PandoreNativeBytes,
) -> i32 {
    guard(-4, || {
        if name.is_null() {
            return -4;
        }
        // SAFETY: checked non-null; NUL-terminated by contract.
        let Ok(name) = unsafe { CStr::from_ptr(name) }.to_str() else {
            return -4;
        };
        // SAFETY: the caller guarantees `args` is valid for `len` bytes.
        let Some(bytes) = (unsafe { slice(args, len) }) else {
            return -4;
        };
        let args = if bytes.is_empty() {
            json!({})
        } else {
            match serde_json::from_slice::<Value>(bytes) {
                Ok(v) => v,
                Err(_) => return -4,
            }
        };
        match call(name, args) {
            Ok(result) => {
                if !out.is_null() {
                    let mut bytes = serde_json::to_vec(&result)
                        .unwrap_or_default()
                        .into_boxed_slice();
                    let written = PandoreNativeBytes {
                        ptr: bytes.as_mut_ptr(),
                        len: bytes.len(),
                    };
                    std::mem::forget(bytes);
                    // SAFETY: checked non-null; valid for a write by contract.
                    unsafe { out.write(written) };
                }
                0
            }
            Err(code) => code,
        }
    })
}

/// Frees bytes returned by [`pandore_native_call`].
///
/// # Safety
/// `bytes` must come from this SDK and be freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_native_bytes_free(bytes: PandoreNativeBytes) {
    guard((), || {
        if !bytes.ptr.is_null() {
            // SAFETY: made from a boxed slice of this length in `pandore_native_call`.
            drop(unsafe {
                Box::from_raw(std::ptr::slice_from_raw_parts_mut(bytes.ptr, bytes.len))
            });
        }
    })
}

/// One log line (UTF-8, lossy).
///
/// # Safety
/// `text` must be valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_native_log(text: *const u8, len: usize) -> i32 {
    guard(-4, || {
        // SAFETY: the caller guarantees `text` is valid for `len` bytes.
        let Some(bytes) = (unsafe { slice(text, len) }) else {
            return -4;
        };
        log(&String::from_utf8_lossy(bytes));
        0
    })
}
