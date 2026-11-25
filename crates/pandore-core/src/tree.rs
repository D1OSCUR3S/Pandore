//! The widget tree an addon describes, docs/specs/MANIFEST.md section 5, and its
//! resolved form for the shell. The addon sends the whole tree on each render;
//! every node that sends events has an `id`, unique in the tree (decided).

use std::collections::BTreeSet;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

use crate::UserMessage;
use crate::l10n::AddonStrings;

/// A visible string: an addon string key, or text produced at runtime. Exactly
/// one of the two (Q4).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Label {
    pub key: Option<String>,
    pub value: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextSize {
    Small,
    #[default]
    Normal,
    Large,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Weight {
    #[default]
    Normal,
    Bold,
}

/// A node as the addon describes it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Node {
    Column {
        children: Vec<Node>,
    },
    Row {
        children: Vec<Node>,
    },
    Scroll {
        child: Box<Node>,
    },
    Text {
        text: Label,
        #[serde(default)]
        size: TextSize,
        #[serde(default)]
        weight: Weight,
        #[serde(default)]
        monospace: bool,
    },
    Button {
        id: String,
        label: Label,
    },
    TextInput {
        id: String,
        #[serde(default)]
        value: String,
        placeholder: Option<Label>,
        #[serde(default)]
        multiline: bool,
        #[serde(default)]
        secure: bool,
    },
    /// An image from the addon package.
    Image {
        path: String,
    },
    Meter {
        value: f64,
    },
    /// A struct variant so that unknown fields are refused, like every other node.
    Spacer {},
}

/// A node as the shell receives it: every label is display text.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ShellNode {
    Column {
        children: Vec<ShellNode>,
    },
    Row {
        children: Vec<ShellNode>,
    },
    Scroll {
        child: Box<ShellNode>,
    },
    Text {
        text: String,
        size: TextSize,
        weight: Weight,
        monospace: bool,
    },
    Button {
        id: String,
        label: String,
    },
    TextInput {
        id: String,
        value: String,
        placeholder: Option<String>,
        multiline: bool,
        secure: bool,
    },
    Image {
        path: String,
    },
    Meter {
        value: f64,
    },
    Spacer,
}

/// What a tree is checked against.
pub struct TreeContext<'a> {
    pub strings: &'a AddonStrings,
    pub chain: &'a [String],
    /// Whether `ui.text-input` is declared, granted and provided.
    pub text_input_available: bool,
}

/// Checks the tree and resolves its labels. A bad tree is the addon's failure.
pub fn resolve(node: &Node, cx: &TreeContext) -> Result<ShellNode, UserMessage> {
    let mut ids = BTreeSet::new();
    resolve_node(node, cx, &mut ids)
}

fn resolve_node(
    node: &Node,
    cx: &TreeContext,
    ids: &mut BTreeSet<String>,
) -> Result<ShellNode, UserMessage> {
    let mut id = |id: &str| {
        if id.is_empty() {
            Err(UserMessage::new("tree.error.empty-id"))
        } else if !ids.insert(id.to_string()) {
            Err(UserMessage::new("tree.error.duplicate-id").with("id", id))
        } else {
            Ok(id.to_string())
        }
    };
    let children = |list: &[Node], ids: &mut BTreeSet<String>| {
        list.iter()
            .map(|c| resolve_node(c, cx, ids))
            .collect::<Result<Vec<_>, _>>()
    };
    Ok(match node {
        Node::Column { children: c } => ShellNode::Column {
            children: children(c, ids)?,
        },
        Node::Row { children: c } => ShellNode::Row {
            children: children(c, ids)?,
        },
        Node::Scroll { child } => ShellNode::Scroll {
            child: Box::new(resolve_node(child, cx, ids)?),
        },
        Node::Text {
            text,
            size,
            weight,
            monospace,
        } => ShellNode::Text {
            text: label(text, cx)?,
            size: *size,
            weight: *weight,
            monospace: *monospace,
        },
        Node::Button { id: i, label: l } => ShellNode::Button {
            id: id(i)?,
            label: label(l, cx)?,
        },
        Node::TextInput {
            id: i,
            value,
            placeholder,
            multiline,
            secure,
        } => {
            if !cx.text_input_available {
                return Err(UserMessage::new("tree.error.text-input-not-available"));
            }
            ShellNode::TextInput {
                id: id(i)?,
                value: value.clone(),
                placeholder: placeholder.as_ref().map(|p| label(p, cx)).transpose()?,
                multiline: *multiline,
                secure: *secure,
            }
        }
        Node::Image { path } => {
            let ok = !path.is_empty()
                && Path::new(path)
                    .components()
                    .all(|c| matches!(c, Component::Normal(_)));
            if !ok {
                return Err(UserMessage::new("tree.error.invalid-image-path"));
            }
            ShellNode::Image { path: path.clone() }
        }
        Node::Meter { value } => {
            if !(0.0..=1.0).contains(value) {
                return Err(UserMessage::new("tree.error.meter-out-of-range"));
            }
            ShellNode::Meter { value: *value }
        }
        Node::Spacer {} => ShellNode::Spacer,
    })
}

