//! Conformance: handshake, start, render, press, kv, a timer, stop.
use pandore_native_sdk::{call, render, run};
use pandore_native_tests::{button, text, tree};
use serde_json::json;

fn show(note: &str) {
    let count = call("kv_get", json!({"key": "count"}))
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "0".into());
    let _ = render(&tree(vec![
        text(&format!("count {count}")),
        text(note),
        button("inc", "Add"),
    ]));
}

fn main() {
    std::process::exit(run(|event| match event["type"].as_str() {
        Some("start") => {
            let _ = call(
                "timer_set",
                json!({"id": 1, "interval_ms": 250, "repeat": false}),
            );
            show("started");
        }
        Some("timer") => show("tick"),
        Some("widget") if event["node"] == "inc" => {
            let n: u64 = call("kv_get", json!({"key": "count"}))
                .ok()
                .and_then(|v| v.as_str()?.parse().ok())
                .unwrap_or(0);
            let _ = call(
                "kv_set",
                json!({"key": "count", "value": (n + 1).to_string()}),
            );
            show("pressed");
        }
        _ => {}
    }))
}
