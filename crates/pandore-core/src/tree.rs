//! The widget tree an addon describes, docs/specs/MANIFEST.md section 5, and its
//! resolved form for the shell. The addon sends the whole tree on each render;
//! every node that sends events has an `id`, unique in the tree (decided).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

use crate::UserMessage;
use crate::l10n::AddonStrings;
use crate::wings::WingDecl;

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

/// Named text colors; the shell maps each to a system color (W6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextColor {
    #[default]
    Default,
    Secondary,
    Error,
}

/// A named icon for a button; each shell draws its own symbol. The label
/// stays the accessible name and tooltip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ButtonIcon {
    Play,
    Pause,
    Previous,
    Next,
    Add,
    Back,
    Copy,
    Delete,
    /// Pin something; `unpin` is the pinned state, pressed to undo it.
    Pin,
    Unpin,
    Restart,
    /// The way ahead, the opposite of `back` (a next page or tab).
    Forward,
    /// Output volume (a middle level), a low and a high level, and its
    /// muted state.
    Volume,
    VolumeLow,
    VolumeHigh,
    VolumeMute,
    /// Display brightness.
    Brightness,
    /// Something that opens below, and its open state, pressed to close it.
    Expand,
    Collapse,
}

/// Limits on one tree, host settings (W10). Exceeding one is a bad tree. The
/// encoded size is checked by the tier before decoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeLimits {
    pub max_encoded_bytes: usize,
    pub max_nodes: usize,
    pub max_depth: usize,
    pub max_string_bytes: usize,
}

impl TreeLimits {
    pub const DEFAULT: TreeLimits = TreeLimits {
        max_encoded_bytes: 256 * 1024,
        max_nodes: 1_000,
        max_depth: 32,
        max_string_bytes: 64 * 1024,
    };
}

impl Default for TreeLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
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
        /// Visible height in points; the child scrolls inside it. Absent,
        /// the region grows with its child.
        #[serde(default)]
        height: Option<f64>,
    },
    /// One child the user can click as a whole (a card, a chart). The child
    /// may hold buttons, which take their own clicks, but no text field,
    /// terminal or other `pressable`.
    Pressable {
        id: String,
        child: Box<Node>,
        /// Drawn as the chosen one of its kind (an open gauge).
        #[serde(default)]
        selected: bool,
        /// Drawn as its child alone, without the card (a list row).
        #[serde(default)]
        plain: bool,
    },
    Text {
        text: Label,
        #[serde(default)]
        size: TextSize,
        #[serde(default)]
        weight: Weight,
        #[serde(default)]
        monospace: bool,
        #[serde(default)]
        color: TextColor,
        /// One line that scrolls sideways when it does not fit.
        #[serde(default)]
        marquee: bool,
    },
    Button {
        id: String,
        label: Label,
        icon: Option<ButtonIcon>,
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
    /// A terminal the shell draws: the addon streams what its program writes
    /// (`terminal_write`) and gets keys (`input`) and the size (`resize`).
    /// Requires `ui.text-input`. `font` names the font family to draw it
    /// with; the shell's own monospaced font when absent, empty or not
    /// installed.
    Terminal {
        id: String,
        #[serde(default)]
        font: Option<String>,
    },
    /// An image: a file of the addon package (`path`), or encoded bytes the
    /// addon provides in base64 (`data`, for artwork). Exactly one of the two.
    /// `size` makes it a square of that many points with rounded corners.
    Image {
        path: Option<String>,
        data: Option<String>,
        size: Option<f64>,
    },
    Meter {
        value: f64,
    },
    /// A named symbol, decoration only: the addon shows the value as text.
    Icon {
        name: ButtonIcon,
    },
    /// A few bars the shell animates while `active` (playing music), still
    /// otherwise. They show no real audio level.
    Visualizer {
        #[serde(default)]
        active: bool,
    },
    /// A line the shell shakes, wider and faster as `level` (0 to 1) rises,
    /// coloured green, orange then red. Decoration: the value goes in text.
    Wave {
        level: f64,
    },
    /// A struct variant so that unknown fields are refused, like every other node.
    Spacer {},
    /// Draws nothing: while the shown page has one, the open panel does not
    /// close when the pointer leaves or the user clicks elsewhere.
    KeepOpen {},
    /// One declared wing, shown beside the notch where the user placed it,
    /// apart from the page. Only as a direct child of a root `column`, each
    /// `id` once. Its children are laid out as a row and send no events.
    Wing {
        id: String,
        #[serde(default)]
        children: Vec<Node>,
    },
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
        height: Option<f64>,
    },
    Pressable {
        id: String,
        child: Box<ShellNode>,
        selected: bool,
        plain: bool,
    },
    Text {
        text: String,
        size: TextSize,
        weight: Weight,
        monospace: bool,
        color: TextColor,
        marquee: bool,
    },
    Button {
        id: String,
        label: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        icon: Option<ButtonIcon>,
    },
    TextInput {
        id: String,
        value: String,
        placeholder: Option<String>,
        multiline: bool,
        secure: bool,
    },
    Terminal {
        id: String,
        font: Option<String>,
    },
    Image {
        path: Option<String>,
        data: Option<String>,
        size: Option<f64>,
    },
    Meter {
        value: f64,
    },
    Icon {
        name: ButtonIcon,
    },
    Wave {
        level: f64,
    },
    Visualizer {
        active: bool,
    },
    Spacer,
    KeepOpen,
    /// Split from the page by the core before the tree reaches the shell.
    Wing {
        id: String,
        children: Vec<ShellNode>,
    },
}

