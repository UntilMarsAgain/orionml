//! The inline left-to-right scanner.

use super::emphasis::{self, InlineItem};
use super::links;
use super::util::{decode_entity, scan_code_span};
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::scope::Scope;

mod brackets;
mod marks;
mod placeholders;

pub(super) struct Scanner<'a> {
    pub(super) text: &'a str,
    pub(super) pos: usize,
    pub(super) allow_links: bool,
    pub(super) scope: &'a Scope,
    pub(super) placeholders: bool,
    pub(super) trim_trailing_spaces: bool,
    pub(super) items: Vec<InlineItem>,
    pub(super) text_buf: String,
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

    pub(super) fn push_char(&mut self, ch: char) {
        self.text_buf.push(ch);
    }

    pub(super) fn flush_text(&mut self) {
        if !self.text_buf.is_empty() {
            let content = std::mem::take(&mut self.text_buf);
            self.items
                .push(InlineItem::Node(Fragment::leaf(Node::Text { content })));
        }
    }

    pub(super) fn push_fragment(&mut self, fragment: Fragment) {
        self.flush_text();
        self.items.push(InlineItem::Node(fragment));
    }

    pub(super) fn push_node(&mut self, node: Node) {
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
