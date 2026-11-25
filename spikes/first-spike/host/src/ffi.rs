//! C ABI for the Swift shell. Header: host/include/pandore_host.h.
//!
//! Threading: the callback runs on the host worker thread, never on the main
//! thread. Its bytes are borrowed for the duration of the call only.
//! Panics never cross the boundary: every entry point is wrapped in `guard`.

use std::ffi::{CStr, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use crate::worker::{Host, Output};

pub const KIND_TREE: i32 = 0;
pub const KIND_ERROR: i32 = 1;

pub const OK: i32 = 0;
pub const ERR_NULL: i32 = 1;
pub const ERR_UTF8: i32 = 2;
pub const ERR_PANIC: i32 = 3;

pub type Callback = extern "C" fn(context: *mut c_void, kind: i32, bytes: *const u8, len: usize);

/// The context pointer belongs to Swift, which keeps it alive until
/// `pandore_host_free` returns.
struct Context(*mut c_void);
// SAFETY: Rust never dereferences it; it is only handed back to the callback,
// whose implementation must be safe to call from any thread.
unsafe impl Send for Context {}

pub struct PandoreHost(Host);

/// Runs `f`, turning a panic into `on_panic`.
pub fn guard<T>(on_panic: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(on_panic)
}

unsafe fn str_arg<'a>(p: *const c_char) -> Result<&'a str, i32> {
    if p.is_null() {
        return Err(ERR_NULL);
    }
    unsafe { CStr::from_ptr(p) }.to_str().map_err(|_| ERR_UTF8)
}

/// Returns null on a bad argument. Load errors arrive through the callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_host_new(
    package_path: *const c_char,
    locale: *const c_char,
    callback: Option<Callback>,
    context: *mut c_void,
) -> *mut PandoreHost {
    guard(std::ptr::null_mut(), || {
        let (Ok(path), Ok(locale), Some(cb)) =
            (unsafe { str_arg(package_path) }, unsafe { str_arg(locale) }, callback)
        else {
            return std::ptr::null_mut();
        };
        let ctx = Context(context);
        let sink = move |out: Output| {
            let ctx = &ctx;
            let (kind, bytes) = match out {
                Output::Tree(t) => match serde_json::to_vec(&t) {
                    Ok(b) => (KIND_TREE, b),
                    Err(_) => (KIND_ERROR, b"host.error.internal".to_vec()),
                },
                Output::Error(key) => (KIND_ERROR, key.as_bytes().to_vec()),
            };
            cb(ctx.0, kind, bytes.as_ptr(), bytes.len());
        };
        let host = Host::start(PathBuf::from(path), locale.to_owned(), sink);
        Box::into_raw(Box::new(PandoreHost(host)))
    })
}

/// Queues an event and returns at once. Safe to call from the main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_host_send_event(
    host: *const PandoreHost,
    node: *const c_char,
    kind: *const c_char,
) -> i32 {
    guard(ERR_PANIC, || {
        let Some(host) = (unsafe { host.as_ref() }) else { return ERR_NULL };
        match (unsafe { str_arg(node) }, unsafe { str_arg(kind) }) {
            (Ok(n), Ok(k)) => {
                host.0.send_event(n, k);
                OK
            }
            (Err(e), _) | (_, Err(e)) => e,
        }
    })
}

/// Stops the worker and waits for it. No callback runs after this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_host_free(host: *mut PandoreHost) {
    guard((), || {
        if !host.is_null() {
            drop(unsafe { Box::from_raw(host) });
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_turns_a_panic_into_an_error_code() {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let code = guard(ERR_PANIC, || -> i32 { panic!("boom") });
        std::panic::set_hook(prev);
        assert_eq!(code, ERR_PANIC);
    }

    #[test]
    fn null_arguments_are_rejected() {
        let p = unsafe { pandore_host_new(std::ptr::null(), std::ptr::null(), None, std::ptr::null_mut()) };
        assert!(p.is_null());
        assert_eq!(unsafe { pandore_host_send_event(std::ptr::null(), std::ptr::null(), std::ptr::null()) }, ERR_NULL);
        unsafe { pandore_host_free(std::ptr::null_mut()) };
    }
}
