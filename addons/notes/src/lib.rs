//! Notes: plain-text notes kept in `storage.kv`, edited in a multi-line
//! input, copied with the optional `clipboard.write`.

use pandore_addon::*;

/// Characters of a note shown in the list.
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

#[derive(Default)]
struct Notes {
    notes: Vec<String>,
    selected: Option<usize>,
    clipboard: bool,
    /// String key of the last status line, and whether it is an error.
    status: Option<(&'static str, bool)>,
}

impl Notes {
    fn save(&mut self) {
        let json = serde_json::to_string(&self.notes).expect("notes encode");
        if kv_set("notes", &json).is_err() {
            self.status = Some(("notes.save-failed", true));
        }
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
                self.clipboard = granted("clipboard.write");
            }
            Event::GrantsChanged => self.clipboard = granted("clipboard.write"),
            Event::Widget { node, kind, value } => {
                self.status = None;
                match (node.as_str(), kind) {
                    ("new", Kind::Press) => {
                        self.notes.push(String::new());
                        self.selected = Some(self.notes.len() - 1);
                        self.save();
                    }
                    ("editor", Kind::Change) => {
                        if let (Some(i), Some(v)) = (self.selected, value) {
                            self.notes[i] = cut(v, MAX_NOTE_BYTES);
                            self.save();
                        }
                    }
                    ("delete", Kind::Press) => {
                        if let Some(i) = self.selected.take() {
                            self.notes.remove(i);
                            self.save();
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
        let list = self
            .notes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let first: String = n
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(TITLE_CHARS)
                    .collect();
                let label = if first.trim().is_empty() {
                    key("notes.untitled")
                } else {
                    value(&first)
                };
                button(&format!("note-{i}"), label)
            })
            .collect();
        let mut body = vec![
            row(vec![
                text(key("notes.title")).bold(),
                spacer(),
                button("new", key("notes.new")),
            ]),
            scroll(column(list)),
        ];
        match self.selected {
            Some(i) => {
                body.push(
                    text_input("editor", &self.notes[i])
                        .multiline()
                        .placeholder(key("notes.placeholder")),
                );
                let mut actions = vec![button("delete", key("notes.delete"))];
                if self.clipboard {
                    actions.push(button("copy", key("notes.copy")));
                }
                body.push(row(actions));
            }
            None => body.push(text(key("notes.empty")).color("secondary")),
        }
        if let Some((k, error)) = self.status {
            body.push(text(key(k)).color(if error { "error" } else { "secondary" }));
        }
        column(body)
    }
}

export!(Notes);
