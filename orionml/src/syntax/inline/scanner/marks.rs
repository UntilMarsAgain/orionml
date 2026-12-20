//! Emphasis, mark and math scanning.

use super::super::emphasis::{self, Delimiter, InlineItem};
use super::super::parse_span;
use super::super::util::{find_closing_delimiter, parse_math};
use super::Scanner;
use crate::syntax::ast::{Fragment, Node};

impl Scanner<'_> {
    // ---- math --------------------------------------------------------

    pub(super) fn scan_math(&mut self, rest: &str) {
        if let Some((tex, display, used)) = parse_math(rest) {
            self.push_node(Node::Math { tex, display });
            self.pos += used;
        } else {
            self.push_char('$');
            self.pos += 1;
        }
    }

    // ---- highlight (`==…==`) ----------------------------------------

    pub(super) fn scan_mark(&mut self, rest: &str) {
        let Some(after) = rest.strip_prefix("==") else {
            self.push_char('=');
            self.pos += 1;
            return;
        };
        if after.starts_with('=') {
            self.push_char('=');
            self.pos += 1;
            return;
        }
        if let Some(end) = find_closing_delimiter(after, "==", true) {
            let inner = &after[..end];
            if !inner.is_empty()
                && !inner.starts_with(char::is_whitespace)
                && !inner.ends_with(char::is_whitespace)
            {
                let children = parse_span(inner, self.allow_links, self.scope, self.placeholders);
                self.push_fragment(Fragment::new(Node::Highlight, children));
                self.pos += 2 + end + 2;
                return;
            }
        }
        self.push_char('=');
        self.pos += 1;
    }

    // ---- emphasis (`*`) and strikethrough (`~`) ----------------------

    pub(super) fn scan_delimiter(&mut self, rest: &str, marker: char) {
        let len = rest.bytes().take_while(|&b| b == marker as u8).count();
        let (open, close) = emphasis::scan_flanking(self.text, self.pos, len, marker);
        self.flush_text();
        let delimiter = Delimiter::new(marker, len, open, close);
        if let Some(leftover) = emphasis::push_delimiter(&mut self.items, delimiter) {
            self.items.push(InlineItem::Delim(leftover));
        }
        self.pos += len;
    }

    // ---- underline / subscript (`__` / `_`) --------------------------

    pub(super) fn scan_underscore(&mut self, rest: &str) {
        let previous_underscore =
            self.pos > 0 && self.text.as_bytes().get(self.pos - 1) == Some(&b'_');
        if previous_underscore {
            self.push_char('_');
            self.pos += 1;
            return;
        }

        if let Some(after) = rest.strip_prefix("__") {
            if !after.starts_with('_')
                && let Some(end) = find_closing_delimiter(after, "__", true)
            {
                let inner = &after[..end];
                if !inner.is_empty()
                    && !inner.starts_with(char::is_whitespace)
                    && !inner.ends_with(char::is_whitespace)
                {
                    let children =
                        parse_span(inner, self.allow_links, self.scope, self.placeholders);
                    self.push_fragment(Fragment::new(Node::Underline, children));
                    self.pos += 2 + end + 2;
                    return;
                }
            }
            // A stacked `__` run that does not form an underline is not
            // reconsidered as a subscript at this position either.
            self.push_char('_');
            self.pos += 1;
            return;
        }

        let after = &rest[1..];
        if let Some(end) = find_closing_delimiter(after, "_", true) {
            let inner = &after[..end];
            if !inner.is_empty() && !inner.chars().any(char::is_whitespace) {
                let children = parse_span(inner, self.allow_links, self.scope, self.placeholders);
                self.push_fragment(Fragment::new(Node::Subscript, children));
                self.pos += 1 + end + 1;
                return;
            }
        }
        self.push_char('_');
        self.pos += 1;
    }

    // ---- superscript (`^…^`) -----------------------------------------

    pub(super) fn scan_superscript(&mut self, rest: &str) {
        let previous_caret = self.pos > 0 && self.text.as_bytes().get(self.pos - 1) == Some(&b'^');
        if previous_caret {
            self.push_char('^');
            self.pos += 1;
            return;
        }
        let after = &rest[1..];
        if after.starts_with('^') {
            self.push_char('^');
            self.pos += 1;
            return;
        }
        if let Some(end) = find_closing_delimiter(after, "^", true) {
            let inner = &after[..end];
            if !inner.is_empty() && !inner.chars().any(char::is_whitespace) {
                let children = parse_span(inner, self.allow_links, self.scope, self.placeholders);
                self.push_fragment(Fragment::new(Node::Superscript, children));
                self.pos += 1 + end + 1;
                return;
            }
        }
        self.push_char('^');
        self.pos += 1;
    }
}
