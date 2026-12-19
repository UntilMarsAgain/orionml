//! Inline syntax parsing for natural blocks.
//!
//! Implements the inline rules of chapter 05 of the reference, with the
//! project's decisions applied:
//!
//! - reference-style links are not implemented;
//! - inline template calls (`::name[args]{body}`) are parsed into
//!   `UnexpandedBlock` nodes with `expected = ExpansionShape::Inline` and
//!   expanded later by the expansion engine;
//! - raw HTML stays disabled: `<…>` only means an angle autolink, otherwise
//!   it is ordinary text;
//! - `{{name}}` / `{{?name}}` placeholders are resolved against the lexical
//!   scope in inline positions; `\{{` is an escaped literal `{{`; code spans
//!   do not recognize placeholders; resolved values are parsed as inline
//!   content once and never rescanned;
//! - math is parsed into [`Node::Math`] nodes carrying the TeX source; the
//!   front-end math library is responsible for typesetting;
//! - `[[…]]` keeps the raw target and the plain-text display; link resolution
//!   and colour are decided when the tree is consumed, not here.
//!
//! The entry point is [`parse_inline`], which turns a block's text content
//! into a fragment tree whose nodes are [`Node`] variants.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::syntax::ast::{BlockKind, ExpansionShape, Fragment, Node};
use crate::syntax::call::InlineCallScan;
use crate::syntax::scope::{parse_placeholder_body, Scope};

use emphasis::{Delimiter, InlineItem};

mod emphasis;
mod links;
#[cfg(test)]
mod test;

/// Parses a block's text content into inline syntax tree fragments using an
/// empty root scope (placeholders are recognized and missing required ones
/// produce error fragments).
pub fn parse_inline(text: &str) -> Vec<Fragment> {
    let scope = Scope::root();
    parse_inline_with_scope(text, &scope, true)
}

/// Parses inline text under `scope`, optionally disabling `{{...}}`
/// placeholder recognition (single-pass inserted values use `false`).
pub(crate) fn parse_inline_with_scope(
    text: &str,
    scope: &Scope,
    placeholders: bool,
) -> Vec<Fragment> {
    parse_span(text, true, scope, placeholders)
}

/// Parses `text` into inline fragments, optionally disabling link
/// recognition (link text may not contain links).
pub(super) fn parse_span(
    text: &str,
    allow_links: bool,
    scope: &Scope,
    placeholders: bool,
) -> Vec<Fragment> {
    parse_span_with_options(text, allow_links, scope, placeholders, true)
}

/// Parses an inserted placeholder value as inline content. Unlike a whole
/// block, the value's trailing spaces are content and are not dropped.
fn parse_span_value(text: &str, allow_links: bool, scope: &Scope) -> Vec<Fragment> {
    parse_span_with_options(text, allow_links, scope, false, false)
}

fn parse_span_with_options(
    text: &str,
    allow_links: bool,
    scope: &Scope,
    placeholders: bool,
    trim_trailing_spaces: bool,
) -> Vec<Fragment> {
    let mut scanner = Scanner::new(text, allow_links, scope, placeholders, trim_trailing_spaces);
    scanner.run();
    scanner.finish()
}

