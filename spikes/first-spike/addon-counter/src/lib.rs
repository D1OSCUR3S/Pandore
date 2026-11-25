//! Counter addon for the first spike. No dependencies.
//!
//! Hand-written ABI (see docs/spikes/first-spike-plan.md, section 2):
//! - `pandore_alloc(len) -> ptr`: buffer the host writes an event into.
//! - `pandore_event(ptr, len)`: handle one event (JSON bytes).
//! - `pandore_render() -> i64`: pointer (high 32 bits) and length (low 32 bits)
//!   of the widget tree as JSON, valid until the next call.
//! - `pandore_spin()`: test-only, never returns, to exercise the fuel limit.
//! Imports `pandore.log(ptr, len)` from the host base API.

use std::cell::RefCell;

#[link(wasm_import_module = "pandore")]
unsafe extern "C" {
    fn log(ptr: *const u8, len: usize);
}

#[derive(Default)]
struct State {
    count: u64,
    inbox: Vec<u8>,
    out: Vec<u8>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

// shortcut: exact byte match instead of a JSON parser, fine while the host
// serializes events with a fixed field order; parse properly if kept.
const PRESS_INCREMENT: &[u8] = br#"{"node":"increment","kind":"press"}"#;

fn host_log(msg: &str) {
    unsafe { log(msg.as_ptr(), msg.len()) }
}

#[unsafe(no_mangle)]
pub extern "C" fn pandore_alloc(len: i32) -> i32 {
    STATE.with_borrow_mut(|s| {
        s.inbox.clear();
        s.inbox.resize(len.max(0) as usize, 0);
        s.inbox.as_mut_ptr() as i32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn pandore_event(ptr: i32, len: i32) {
    STATE.with_borrow_mut(|s| {
        let start = s.inbox.as_ptr() as i32;
        if ptr != start || len as usize > s.inbox.len() {
            host_log("event outside the allocated buffer, ignored");
            return;
        }
        if &s.inbox[..len as usize] == PRESS_INCREMENT {
            s.count += 1;
        } else {
            host_log("unknown event, ignored");
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn pandore_render() -> i64 {
    STATE.with_borrow_mut(|s| {
        s.out.clear();
        let tree = format!(
            concat!(
                r#"{{"type":"column","children":["#,
                r#"{{"type":"text","key":"counter.title"}},"#,
                r#"{{"type":"text","value":"{}"}},"#,
                r#"{{"type":"button","id":"increment","key":"counter.increment"}}"#,
                r#"]}}"#
            ),
            s.count
        );
        s.out.extend_from_slice(tree.as_bytes());
        ((s.out.as_ptr() as i64) << 32) | (s.out.len() as i64)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn pandore_spin() {
    let mut n: u64 = 0;
    loop {
        // Volatile so the loop is not optimized into something else.
        unsafe { std::ptr::write_volatile(&mut n, n.wrapping_add(1)) };
    }
}
