//! Test addons for the native tier, one binary each in `src/bin`. They are
//! built from source by `cargo test` and used only by `tests/native.rs`.

use serde_json::{Value, json};

/// A root column with a header title and the given children.
pub fn tree(children: Vec<Value>) -> Value {
    json!({"type": "column", "children": children})
}

/// A text node with runtime text.
pub fn text(value: &str) -> Value {
    json!({"type": "text", "text": {"value": value}})
}

/// A button with an id and runtime text.
pub fn button(id: &str, value: &str) -> Value {
    json!({"type": "button", "id": id, "label": {"value": value}})
}
