//! Widget tree, subset of the spec vocabulary (section 5) used by the spike.
//! The addon tree uses string keys or runtime text; the host resolves keys and
//! sends the shell a tree that holds display text only.

use serde::{Deserialize, Serialize};

use crate::strings::Strings;

/// What the addon sends. Spike choices, not in the spec: `key` versus `value`
/// marks a string key versus runtime text; `id` is assigned by the addon.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum AddonNode {
    Column { children: Vec<AddonNode> },
    Row { children: Vec<AddonNode> },
    Text { key: Option<String>, value: Option<String> },
    Button { id: String, key: String },
}

/// What the shell receives.
#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ShellNode {
    Column { children: Vec<ShellNode> },
    Row { children: Vec<ShellNode> },
    Text { text: String },
    Button { id: String, text: String },
}

/// Fails with a host string key.
pub fn resolve(node: AddonNode, strings: &Strings) -> Result<ShellNode, &'static str> {
    let text = |key: &str| strings.get(key).map(str::to_owned).ok_or("addon.error.missing-string");
    Ok(match node {
        AddonNode::Column { children } => ShellNode::Column { children: resolve_all(children, strings)? },
        AddonNode::Row { children } => ShellNode::Row { children: resolve_all(children, strings)? },
        AddonNode::Text { key: Some(k), value: None } => ShellNode::Text { text: text(&k)? },
        AddonNode::Text { key: None, value: Some(v) } => ShellNode::Text { text: v },
        AddonNode::Text { .. } => return Err("addon.error.bad-tree"),
        AddonNode::Button { id, key } => ShellNode::Button { id, text: text(&key)? },
    })
}

fn resolve_all(nodes: Vec<AddonNode>, strings: &Strings) -> Result<Vec<ShellNode>, &'static str> {
    nodes.into_iter().map(|n| resolve(n, strings)).collect()
}
