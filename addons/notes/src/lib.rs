//! Notes: plain-text notes kept in `storage.kv`, edited in a multi-line
//! input, copied with the optional `clipboard.write`.
//!
//! Two views: the list, newest first, and the editor of one note. One note
//! can be pinned: its title then shows in the `pinned` wing, beside the
//! notch, open or closed.

use pandore_addon::*;
use serde_json::Value;

/// Characters of a note shown in the list and beside the housing.
const TITLE_CHARS: usize = 40;
/// Below the host's string limit (64 KiB by default), so a long paste is cut
/// instead of making a bad tree.
const MAX_NOTE_BYTES: usize = 60 * 1024;

fn cut(mut s: String, max: usize) -> String {
    if s.len() > max {
        let mut end = max;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
    }
    s
}

/// The first non-empty line, as a list or header label.
fn title(note: &str) -> Value {
    match note.lines().map(str::trim).find(|l| !l.is_empty()) {
        Some(l) => value(&l.chars().take(TITLE_CHARS).collect::<String>()),
        None => key("notes.untitled"),
    }
}

#[derive(Default)]
struct Notes {
    notes: Vec<String>,
    /// Index of the pinned note.
    pinned: Option<usize>,
    /// The note open in the editor; the list when none.
    selected: Option<usize>,
    clipboard: bool,
    /// Delete was pressed once; the next press deletes.
    armed: bool,
    /// String key of the last status line, and whether it is an error.
    status: Option<(&'static str, bool)>,
}

impl Notes {
    fn save(&mut self) {
        let json = serde_json::to_string(&self.notes).expect("notes encode");
        let pinned = self.pinned.map(|i| i.to_string()).unwrap_or_default();
        if kv_set("notes", &json).is_err() || kv_set("pinned", &pinned).is_err() {
            self.status = Some(("notes.save-failed", true));
        }
    }

    /// Removes note `i` and keeps the pinned index on the same note.
    fn remove(&mut self, i: usize) {
        self.notes.remove(i);
        self.pinned = match self.pinned {
            Some(p) if p == i => None,
            Some(p) if p > i => Some(p - 1),
            p => p,
        };
        self.save();
    }

    /// Back to the list. A note left empty is dropped, so "new" then "back"
    /// leaves nothing behind.
    fn close(&mut self) {
        if let Some(i) = self.selected.take()
            && self.notes[i].trim().is_empty()
        {
            self.remove(i);
        }
    }

    fn list(&self) -> Vec<Node> {
        let mut body = vec![row(vec![
            text(key("notes.title")).size("large").bold(),
            text(value(&self.notes.len().to_string())).color("secondary"),
            spacer(),
            button("new", key("notes.new")).icon("add"),
        ])];
        if self.notes.is_empty() {
            body.push(text(key("notes.empty")).color("secondary"));
            return body;
        }
        // The pinned note first, then the others in stored order (newest first).
        let order = self
            .pinned
            .into_iter()
            .chain((0..self.notes.len()).filter(|&i| Some(i) != self.pinned));
        let items = order
            .map(|i| button(&format!("note-{i}"), title(&self.notes[i])))
            .collect();
        body.push(scroll(column(items)));
        body
    }

    fn editor(&self, i: usize) -> Vec<Node> {
        let pinned = self.pinned == Some(i);
        let mut actions = vec![
            button("back", key("notes.back")).icon("back"),
            spacer(),
            if pinned {
                button("pin", key("notes.unpin")).icon("unpin")
            } else {
                button("pin", key("notes.pin")).icon("pin")
            },
        ];
        if self.clipboard {
            actions.push(button("copy", key("notes.copy")).icon("copy"));
        }
        actions.push(button("delete", key("notes.delete")).icon("delete"));
        let mut body = vec![
            row(actions),
            text_input("editor", &self.notes[i])
                .multiline()
                .placeholder(key("notes.placeholder")),
        ];
        if pinned && self.status.is_none() {
            body.push(text(key("notes.pinned")).size("small").color("secondary"));
        }
        body
    }
}

impl Addon for Notes {
    fn event(&mut self, e: Event) {
        match e {
            Event::Start => {
                self.notes = kv_get("notes")
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_default();
                self.pinned = kv_get("pinned")
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .filter(|&i| i < self.notes.len());
                self.clipboard = granted("clipboard.write");
            }
            Event::GrantsChanged => self.clipboard = granted("clipboard.write"),
            Event::Widget { node, kind, value } => {
                let armed = std::mem::take(&mut self.armed);
                if matches!(kind, Kind::Press | Kind::Change) {
                    self.status = None;
                }
                match (node.as_str(), kind) {
                    ("new", Kind::Press) => {
                        self.notes.insert(0, String::new());
                        self.pinned = self.pinned.map(|p| p + 1);
                        self.selected = Some(0);
                        self.save();
                    }
                    ("back", Kind::Press) => self.close(),
                    ("editor", Kind::Change) => {
                        if let (Some(i), Some(v)) = (self.selected, value) {
                            self.notes[i] = cut(v, MAX_NOTE_BYTES);
                            self.save();
                        }
                    }
                    // Focus and blur of the editor keep a pending delete.
                    ("editor", _) => self.armed = armed,
                    ("pin", Kind::Press) => {
                        if let Some(i) = self.selected {
                            self.pinned = if self.pinned == Some(i) {
                                None
                            } else {
                                Some(i)
                            };
                            self.save();
                        }
                    }
                    ("delete", Kind::Press) => {
                        if let Some(i) = self.selected {
                            if armed {
                                self.selected = None;
                                self.remove(i);
                            } else {
                                self.armed = true;
                                self.status = Some(("notes.delete-confirm", true));
                            }
                        }
                    }
                    ("copy", Kind::Press) => {
                        if let Some(i) = self.selected {
                            self.status = Some(match clipboard_write(&self.notes[i]) {
                                Ok(()) => ("notes.copied", false),
                                Err(_) => ("notes.copy-failed", true),
                            });
                        }
                    }
                    (n, Kind::Press) => {
                        if let Some(i) = n.strip_prefix("note-").and_then(|i| i.parse().ok())
                            && i < self.notes.len()
                        {
                            self.selected = Some(i);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn render(&self) -> Node {
        let mut body = Vec::new();
        // Beside the notch: a pin and the pinned title.
        if let Some(p) = self.pinned {
            body.push(wing(
                "pinned",
                vec![
                    image("pin.svg", 14.0),
                    text(title(&self.notes[p])).marquee(),
                ],
            ));
        }
        body.extend(match self.selected {
            Some(i) => self.editor(i),
            None => self.list(),
        });
        if let Some((k, error)) = self.status {
            body.push(
                text(key(k))
                    .size("small")
                    .color(if error { "error" } else { "secondary" }),
            );
        }
        column(body)
    }
}

export!(Notes);
