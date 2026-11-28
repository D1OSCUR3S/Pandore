//! Calls kv (not declared) and the clipboard (declared optional, not granted)
//! and shows the codes.
use pandore_native_sdk::{call, render, run};
use pandore_native_tests::{text, tree};
use serde_json::json;
fn main() {
    std::process::exit(run(|event| {
        if event["type"] == "start" {
            let kv = call("kv_get", json!({"key": "a"})).err().unwrap_or(0);
            let clip = call("clipboard_write", json!({"text": "x"}))
                .err()
                .unwrap_or(0);
            let bogus = call("not_a_call", json!({})).err().unwrap_or(0);
            let _ = render(&tree(vec![text(&format!(
                "kv {kv} clip {clip} bogus {bogus}"
            ))]));
        }
    }))
}