/// The largest `size` of an image, in points: the open panel is 560 wide.
const MAX_IMAGE_SIZE: f64 = 400.0;
/// The open panel is at most 400 points tall.
const MAX_SCROLL_HEIGHT: f64 = 400.0;

/// What a tree is checked against.
pub struct TreeContext<'a> {
    pub strings: &'a AddonStrings,
    pub chain: &'a [String],
    /// Whether `ui.text-input` is declared, granted and provided.
    pub text_input_available: bool,
    /// The wings the manifest declares.
    pub wings: &'a [WingDecl],
    pub limits: TreeLimits,
}

/// Checks the tree and resolves its labels. A bad tree is the addon's failure.
pub fn resolve(node: &Node, cx: &TreeContext) -> Result<ShellNode, UserMessage> {
    let mut walk = Walk::default();
    resolve_node(node, cx, &mut walk, 1)
}

/// Checks the nodes of a `transient_show` as a wing's and resolves them.
pub fn resolve_transient(
    leading: Vec<Node>,
    trailing: Vec<Node>,
    cx: &TreeContext,
) -> Result<(Vec<ShellNode>, Vec<ShellNode>), UserMessage> {
    let mut walk = Walk {
        in_wing: true,
        ..Walk::default()
    };
    let mut side = |list: &[Node]| {
        list.iter()
            .map(|c| resolve_node(c, cx, &mut walk, 2))
            .collect::<Result<Vec<_>, _>>()
    };
    Ok((side(&leading)?, side(&trailing)?))
}

/// Takes the `wing` nodes out of a resolved root column: the page, and each
/// wing's children by wing id.
pub fn split_wings(tree: ShellNode) -> (ShellNode, BTreeMap<String, Vec<ShellNode>>) {
    let mut wings = BTreeMap::new();
    let page = match tree {
        ShellNode::Column { children } => ShellNode::Column {
            children: children
                .into_iter()
                .filter_map(|c| match c {
                    ShellNode::Wing { id, children } => {
                        wings.insert(id, children);
                        None
                    }
                    other => Some(other),
                })
                .collect(),
        },
        other => other,
    };
    (page, wings)
}

#[derive(Default)]
struct Walk {
    ids: BTreeSet<String>,
    nodes: usize,
    /// The wing ids seen.
    wings: BTreeSet<String>,
    /// Inside a wing, where nodes send no events.
    in_wing: bool,
    /// Inside a `pressable`, whose child sends no events of its own.
    in_pressable: bool,
}

