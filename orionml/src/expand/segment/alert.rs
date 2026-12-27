//! Markdown blockquote alert (`> [!NOTE]`) first-line classification.

use crate::syntax::call::{CallArg, CallHeader};
use crate::syntax::scope::Value;

/// Canonical callout types and aliases recognized in alert markers. Keep this
/// list in sync with `orionml/stdlib/callout.orionml`; the template owns the
/// presentation metadata (default titles, icons and styles).
const KNOWN_TYPES: &[&str] = &[
    "note",
    "abstract",
    "summary",
    "tldr",
    "info",
    "todo",
    "tip",
    "hint",
    "success",
    "check",
    "done",
    "question",
    "help",
    "faq",
    "warning",
    "attention",
    "caution",
    "important",
    "failure",
    "fail",
    "missing",
    "danger",
    "error",
    "bug",
    "example",
    "quote",
    "cite",
    "seealso",
];

/// Whether `value` names a known callout type or alias.
pub(super) fn is_known_type(value: &str) -> bool {
    let ty = value.to_ascii_lowercase();
    KNOWN_TYPES.contains(&ty.as_str())
}

pub(super) struct AlertHeader {
    pub(super) ty: String,
    pub(super) title: Option<String>,
    pub(super) collapsible: Option<&'static str>,
}

impl AlertHeader {
    pub(super) fn into_call_header(self) -> CallHeader {
        let mut args = vec![CallArg {
            key: "type".to_string(),
            value: Some(Value::text(self.ty)),
        }];
        if let Some(title) = self.title {
            args.push(CallArg {
                key: "title".to_string(),
                value: Some(Value::text(title)),
            });
        }
        if let Some(collapsible) = self.collapsible {
            args.push(CallArg {
                key: "collapsible".to_string(),
                value: Some(Value::text(collapsible)),
            });
        }
        CallHeader {
            name: "callout".to_string(),
            args,
        }
    }
}

/// Parses the first stripped line of a blockquote as an alert marker:
///
/// ```text
/// [!TYPE] optional title
/// [!type]- optional title   (Obsidian collapsed)
/// [!type]+ optional title   (Obsidian expanded)
/// ```
pub(super) fn parse_alert_header(line: &str) -> Option<AlertHeader> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix("[!")?;
    let close = rest.find(']')?;
    let raw_type = &rest[..close];
    if raw_type.is_empty()
        || !raw_type
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
    {
        return None;
    }
    let ty = raw_type.to_ascii_lowercase();
    if !is_known_type(&ty) {
        return None;
    }
    let mut rest = &rest[close + 1..];
    let mut collapsible = None;
    if let Some(marker) = rest.chars().next() {
        match marker {
            '+' => {
                collapsible = Some("on");
                rest = &rest[1..];
            }
            '-' => {
                collapsible = Some("closed");
                rest = &rest[1..];
            }
            _ => {}
        }
    }
    let title = if rest.is_empty() {
        None
    } else {
        if !rest.starts_with(char::is_whitespace) {
            return None;
        }
        let title = rest.trim();
        if title.is_empty() {
            None
        } else {
            Some(title.to_string())
        }
    };
    Some(AlertHeader {
        ty,
        title,
        collapsible,
    })
}