/// A missing key is shown as the key itself, so the problem is visible without
/// failing the addon (the spec makes it a fallback outside the default locale).
fn label(l: &Label, cx: &TreeContext) -> Result<String, UserMessage> {
    match (&l.key, &l.value) {
        (Some(k), None) => Ok(cx.strings.resolve(cx.chain, k).unwrap_or(k).to_string()),
        (None, Some(v)) => Ok(v.clone()),
        _ => Err(UserMessage::new("tree.error.label-key-or-value")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Node {
        serde_json::from_str(json).unwrap()
    }

    fn cx(strings: &AddonStrings, text_input: bool) -> TreeContext<'_> {
        static CHAIN: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        TreeContext {
            strings,
            chain: CHAIN.get_or_init(|| vec!["en".into()]),
            text_input_available: text_input,
        }
    }

    fn strings() -> AddonStrings {
        let dir = crate::test_dir("tree");
        std::fs::write(
            dir.join("en.toml"),
            "title = \"Counter\"\nadd = \"Add one\"\n",
        )
        .unwrap();
        AddonStrings::load(&dir).unwrap()
    }

    #[test]
    fn resolves_keys_and_keeps_runtime_text() {
        let s = strings();
        let tree = parse(
            r#"{"type":"column","children":[
                {"type":"text","text":{"key":"title"},"weight":"bold"},
                {"type":"text","text":{"value":"3"}},
                {"type":"button","id":"inc","label":{"key":"add"}},
                {"type":"meter","value":0.5},
                {"type":"spacer"}]}"#,
        );
        let out = resolve(&tree, &cx(&s, false)).unwrap();
        let json = serde_json::to_value(&out).unwrap();
        assert_eq!(json["children"][0]["text"], "Counter");
        assert_eq!(json["children"][0]["weight"], "bold");
        assert_eq!(json["children"][1]["text"], "3");
        assert_eq!(
            json["children"][2],
            serde_json::json!({"type":"button","id":"inc","label":"Add one"})
        );
    }

    #[test]
    fn bad_trees_are_refused_with_a_key() {
        let s = strings();
        let rows = [
            (
                r#"{"type":"row","children":[{"type":"button","id":"a","label":{"value":"x"}},{"type":"button","id":"a","label":{"value":"y"}}]}"#,
                true,
                "tree.error.duplicate-id",
            ),
            (
                r#"{"type":"button","id":"","label":{"value":"x"}}"#,
                true,
                "tree.error.empty-id",
            ),
            (
                r#"{"type":"text","text":{"key":"title","value":"x"}}"#,
                true,
                "tree.error.label-key-or-value",
            ),
            (
                r#"{"type":"text","text":{}}"#,
                true,
                "tree.error.label-key-or-value",
            ),
            (
                r#"{"type":"text-input","id":"t"}"#,
                false,
                "tree.error.text-input-not-available",
            ),
            (
                r#"{"type":"image","path":"../x.png"}"#,
                true,
                "tree.error.invalid-image-path",
            ),
            (
                r#"{"type":"meter","value":1.5}"#,
                true,
                "tree.error.meter-out-of-range",
            ),
        ];
        for (json, text_input, key) in rows {
            assert_eq!(
                resolve(&parse(json), &cx(&s, text_input)).unwrap_err().key,
                key,
                "{json}"
            );
        }
    }

    #[test]
    fn decoding_rejects_unknown_nodes_fields_and_missing_ids() {
        for json in [
            r#"{"type":"canvas"}"#,
            r#"{"type":"spacer","size":3}"#,
            r#"{"type":"button","label":{"value":"x"}}"#,
        ] {
            assert!(serde_json::from_str::<Node>(json).is_err(), "{json}");
        }
    }

    #[test]
    fn text_input_when_available_and_missing_key_falls_back_to_the_key() {
        let s = strings();
        let t =
            parse(r#"{"type":"text-input","id":"q","placeholder":{"key":"nope"},"secure":true}"#);
        let out = resolve(&t, &cx(&s, true)).unwrap();
        assert_eq!(
            out,
            ShellNode::TextInput {
                id: "q".into(),
                value: String::new(),
                placeholder: Some("nope".into()),
                multiline: false,
                secure: true
            }
        );
    }
}