struct Scanner<'a> {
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
    fn new(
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

    fn run(&mut self) {
        let text = self.text;
        while self.pos < text.len() {
            let rest = &text[self.pos..];
            let ch = rest.chars().next().expect("position is in bounds");
            match ch {
                '`' => self.scan_code(rest),
                '\\' => self.scan_backslash(rest),
                '&' => self.scan_entity(rest),
                '<' => {
                    if self.allow_links {
                        if let Some((fragment, used)) = links::try_angle_autolink(rest) {
                            self.push_fragment(fragment);
                            self.pos += used;
                            continue;
                        }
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
                    if self.allow_links {
                        if let Some((fragment, used)) = links::try_bare_url(text, self.pos) {
                            self.push_fragment(fragment);
                            self.pos += used;
                            continue;
                        }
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

    fn finish(mut self) -> Vec<Fragment> {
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
        if rest.starts_with("[[") {
            if let Some((fragment, used)) = scan_wikilink(rest) {
                self.push_fragment(fragment);
                self.pos += used;
                return;
            }
        }
        if self.allow_links {
            if let Some((fragment, used)) =
                links::try_inline_link(rest, self.scope, self.placeholders)
            {
                self.push_fragment(fragment);
                self.pos += used;
                return;
            }
        }
        self.push_char('[');
        self.pos += 1;
    }

    fn scan_bang(&mut self, rest: &str) {
        if rest.starts_with("![") {
            if let Some((fragment, used)) = links::try_image(rest, self.scope, self.placeholders) {
                self.push_fragment(fragment);
                self.pos += used;
                return;
            }
        }
        self.push_char('!');
        self.pos += 1;
    }

    // ---- inline calls ------------------------------------------------

    fn scan_inline_call(&mut self, rest: &str) {
        match crate::syntax::call::scan_inline_call(rest, self.placeholders) {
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
        let result = parse_placeholder_body(raw).and_then(|placeholder| {
            self.scope
                .resolve_name(&placeholder.name, placeholder.optional)
                .map(|value| (placeholder, value))
        });
        match result {
            Ok((_, value)) => {
                if !value.is_empty() {
                    let fragments = parse_span_value(&value, self.allow_links, self.scope);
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
            if !after.starts_with('_') {
                if let Some(end) = find_closing_delimiter(after, "__", true) {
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

/// Scans an inline code span starting at `rest` whose opening backtick run
/// has length `n`. Returns `(content, consumed_bytes)` if a closing run of
/// exactly `n` backticks exists.
pub(super) fn scan_code_span(rest: &str, n: usize) -> Option<(String, usize)> {
    let bytes = rest.as_bytes();
    let mut i = n;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let mut run = 0usize;
            while i + run < bytes.len() && bytes[i + run] == b'`' {
                run += 1;
            }
            if run == n {
                let raw = &rest[n..i];
                let mut content = raw.replace('\n', " ");
                if content.starts_with(' ')
                    && content.ends_with(' ')
                    && content.chars().any(|c| c != ' ')
                {
                    content = content[1..content.len() - 1].to_string();
                }
                return Some((content, i + n));
            }
            i += run;
        } else {
            i += 1;
        }
    }
    None
}

/// Parses an internal wiki link `[[target|display]]` at the start of `rest`.
fn scan_wikilink(rest: &str) -> Option<(Fragment, usize)> {
    let body = rest.strip_prefix("[[")?;
    let end = body.find("]]")?;
    let inner = &body[..end];
    let (target, display) = match inner.split_once('|') {
        Some((target, display)) => (target, display),
        None => (inner, inner),
    };
    if target.is_empty() || display.is_empty() {
        return None;
    }
    let node = Node::WikiLink {
        target: target.to_string(),
    };
    let children = vec![Fragment::leaf(Node::Text {
        content: display.to_string(),
    })];
    Some((Fragment::new(node, children), 2 + end + 2))
}

/// Parses `$…$` or `$$…$$` at the start of `rest`.
fn parse_math(rest: &str) -> Option<(String, bool, usize)> {
    if let Some(body) = rest.strip_prefix("$$") {
        if let Some(end) = find_closing_delimiter(body, "$$", false) {
            let raw = &body[..end];
            let tex = raw.trim();
            if !tex.is_empty() {
                return Some((tex.to_string(), true, 4 + end));
            }
        }
    }

    let body = rest.strip_prefix('$')?;
    let end = find_closing_delimiter(body, "$", false)?;
    let tex = &body[..end];
    if tex.is_empty() || tex.starts_with(char::is_whitespace) || tex.ends_with(char::is_whitespace)
    {
        return None;
    }
    Some((tex.to_string(), false, 2 + end))
}

/// Finds the next unescaped occurrence of `needle` in `haystack`.
///
/// A backslash followed by ASCII punctuation escapes the next character.
/// When `skip_code` is true, code spans are skipped as well: their contents
/// are literal text and cannot close an enclosing inline construct.
fn find_closing_delimiter(haystack: &str, needle: &str, skip_code: bool) -> Option<usize> {
    let mut i = 0usize;
    while i < haystack.len() {
        let rest = &haystack[i..];
        let ch = rest.chars().next()?;
        if ch == '\\' {
            if let Some(next) = rest[1..].chars().next() {
                if next.is_ascii_punctuation() {
                    i += 1 + next.len_utf8();
                    continue;
                }
            }
            i += 1;
            continue;
        }
        if skip_code && ch == '`' {
            let n = rest.bytes().take_while(|&b| b == b'`').count();
            if let Some((_, used)) = scan_code_span(rest, n) {
                i += used;
            } else {
                i += n;
            }
            continue;
        }
        if rest.starts_with(needle) {
            return Some(i);
        }
        i += ch.len_utf8();
    }
    None
}

/// Decodes an HTML entity at the start of `rest` (`&name;`, `&#123;`,
/// `&#x1F600;`) if it is valid.
fn decode_entity(rest: &str) -> Option<(String, usize)> {
    let bytes = rest.as_bytes();
    if bytes.first() != Some(&b'&') {
        return None;
    }

    if bytes.get(1) == Some(&b'#') {
        let (radix, start) = match bytes.get(2) {
            Some(b'x') | Some(b'X') => (16u32, 3usize),
            _ => (10u32, 2usize),
        };
        let mut i = start;
        while i < bytes.len() {
            let byte = bytes[i];
            let is_digit = if radix == 16 {
                byte.is_ascii_hexdigit()
            } else {
                byte.is_ascii_digit()
            };
            if !is_digit {
                break;
            }
            i += 1;
        }
        if i == start || bytes.get(i) != Some(&b';') {
            return None;
        }
        let digits = &rest[start..i];
        let value = u32::from_str_radix(digits, radix).ok()?;
        let ch = char::from_u32(value)?;
        return Some((ch.to_string(), i + 1));
    }

    let mut i = 1usize;
    while i < bytes.len() && bytes[i].is_ascii_alphanumeric() && i < 40 {
        i += 1;
    }
    if i == 1 || bytes.get(i) != Some(&b';') {
        return None;
    }
    let candidate = &rest[..=i];
    let decoded = *named_entities().get(candidate)?;
    Some((decoded.to_string(), i + 1))
}

/// The HTML5 named entities table, restricted to the `&name;` forms.
fn named_entities() -> &'static HashMap<&'static str, &'static str> {
    static NAMED: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    NAMED.get_or_init(|| {
        entities::ENTITIES
            .iter()
            .filter(|entity| entity.entity.ends_with(';'))
            .map(|entity| (entity.entity, entity.characters))
            .collect()
    })
}