fn resolve_node(
    node: &Node,
    cx: &TreeContext,
    walk: &mut Walk,
    depth: usize,
) -> Result<ShellNode, UserMessage> {
    walk.nodes += 1;
    if walk.nodes > cx.limits.max_nodes {
        return Err(UserMessage::new("tree.error.too-many-nodes")
            .with("limit", cx.limits.max_nodes.to_string()));
    }
    if depth > cx.limits.max_depth {
        return Err(
            UserMessage::new("tree.error.too-deep").with("limit", cx.limits.max_depth.to_string())
        );
    }
    let ids = &mut walk.ids;
    let mut id = |id: &str| {
        if id.is_empty() {
            Err(UserMessage::new("tree.error.empty-id"))
        } else if !ids.insert(id.to_string()) {
            Err(UserMessage::new("tree.error.duplicate-id").with("id", id))
        } else {
            Ok(id.to_string())
        }
    };
    let children = |list: &[Node], walk: &mut Walk| {
        list.iter()
            .map(|c| resolve_node(c, cx, walk, depth + 1))
            .collect::<Result<Vec<_>, _>>()
    };
    // A wing is resolved where it is allowed, among the root column's
    // children, below; anywhere else it is refused.
    if matches!(node, Node::Wing { .. }) {
        return Err(UserMessage::new("tree.error.wing-misplaced"));
    }
    if walk.in_wing
        && matches!(
            node,
            Node::Button { .. }
                | Node::TextInput { .. }
                | Node::Terminal { .. }
                | Node::Pressable { .. }
                | Node::KeepOpen {}
        )
    {
        return Err(UserMessage::new("tree.error.events-in-wing"));
    }
    if walk.in_pressable
        && matches!(
            node,
            Node::TextInput { .. } | Node::Terminal { .. } | Node::Pressable { .. }
        )
    {
        return Err(UserMessage::new("tree.error.events-in-pressable"));
    }
    Ok(match node {
        Node::Column { children: c } if depth == 1 => ShellNode::Column {
            children: c
                .iter()
                .map(|child| match child {
                    Node::Wing { id, children: wc } => {
                        if !cx.wings.iter().any(|w| &w.id == id) {
                            return Err(UserMessage::new("tree.error.unknown-wing").with("id", id));
                        }
                        if !walk.wings.insert(id.clone()) {
                            return Err(
                                UserMessage::new("tree.error.duplicate-wing").with("id", id)
                            );
                        }
                        walk.nodes += 1;
                        walk.in_wing = true;
                        let children = wc
                            .iter()
                            .map(|c| resolve_node(c, cx, walk, depth + 2))
                            .collect::<Result<Vec<_>, _>>();
                        walk.in_wing = false;
                        Ok(ShellNode::Wing {
                            id: id.clone(),
                            children: children?,
                        })
                    }
                    other => resolve_node(other, cx, walk, depth + 1),
                })
                .collect::<Result<Vec<_>, _>>()?,
        },
        Node::Column { children: c } => ShellNode::Column {
            children: children(c, walk)?,
        },
        Node::Row { children: c } => ShellNode::Row {
            children: children(c, walk)?,
        },
        Node::Scroll { child, height } => {
            if height.is_some_and(|h| !(1.0..=MAX_SCROLL_HEIGHT).contains(&h)) {
                return Err(UserMessage::new("tree.error.invalid-scroll-height"));
            }
            ShellNode::Scroll {
                child: Box::new(resolve_node(child, cx, walk, depth + 1)?),
                height: *height,
            }
        }
        Node::Pressable {
            id: i,
            child,
            selected,
            plain,
        } => {
            let id = id(i)?;
            walk.in_pressable = true;
            let child = resolve_node(child, cx, walk, depth + 1);
            walk.in_pressable = false;
            ShellNode::Pressable {
                id,
                child: Box::new(child?),
                selected: *selected,
                plain: *plain,
            }
        }
        Node::Text {
            text,
            size,
            weight,
            monospace,
            color,
            marquee,
        } => ShellNode::Text {
            text: label(text, cx)?,
            size: *size,
            weight: *weight,
            monospace: *monospace,
            color: *color,
            marquee: *marquee,
        },
        Node::Button {
            id: i,
            label: l,
            icon,
        } => ShellNode::Button {
            id: id(i)?,
            label: label(l, cx)?,
            icon: *icon,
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
                value: checked(value, cx)?.to_string(),
                placeholder: placeholder.as_ref().map(|p| label(p, cx)).transpose()?,
                multiline: *multiline,
                secure: *secure,
            }
        }
        Node::Terminal { id: i, font } => {
            if !cx.text_input_available {
                return Err(UserMessage::new("tree.error.text-input-not-available"));
            }
            ShellNode::Terminal {
                id: id(i)?,
                font: font
                    .as_ref()
                    .map(|f| checked(f, cx))
                    .transpose()?
                    .filter(|f| !f.is_empty())
                    .cloned(),
            }
        }
        Node::Image { path, data, size } => {
            if path.is_some() == data.is_some()
                || size.is_some_and(|s| !(1.0..=MAX_IMAGE_SIZE).contains(&s))
            {
                return Err(UserMessage::new("tree.error.invalid-image"));
            }
            if let Some(path) = path {
                let ok = !path.is_empty()
                    && Path::new(path)
                        .components()
                        .all(|c| matches!(c, Component::Normal(_)));
                if !ok {
                    return Err(UserMessage::new("tree.error.invalid-image-path"));
                }
            }
            ShellNode::Image {
                path: path.clone(),
                data: data.as_ref().map(|d| checked(d, cx).cloned()).transpose()?,
                size: *size,
            }
        }
        Node::Visualizer { active } => ShellNode::Visualizer { active: *active },
        Node::Wave { level } => {
            if !(0.0..=1.0).contains(level) {
                return Err(UserMessage::new("tree.error.wave-out-of-range"));
            }
            ShellNode::Wave { level: *level }
        }
        Node::Meter { value } => {
            if !(0.0..=1.0).contains(value) {
                return Err(UserMessage::new("tree.error.meter-out-of-range"));
            }
            ShellNode::Meter { value: *value }
        }
        Node::Icon { name } => ShellNode::Icon { name: *name },
        Node::Spacer {} => ShellNode::Spacer,
        Node::KeepOpen {} => ShellNode::KeepOpen,
        Node::Wing { .. } => unreachable!("refused above"),
    })
}

