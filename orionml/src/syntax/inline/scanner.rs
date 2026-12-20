//! The inline left-to-right scanner.

use super::emphasis::{self, Delimiter, InlineItem};
use super::links;
use super::util::{
    decode_entity, find_closing_delimiter, parse_math, scan_code_span, scan_wikilink,
};
use super::{parse_span, parse_span_value, parse_span_with_options};
use crate::syntax::ast::{BlockKind, ExpansionShape, Fragment, Node};
use crate::syntax::call::{InlineCallScan, scan_inline_call};
use crate::syntax::scope::{Scope, Value, parse_placeholder_body};

pub(super) struct Scanner<'a> {
    text: &'a str,
    pos: usize,
    allow_links: bool,
    scope: &'a Scope,
    placeholders: bool,
    trim_trailing_spaces: bool,
    items: Vec<InlineItem>,
    text_buf: String,
}

impl<'a> Scanner<'a> {
    pub(super) fn new(
        text: &'a str,
        allow_links: bool,
        scope: &'a Scope,
        placeholders: bool,
        trim_trailing_spaces: bool,
    ) -> Self {
        Self {
            text,
            pos: 0,
            allow_links,
            scope,
            placeholders,
            trim_trailing_spaces,
            items: Vec::new(),
            text_buf: String::new(),
        }
    }

    pub(super) fn run(&mut self) {
        let text = self.text;
        while self.pos < text.len() {
            let rest = &text[self.pos..];
            let ch = rest.chars().next().expect("position is in bounds");
            match ch {
                '`' => self.scan_code(rest),
                '\\' => self.scan_backslash(rest),
                '&' => self.scan_entity(rest),
                '<' => {
                    if self.allow_links
                        && let Some((fragment, used)) = links::try_angle_autolink(rest)
                    {
                        self.push_fragment(fragment);
                        self.pos += used;
                        continue;
                    }
                    self.push_char('<');
                    self.pos += 1;
                }
                '[' => self.scan_bracket(rest),
                '!' => self.scan_bang(rest),
                ':' => self.scan_inline_call(rest),
                '{' => self.scan_placeholder(rest),
                '$' => self.scan_math(rest),
                '=' => self.scan_mark(rest),
                '~' | '*' => self.scan_delimiter(rest, ch),
                '_' => self.scan_underscore(rest),
                '^' => self.scan_superscript(rest),
                '\n' => self.scan_newline(),
                _ => {
                    if self.allow_links
                        && let Some((fragment, used)) = links::try_bare_url(text, self.pos)
                    {
                        self.push_fragment(fragment);
                        self.pos += used;
                        continue;
                    }
                    self.push_char(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
    }

    fn push_char(&mut self, ch: char) {
        self.text_buf.push(ch);
    }

    fn flush_text(&mut self) {
        if !self.text_buf.is_empty() {
            let content = std::mem::take(&mut self.text_buf);
            self.items
                .push(InlineItem::Node(Fragment::leaf(Node::Text { content })));
        }
    }

    fn push_fragment(&mut self, fragment: Fragment) {
        self.flush_text();
        self.items.push(InlineItem::Node(fragment));
    }

    fn push_node(&mut self, node: Node) {
        self.push_fragment(Fragment::leaf(node));
    }

    pub(super) fn finish(mut self) -> Vec<Fragment> {
        // Trailing spaces at the end of the block are dropped just like
        // line-end spaces. Inserted placeholder values keep theirs.
        if self.trim_trailing_spaces {
            while self.text_buf.ends_with(' ') {
                self.text_buf.pop();
            }
        }
        self.flush_text();
        emphasis::finish_items(std::mem::take(&mut self.items))
    }

    // ---- inline code -------------------------------------------------

    fn scan_code(&mut self, rest: &str) {
        let n = rest.bytes().take_while(|&b| b == b'`').count();
        if let Some((content, used)) = scan_code_span(rest, n) {
            self.push_node(Node::Code { content });
            self.pos += used;
        } else {
            for _ in 0..n {
                self.push_char('`');
            }
            self.pos += n;
        }
    }

    // ---- backslash escapes and hard breaks -------------------------

    fn scan_backslash(&mut self, rest: &str) {
        if self.placeholders && rest.starts_with("\\{{") {
            self.text_buf.push_str("{{");
            self.pos += 3;
            return;
        }
        let mut chars = rest.chars();
        chars.next(); // the backslash
        match chars.next() {
            Some('\n') => {
                self.push_node(Node::HardBreak);
                self.pos += 2;
            }
            Some(next) if next.is_ascii_punctuation() => {
                self.push_char(next);
                self.pos += 1 + next.len_utf8();
            }
            _ => {
                self.push_char('\\');
                self.pos += 1;
            }
        }
    }

    // ---- entities ----------------------------------------------------

    fn scan_entity(&mut self, rest: &str) {
        if let Some((decoded, used)) = decode_entity(rest) {
            self.text_buf.push_str(&decoded);
            self.pos += used;
        } else {
            self.push_char('&');
            self.pos += 1;
        }
    }

    // ---- links / images / internal links ----------------------------

    fn scan_bracket(&mut self, rest: &str) {
        // `[[…]]` has priority over an ordinary `[` link.
        if rest.starts_with("[[")
            && let Some((fragment, used)) =
                scan_wikilink(rest, self.placeholders.then_some(self.scope))
        {
            self.push_fragment(fragment);
            self.pos += used;
            return;
        }
        if self.allow_links
            && let Some((fragment, used)) =
                links::try_inline_link(rest, self.scope, self.placeholders)
        {
            self.push_fragment(fragment);
            self.pos += used;
            return;
        }
        self.push_char('[');
        self.pos += 1;
    }

    fn scan_bang(&mut self, rest: &str) {
        if rest.starts_with("![")
            && let Some((fragment, used)) = links::try_image(rest, self.scope, self.placeholders)
        {
            self.push_fragment(fragment);
            self.pos += used;
            return;
        }
        self.push_char('!');
        self.pos += 1;
    }

    // ---- inline calls ------------------------------------------------

    fn scan_inline_call(&mut self, rest: &str) {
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

    fn scan_placeholder(&mut self, rest: &str) {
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

    // ---- math --------------------------------------------------------

    fn scan_math(&mut self, rest: &str) {
        if let Some((tex, display, used)) = parse_math(rest) {
            self.push_node(Node::Math { tex, display });
            self.pos += used;
        } else {
            self.push_char('$');
            self.pos += 1;
        }
    }

    // ---- highlight (`==…==`) ----------------------------------------

    fn scan_mark(&mut self, rest: &str) {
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

    fn scan_delimiter(&mut self, rest: &str, marker: char) {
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

    fn scan_underscore(&mut self, rest: &str) {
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

    fn scan_superscript(&mut self, rest: &str) {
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

    // ---- line breaks -------------------------------------------------

    fn scan_newline(&mut self) {
        let spaces = self
            .text_buf
            .chars()
            .rev()
            .take_while(|&c| c == ' ')
            .count();
        for _ in 0..spaces {
            self.text_buf.pop();
        }
        if spaces >= 2 {
            self.push_node(Node::HardBreak);
        } else {
            self.push_node(Node::SoftBreak);
        }
        self.pos += 1;
    }
}
