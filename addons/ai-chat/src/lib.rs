//! AI chat: sends the conversation to a chat service over `net.http` and
//! shows the streamed reply as it arrives. The API key lives in
//! `storage.secret`, the conversation in `storage.kv`. Copying a reply uses
//! the optional `clipboard.write`.
//!
//! Wire protocol (placeholder): POST a JSON `{"messages":[{"role","text"}]}`;
//! the response body is the reply as plain text, streamed in chunks.

use pandore_addon::*;
use serde_json::json;

const URL: &str = "https://api.example.org/v1/chat";
const KEY: &str = "api-key";
/// Messages kept in the history.
const MAX_MESSAGES: usize = 40;
/// Bytes of one message shown, and of all messages shown, kept under the
/// host's tree limits (64 KiB per string, 256 KiB per tree, by default).
const MAX_SHOWN_MESSAGE: usize = 16 * 1024;
const MAX_SHOWN_TOTAL: usize = 160 * 1024;

#[derive(Default)]
struct Chat {
    has_key: bool,
    key_draft: String,
    prompt: String,
    /// (is the user, text)
    messages: Vec<(bool, String)>,
    pending: Option<u32>,
    clipboard: bool,
    error: Option<&'static str>,
}

fn shown(s: &str) -> &str {
    if s.len() <= MAX_SHOWN_MESSAGE {
        return s;
    }
    let mut start = s.len() - MAX_SHOWN_MESSAGE;
    while !s.is_char_boundary(start) {
        start += 1;
    }
    &s[start..]
}

impl Chat {
    fn save(&self) {
        let start = self.messages.len().saturating_sub(MAX_MESSAGES);
        let json = serde_json::to_string(&self.messages[start..]).expect("history encodes");
        let _ = kv_set("history", &json);
    }

    fn send(&mut self) {
        let prompt = self.prompt.trim().to_string();
        if self.pending.is_some() || prompt.is_empty() {
            return;
        }
        let Ok(api_key) = secret_get(KEY) else {
            self.has_key = false;
            return;
        };
        self.messages.push((true, prompt));
        let history: Vec<_> = self
            .messages
            .iter()
            .map(|(user, t)| json!({"role": if *user { "user" } else { "assistant" }, "text": t}))
            .collect();
        let request = json!({
            "method": "POST",
            "url": URL,
            "headers": {
                "authorization": format!("Bearer {api_key}"),
                "content-type": "application/json",
            },
            "body": json!({ "messages": history }).to_string(),
        });
        match http_request(&request) {
            Ok(id) => {
                self.pending = Some(id);
                self.prompt.clear();
                self.messages.push((false, String::new()));
            }
            Err(_) => {
                self.messages.pop();
                self.error = Some("chat.error.request");
            }
        }
    }

    fn finish(&mut self, error: Option<&'static str>) {
        self.pending = None;
        self.error = error;
        if error.is_some()
            && self
                .messages
                .last()
                .is_some_and(|(u, t)| !u && t.is_empty())
        {
            self.messages.pop();
        }
        self.save();
    }
}

impl Addon for Chat {
    fn event(&mut self, e: Event) {
        match e {
            Event::Start => {
                self.has_key = secret_get(KEY).is_ok();
                self.messages = kv_get("history")
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_default();
                self.clipboard = granted("clipboard.write");
            }
            Event::GrantsChanged => self.clipboard = granted("clipboard.write"),
            Event::Widget { node, kind, value } => {
                let v = value.unwrap_or_default();
                match (node.as_str(), kind) {
                    ("key", Kind::Change) => self.key_draft = v,
                    ("save-key", Kind::Press) => {
                        if secret_set(KEY, self.key_draft.trim()).is_ok() {
                            self.has_key = true;
                            self.error = None;
                        } else {
                            self.error = Some("chat.error.key");
                        }
                        self.key_draft.clear();
                    }
                    ("forget-key", Kind::Press) => {
                        let _ = secret_delete(KEY);
                        self.has_key = false;
                    }
                    ("prompt", Kind::Change) => self.prompt = v,
                    ("prompt", Kind::Submit) => {
                        self.prompt = v;
                        self.send();
                    }
                    ("send", Kind::Press) => self.send(),
                    ("copy", Kind::Press) => {
                        let last = self.messages.iter().rev().find(|(u, _)| !u);
                        if let Some((_, reply)) = last
                            && clipboard_write(reply).is_err()
                        {
                            self.error = Some("chat.error.copy");
                        }
                    }
                    _ => {}
                }
            }
            Event::HttpHead {
                request, status, ..
            } if Some(request) == self.pending => {
                if !(200..300).contains(&status) {
                    let _ = http_cancel(request);
                    self.finish(Some("chat.error.status"));
                }
            }
            Event::HttpChunk { request, data } if Some(request) == self.pending => {
                if let Some((false, reply)) = self.messages.last_mut() {
                    reply.push_str(&data);
                }
            }
            Event::HttpEnd { request } if Some(request) == self.pending => self.finish(None),
            Event::HttpError { request, reason } if Some(request) == self.pending => {
                self.finish(Some(match reason.as_str() {
                    "timeout" => "chat.error.timeout",
                    "too-large" => "chat.error.too-large",
                    _ => "chat.error.network",
                }));
            }
            _ => {}
        }
    }

    fn render(&self) -> Node {
        let error = self.error.map(|k| text(key(k)).color("error"));
        if !self.has_key {
            let mut body = vec![
                text(key("chat.title")).bold(),
                text(key("chat.need-key")),
                text_input("key", &self.key_draft)
                    .secure()
                    .placeholder(key("chat.key-placeholder")),
                button("save-key", key("chat.save-key")),
            ];
            body.extend(error);
            return column(body);
        }
        // Newest messages first until the budget is spent, then back in order.
        let mut budget = MAX_SHOWN_TOTAL;
        let mut list = Vec::new();
        for (user, t) in self.messages.iter().rev() {
            let t = shown(t);
            if t.len() > budget {
                break;
            }
            budget -= t.len();
            let role = if *user {
                "chat.role.user"
            } else {
                "chat.role.assistant"
            };
            list.push(column(vec![text(key(role)).bold(), text(value(t))]));
        }
        list.reverse();
        let mut actions = vec![button(
            "send",
            key(if self.pending.is_some() {
                "chat.sending"
            } else {
                "chat.send"
            }),
        )];
        let has_reply = self.messages.iter().any(|(u, t)| !u && !t.is_empty());
        if self.clipboard && has_reply && self.pending.is_none() {
            actions.push(button("copy", key("chat.copy")));
        }
        let mut body = vec![
            row(vec![
                text(key("chat.title")).bold(),
                spacer(),
                button("forget-key", key("chat.forget-key")),
            ]),
            scroll(column(list)),
            text_input("prompt", &self.prompt).placeholder(key("chat.prompt-placeholder")),
            row(actions),
        ];
        body.extend(error);
        column(body)
    }
}

export!(Chat);
