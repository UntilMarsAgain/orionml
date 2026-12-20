//! Inline call and placeholder scanning.

use super::super::{parse_span_value, parse_span_with_options};
use super::Scanner;
use crate::syntax::ast::{BlockKind, ExpansionShape, Node};
use crate::syntax::call::{InlineCallScan, scan_inline_call};
use crate::syntax::scope::{Value, parse_placeholder_body};

impl Scanner<'_> {
    // ---- inline calls ------------------------------------------------

    pub(super) fn scan_inline_call(&mut self, rest: &str) {
        match scan_inline_call(rest, self.placeholders) {
            InlineCallScan::NotCall => {
                self.push_char(':');
                self.pos += 1;
            }
            InlineCallScan::Parsed {
                header,
                body,
                consumed,
            } => {
                self.push_node(Node::UnexpandedBlock {
                    kind: BlockKind::Call(header),
                    content: body,
                    expected: ExpansionShape::Inline,
                });
                self.pos += consumed;
            }
            InlineCallScan::Malformed { message, consumed } => {
                self.push_node(Node::Error {
                    message: Some(message),
                    content: rest[..consumed].to_string(),
                });
                self.pos += consumed;
            }
        }
    }

    // ---- placeholders (`{{name}}` / `{{?name}}`) ----------------------

    pub(super) fn scan_placeholder(&mut self, rest: &str) {
        if !self.placeholders || !rest.starts_with("{{") {
            self.push_char('{');
            self.pos += 1;
            return;
        }
        let after = &rest[2..];
        let close = after.find("}}").filter(|&end| !after[..end].contains('\n'));
        let Some(end) = close else {
            let line_end = rest.find('\n').unwrap_or(rest.len());
            self.push_node(Node::Error {
                message: Some("placeholder is not closed".to_string()),
                content: rest[..line_end].to_string(),
            });
            self.pos += line_end;
            return;
        };
        let used = 2 + end + 2;
        let raw = &rest[2..2 + end];
        let placeholder = match parse_placeholder_body(raw) {
            Ok(placeholder) => placeholder,
            Err(message) => {
                self.push_node(Node::Error {
                    message: Some(message),
                    content: rest[..used].to_string(),
                });
                self.pos += used;
                return;
            }
        };
        if let Some(field) = crate::env::RuntimeField::parse(&placeholder.name) {
            self.push_node(Node::Runtime { field });
            self.pos += used;
            return;
        }
        let result =
            if let Some(Value::Source { content, env }) = self.scope.lookup(&placeholder.name) {
                Ok((Some(env), content))
            } else {
                self.scope
                    .resolve_name(&placeholder.name, placeholder.optional)
                    .map(|value| (None, value))
            };
        match result {
            Ok((source_env, value)) => {
                if !value.is_empty() {
                    let fragments = match source_env {
                        Some(env) => parse_span_with_options(
                            &value,
                            self.allow_links,
                            env.scope.as_ref(),
                            env.recognize_placeholders,
                            false,
                        ),
                        None => parse_span_value(&value, self.allow_links, self.scope),
                    };
                    for fragment in fragments {
                        self.push_fragment(fragment);
                    }
                }
            }
            Err(message) => {
                self.push_node(Node::Error {
                    message: Some(message),
                    content: rest[..used].to_string(),
                });
            }
        }
        self.pos += used;
    }
}
