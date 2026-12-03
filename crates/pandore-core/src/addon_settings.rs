//! Settings an addon declares in its manifest (`[[settings]]`), each with a
//! default, and the values the user chose, docs/specs/MANIFEST.md section 2.
//! The shell draws them; the addon gets every value in a `settings` event.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Number, Value};

/// Most settings one manifest may declare.
pub const MAX_SETTINGS: usize = 32;
/// Longest `text` value, in characters.
pub const MAX_TEXT_CHARS: usize = 1024;

/// Current values by setting id.
pub type SettingValues = BTreeMap<String, Value>;

/// What the user edits. Serialized for the shell with `kind` first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SettingKind {
    Toggle,
    Choice {
        options: Vec<SettingOption>,
    },
    Number {
        min: Number,
        max: Number,
        #[serde(skip_serializing_if = "Option::is_none")]
        step: Option<Number>,
    },
    Text,
    /// An installed font family, picked by the shell from those on the
    /// machine; empty for the shell's own font.
    Font,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SettingOption {
    pub value: String,
    /// Addon string key in the manifest, resolved text for the shell.
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingDecl {
    pub id: String,
    /// Addon string key.
    pub title: String,
    pub kind: SettingKind,
    pub default: Value,
}

impl SettingDecl {
    /// Whether `v` is a value this setting can hold.
    pub fn accepts(&self, v: &Value) -> bool {
        match (&self.kind, v) {
            (SettingKind::Toggle, Value::Bool(_)) => true,
            (SettingKind::Choice { options }, Value::String(s)) => {
                options.iter().any(|o| &o.value == s)
            }
            (SettingKind::Number { min, max, step }, Value::Number(n)) => {
                let (Some(x), Some(lo), Some(hi)) = (n.as_f64(), min.as_f64(), max.as_f64()) else {
                    return false;
                };
                let on_step = step.as_ref().and_then(Number::as_f64).is_none_or(|s| {
                    let k = (x - lo) / s;
                    (k - k.round()).abs() < 1e-9
                });
                x >= lo && x <= hi && on_step
            }
            (SettingKind::Text | SettingKind::Font, Value::String(s)) => {
                s.chars().count() <= MAX_TEXT_CHARS
            }
            _ => false,
        }
    }
}

/// Lowercase letters, digits and `-`, 1 to 64 characters.
pub fn is_valid_setting_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The value of every declared setting: the stored one while the setting
/// still accepts it, the default otherwise. Unknown stored ids are dropped.
pub fn effective(decls: &[SettingDecl], stored: &SettingValues) -> SettingValues {
    decls
        .iter()
        .map(|d| {
            let v = stored
                .get(&d.id)
                .filter(|v| d.accepts(v))
                .unwrap_or(&d.default);
            (d.id.clone(), v.clone())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn number(min: i64, max: i64, step: Option<f64>) -> SettingDecl {
        SettingDecl {
            id: "n".into(),
            title: "t".into(),
            kind: SettingKind::Number {
                min: min.into(),
                max: max.into(),
                step: step.and_then(Number::from_f64),
            },
            default: json!(min),
        }
    }

    #[test]
    fn values_are_checked_against_the_kind() {
        let n = number(1, 10, Some(0.5));
        assert!(n.accepts(&json!(1)) && n.accepts(&json!(2.5)) && n.accepts(&json!(10)));
        assert!(!n.accepts(&json!(0)) && !n.accepts(&json!(2.2)) && !n.accepts(&json!("2")));
        let toggle = SettingDecl {
            kind: SettingKind::Toggle,
            default: json!(true),
            ..n.clone()
        };
        assert!(toggle.accepts(&json!(false)) && !toggle.accepts(&json!(1)));
        let choice = SettingDecl {
            kind: SettingKind::Choice {
                options: vec![SettingOption {
                    value: "a".into(),
                    title: "k".into(),
                }],
            },
            default: json!("a"),
            ..n.clone()
        };
        assert!(choice.accepts(&json!("a")) && !choice.accepts(&json!("b")));
        let text = SettingDecl {
            kind: SettingKind::Text,
            default: json!(""),
            ..n
        };
        assert!(text.accepts(&json!("x")));
        assert!(!text.accepts(&json!("x".repeat(MAX_TEXT_CHARS + 1))));
        let font = SettingDecl {
            kind: SettingKind::Font,
            ..text
        };
        assert!(font.accepts(&json!("Menlo")) && !font.accepts(&json!(12)));
    }

    #[test]
    fn stored_values_fall_back_to_the_default() {
        let n = number(1, 10, None);
        let stored = BTreeMap::from([
            ("n".to_string(), json!(42)),
            ("gone".to_string(), json!(true)),
        ]);
        assert_eq!(
            effective(std::slice::from_ref(&n), &stored),
            BTreeMap::from([("n".into(), json!(1))])
        );
        let stored = BTreeMap::from([("n".to_string(), json!(7))]);
        assert_eq!(effective(&[n], &stored)["n"], json!(7));
    }

    #[test]
    fn setting_ids() {
        assert!(is_valid_setting_id("refresh-interval2"));
        assert!(
            !is_valid_setting_id("") && !is_valid_setting_id("A") && !is_valid_setting_id("a.b")
        );
    }
}