/// A missing key is shown as the key itself, so the problem is visible without
/// failing the addon (the spec makes it a fallback outside the default locale).
fn label(l: &Label, cx: &TreeContext) -> Result<String, UserMessage> {
    match (&l.key, &l.value) {
        (Some(k), None) => Ok(cx
            .strings
            .resolve(cx.chain, checked(k, cx)?)
            .unwrap_or(k)
            .to_string()),
        (None, Some(v)) => Ok(checked(v, cx)?.clone()),
        _ => Err(UserMessage::new("tree.error.label-key-or-value")),
    }
}

fn checked<'s>(s: &'s String, cx: &TreeContext) -> Result<&'s String, UserMessage> {
    if s.len() > cx.limits.max_string_bytes {
        return Err(UserMessage::new("tree.error.string-too-long")
            .with("limit", cx.limits.max_string_bytes.to_string()));
    }
    Ok(s)
}

impl ShellNode {
    /// Whether a node with this `id` is in the tree, so events for stale ids
    /// can be dropped.
    pub fn has_id(&self, wanted: &str) -> bool {
        match self {
            ShellNode::Column { children } | ShellNode::Row { children } => {
                children.iter().any(|c| c.has_id(wanted))
            }
            ShellNode::Scroll { child, .. } => child.has_id(wanted),
            ShellNode::Pressable { id, child, .. } => id == wanted || child.has_id(wanted),
            ShellNode::Button { id, .. }
            | ShellNode::TextInput { id, .. }
            | ShellNode::Terminal { id, .. } => id == wanted,
            _ => false,
        }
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
            wings: &[],
            limits: TreeLimits {
                max_encoded_bytes: 0,
                max_nodes: 6,
                max_depth: 3,
                max_string_bytes: 8,
            },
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
    fn a_transient_is_checked_as_a_wing() {
        let s = strings();
        let nodes = |json: &str| serde_json::from_str::<Vec<Node>>(json).unwrap();
        let (leading, trailing) = resolve_transient(
            nodes(r#"[{"type":"icon","name":"volume"},{"type":"text","text":{"value":"81%"}}]"#),
            nodes(r#"[{"type":"meter","value":0.81}]"#),
            &cx(&s, true),
        )
        .unwrap();
        assert_eq!(serde_json::to_value(&leading[0]).unwrap()["name"], "volume");
        assert_eq!(trailing, vec![ShellNode::Meter { value: 0.81 }]);
        // No wing or button inside it, and the usual node rules hold.
        assert!(
            resolve_transient(
                nodes(r#"[{"type":"wing","id":"w"}]"#),
                vec![],
                &cx(&s, true)
            )
            .is_err()
        );
        assert!(
            resolve_transient(
                nodes(r#"[{"type":"button","id":"b","label":{"value":"x"}}]"#),
                vec![],
                &cx(&s, true)
            )
            .is_err()
        );
        assert!(
            resolve_transient(
                nodes(r#"[{"type":"meter","value":2}]"#),
                vec![],
                &cx(&s, true)
            )
            .is_err()
        );
        assert!(serde_json::from_str::<Node>(r#"{"type":"icon","name":"unknown"}"#).is_err());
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
        assert_eq!(json["children"][0]["marquee"], false);
        assert_eq!(json["children"][1]["text"], "3");
        assert_eq!(
            json["children"][2],
            serde_json::json!({"type":"button","id":"inc","label":"Add one"})
        );
    }

    #[test]
    fn artwork_and_visualizer_pass_through() {
        let s = strings();
        let tree = parse(
            r#"{"type":"row","children":[
                {"type":"image","data":"AA==","size":40},
                {"type":"visualizer","active":true},
                {"type":"wave","level":0.5},
                {"type":"button","id":"p","label":{"value":"Play"},"icon":"play"}]}"#,
        );
        let json = serde_json::to_value(resolve(&tree, &cx(&s, false)).unwrap()).unwrap();
        assert_eq!(
            json["children"][0],
            serde_json::json!({"type":"image","path":null,"data":"AA==","size":40.0})
        );
        assert_eq!(
            json["children"][1],
            serde_json::json!({"type":"visualizer","active":true})
        );
        assert_eq!(
            json["children"][2],
            serde_json::json!({"type":"wave","level":0.5})
        );
        assert_eq!(
            json["children"][3],
            serde_json::json!({"type":"button","id":"p","label":"Play","icon":"play"})
        );
    }

    #[test]
    fn a_terminal_needs_text_input_and_an_id() {
        let s = strings();
        let t = parse(r#"{"type":"terminal","id":"term"}"#);
        let out = resolve(&t, &cx(&s, true)).unwrap();
        assert_eq!(
            out,
            ShellNode::Terminal {
                id: "term".into(),
                font: None
            }
        );
        // A font is passed on; an empty one is none.
        let f = parse(r#"{"type":"terminal","id":"term","font":"Menlo"}"#);
        assert!(matches!(
            resolve(&f, &cx(&s, true)).unwrap(),
            ShellNode::Terminal { font: Some(f), .. } if f == "Menlo"
        ));
        let empty = parse(r#"{"type":"terminal","id":"term","font":""}"#);
        assert!(matches!(
            resolve(&empty, &cx(&s, true)).unwrap(),
            ShellNode::Terminal { font: None, .. }
        ));
        assert!(out.has_id("term"));
        assert_eq!(
            resolve(&t, &cx(&s, false)).unwrap_err().key,
            "tree.error.text-input-not-available"
        );
        assert!(serde_json::from_str::<Node>(r#"{"type":"terminal"}"#).is_err());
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
            (r#"{"type":"image"}"#, true, "tree.error.invalid-image"),
            (
                r#"{"type":"scroll","child":{"type":"spacer"},"height":0}"#,
                true,
                "tree.error.invalid-scroll-height",
            ),
            (
                r#"{"type":"scroll","child":{"type":"spacer"},"height":401}"#,
                true,
                "tree.error.invalid-scroll-height",
            ),
            (
                r#"{"type":"image","path":"a.png","data":"AA=="}"#,
                true,
                "tree.error.invalid-image",
            ),
            (
                r#"{"type":"image","data":"AA==","size":0}"#,
                true,
                "tree.error.invalid-image",
            ),
            (
                r#"{"type":"image","data":"AAAAAAAAAAAA"}"#,
                true,
                "tree.error.string-too-long",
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
    fn each_tree_limit_is_enforced() {
        let s = strings();
        let spacers = |n: usize| vec![r#"{"type":"spacer"}"#; n].join(",");
        let rows = [
            (
                format!(r#"{{"type":"column","children":[{}]}}"#, spacers(5)),
                None,
            ),
            (
                format!(r#"{{"type":"column","children":[{}]}}"#, spacers(6)),
                Some("tree.error.too-many-nodes"),
            ),
            (
                r#"{"type":"scroll","child":{"type":"scroll","child":{"type":"spacer"}}}"#.into(),
                None,
            ),
            (
                r#"{"type":"scroll","child":{"type":"scroll","child":{"type":"scroll","child":{"type":"spacer"}}}}"#.into(),
                Some("tree.error.too-deep"),
            ),
            (r#"{"type":"text","text":{"value":"12345678"}}"#.into(), None),
            (
                r#"{"type":"text","text":{"value":"123456789"}}"#.into(),
                Some("tree.error.string-too-long"),
            ),
            (
                r#"{"type":"text","text":{"key":"123456789"}}"#.into(),
                Some("tree.error.string-too-long"),
            ),
            (
                r#"{"type":"text-input","id":"t","value":"123456789"}"#.into(),
                Some("tree.error.string-too-long"),
            ),
        ];
        for (json, key) in rows {
            let got = resolve(&parse(&json), &cx(&s, true));
            assert_eq!(got.err().map(|e| e.key), key.map(str::to_string), "{json}");
        }
    }

    #[test]
    fn color_decodes_and_ids_are_found() {
        let s = strings();
        let t = parse(
            r#"{"type":"row","children":[{"type":"text","text":{"value":"x"},"color":"error"},{"type":"button","id":"go","label":{"value":"x"}}]}"#,
        );
        let out = resolve(&t, &cx(&s, true)).unwrap();
        assert_eq!(
            serde_json::to_value(&out).unwrap()["children"][0]["color"],
            "error"
        );
        assert!(out.has_id("go") && !out.has_id("nope"));
        assert!(
            serde_json::from_str::<Node>(r#"{"type":"text","text":{"value":"x"},"color":"red"}"#)
                .is_err()
        );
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
    fn wings_are_declared_once_at_the_top_of_the_root_column() {
        let s = strings();
        let mut c = cx(&s, true);
        c.limits.max_nodes = 20;
        let decls = [crate::wings::WingDecl {
            id: "w".into(),
            name: "title".into(),
            size: 1,
            conditional: false,
            place: None,
        }];
        c.wings = &decls;
        let wing =
            r#"{"type":"wing","id":"w","children":[{"type":"text","text":{"key":"title"}}]}"#;
        let ok = parse(&format!(
            r#"{{"type":"column","children":[{wing},{{"type":"spacer"}}]}}"#
        ));
        let (page, wings) = split_wings(resolve(&ok, &c).unwrap());
        assert_eq!(
            page,
            ShellNode::Column {
                children: vec![ShellNode::Spacer]
            }
        );
        assert_eq!(
            serde_json::to_value(&wings["w"]).unwrap(),
            serde_json::json!([{"type":"text","text":"Counter","size":"normal","weight":"normal","monospace":false,"color":"default","marquee":false}])
        );
        for (bad, key) in [
            (wing.to_string(), "tree.error.wing-misplaced"),
            (format!(r#"{{"type":"row","children":[{wing}]}}"#), "tree.error.wing-misplaced"),
            (format!(r#"{{"type":"column","children":[{wing},{wing}]}}"#), "tree.error.duplicate-wing"),
            (r#"{"type":"column","children":[{"type":"wing","id":"x"}]}"#.into(), "tree.error.unknown-wing"),
            (
                r#"{"type":"column","children":[{"type":"wing","id":"w","children":[{"type":"button","id":"b","label":{"value":"x"}}]}]}"#.into(),
                "tree.error.events-in-wing",
            ),
        ] {
            assert_eq!(resolve(&parse(&bad), &c).unwrap_err().key, key, "{bad}");
        }
    }

    #[test]
    fn pressable_has_an_id_and_a_child_without_events() {
        let s = strings();
        let c = cx(&s, false);
        let t = parse(r#"{"type":"pressable","id":"cpu","child":{"type":"spacer"}}"#);
        let out = resolve(&t, &c).unwrap();
        assert!(out.has_id("cpu"));
        assert_eq!(
            serde_json::to_value(&out).unwrap(),
            serde_json::json!({"type":"pressable","id":"cpu","child":{"type":"spacer"},"selected":false,"plain":false})
        );
        let with_button = r#"{"type":"pressable","id":"p","child":{"type":"button","id":"b","label":{"value":"x"}}}"#;
        let out = resolve(&parse(with_button), &c).unwrap();
        assert!(out.has_id("p") && out.has_id("b"));
        for bad in [
            r#"{"type":"pressable","id":"p","child":{"type":"pressable","id":"q","child":{"type":"spacer"}}}"#,
            r#"{"type":"pressable","id":"p","child":{"type":"terminal","id":"t"}}"#,
        ] {
            assert_eq!(
                resolve(&parse(bad), &c).unwrap_err().key,
                "tree.error.events-in-pressable"
            );
        }
        let dup = r#"{"type":"row","children":[{"type":"pressable","id":"p","child":{"type":"spacer"}},{"type":"button","id":"p","label":{"value":"x"}}]}"#;
        assert_eq!(
            resolve(&parse(dup), &c).unwrap_err().key,
            "tree.error.duplicate-id"
        );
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
