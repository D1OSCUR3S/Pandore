//! What the shell knows from the core: the addon list, the page of each
//! addon, the wings, the notices and the pending confirmation.
//!
//! The UI thread feeds it the messages from the `Inbox` and reads it to
//! draw. It says what changed, so the shell draws a frame only when what is
//! on the screen is different. No OS call here.

use std::collections::BTreeMap;

use pandore_core::{
    UserMessage,
    bus::{AddonSummary, ConfirmationRequest, ShellMessage},
    tree::ShellNode,
    wings::ShownWings,
};

/// What a message changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changed {
    pub addons: bool,
    pub trees: bool,
    pub wings: bool,
    pub notices: bool,
    pub confirmation: bool,
}

impl Changed {
    pub fn any(self) -> bool {
        self.addons || self.trees || self.wings || self.notices || self.confirmation
    }

    pub fn merge(&mut self, other: Changed) {
        self.addons |= other.addons;
        self.trees |= other.trees;
        self.wings |= other.wings;
        self.notices |= other.notices;
        self.confirmation |= other.confirmation;
    }
}

#[derive(Debug, Default)]
pub struct Model {
    pub addons: Vec<AddonSummary>,
    /// The last page of each addon that has one.
    pub trees: BTreeMap<String, ShellNode>,
    pub wings: ShownWings,
    /// Notices by addon, `None` for one about the app itself.
    pub notices: BTreeMap<Option<String>, UserMessage>,
    pub confirmation: Option<Box<ConfirmationRequest>>,
    /// Why the last import was refused.
    pub import_errors: Vec<UserMessage>,
}

impl Model {
    pub fn new() -> Self {
        Self::default()
    }

    /// The user answered the confirmation: it is gone from the screen.
    pub fn clear_confirmation(&mut self) -> Changed {
        let had = self.confirmation.take().is_some();
        Changed {
            confirmation: had,
            ..Changed::default()
        }
    }

    /// Applies one message. The store, the terminal and the transient wings
    /// are not shown yet: their messages change nothing here.
    pub fn apply(&mut self, message: ShellMessage) -> Changed {
        let mut changed = Changed::default();
        match message {
            ShellMessage::Addons(list) => {
                if list != self.addons {
                    changed.addons = true;
                    // A page or notice of an addon that left the list goes too.
                    let known = |id: &str| list.iter().any(|a| a.id == id);
                    let before = self.trees.len();
                    self.trees.retain(|id, _| known(id));
                    changed.trees = self.trees.len() != before;
                    let before = self.notices.len();
                    self.notices.retain(|id, _| id.as_deref().is_none_or(known));
                    changed.notices = self.notices.len() != before;
                    self.addons = list;
                }
            }
            ShellMessage::Tree { id, tree } => {
                if self.trees.get(&id) != Some(&tree) {
                    self.trees.insert(id, tree);
                    changed.trees = true;
                }
            }
            ShellMessage::Wings(wings) => {
                if wings != self.wings {
                    self.wings = wings;
                    changed.wings = true;
                }
            }
            ShellMessage::Notice { id, message } => {
                if self.notices.get(&id) != Some(&message) {
                    self.notices.insert(id, message);
                    changed.notices = true;
                }
            }
            ShellMessage::Uninstalled { id } => {
                changed.trees = self.trees.remove(&id).is_some();
                changed.notices = self.notices.remove(&Some(id)).is_some();
            }
            ShellMessage::ConfirmationRequest(request) => {
                self.confirmation = Some(request);
                changed.confirmation = true;
            }
            ShellMessage::ImportRejected { errors } => {
                self.import_errors = errors;
                changed.notices = true;
            }
            ShellMessage::Terminal { .. }
            | ShellMessage::TerminalClosed { .. }
            | ShellMessage::Transient { .. }
            | ShellMessage::Store(_)
            | ShellMessage::SourceConfirmation { .. }
            | ShellMessage::StoreError { .. } => {}
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use pandore_core::tree::{TextColor, TextSize, Weight};

    use super::*;

    fn text(t: &str) -> ShellNode {
        ShellNode::Text {
            text: t.into(),
            size: TextSize::Normal,
            weight: Weight::Normal,
            monospace: false,
            color: TextColor::Default,
            marquee: false,
        }
    }

    fn tree(id: &str, t: &str) -> ShellMessage {
        ShellMessage::Tree {
            id: id.into(),
            tree: text(t),
        }
    }

    #[test]
    fn a_new_page_changes_the_trees_and_the_same_page_changes_nothing() {
        let mut m = Model::new();
        assert_eq!(
            m.apply(tree("notes", "a")),
            Changed {
                trees: true,
                ..Changed::default()
            }
        );
        assert!(!m.apply(tree("notes", "a")).any(), "same page, no frame");
        assert!(m.apply(tree("notes", "b")).trees);
        assert_eq!(m.trees["notes"], text("b"));
    }

    #[test]
    fn an_empty_list_changes_nothing_at_start() {
        let mut m = Model::new();
        assert!(!m.apply(ShellMessage::Addons(Vec::new())).any());
    }

    #[test]
    fn wings_and_notices_are_kept_by_owner() {
        let mut m = Model::new();
        let w = ShownWings::default();
        assert!(!m.apply(ShellMessage::Wings(w)).any());
        let n = |id: Option<&str>, key: &str| ShellMessage::Notice {
            id: id.map(Into::into),
            message: UserMessage::new(key),
        };
        assert!(m.apply(n(None, "app.notice")).notices);
        assert!(m.apply(n(Some("a"), "addon.notice")).notices);
        assert!(!m.apply(n(Some("a"), "addon.notice")).any());
        assert_eq!(m.notices.len(), 2);
    }

    #[test]
    fn uninstalling_removes_the_page_and_the_notice() {
        let mut m = Model::new();
        m.apply(tree("a", "x"));
        m.apply(ShellMessage::Notice {
            id: Some("a".into()),
            message: UserMessage::new("k"),
        });
        let c = m.apply(ShellMessage::Uninstalled { id: "a".into() });
        assert!(c.trees && c.notices);
        assert!(m.trees.is_empty() && m.notices.is_empty());
        assert!(!m.apply(ShellMessage::Uninstalled { id: "a".into() }).any());
    }

    #[test]
    fn the_messages_not_shown_yet_change_nothing() {
        let mut m = Model::new();
        let c = m.apply(ShellMessage::TerminalClosed {
            id: "a".into(),
            node: "n".into(),
        });
        assert!(!c.any());
    }

    #[test]
    fn changes_merge() {
        let mut a = Changed {
            trees: true,
            ..Changed::default()
        };
        a.merge(Changed {
            wings: true,
            ..Changed::default()
        });
        assert!(a.trees && a.wings && !a.addons);
    }
}
