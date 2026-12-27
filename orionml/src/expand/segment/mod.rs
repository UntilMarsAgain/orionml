//! Document segmentation and Markdown block parsing.
//!
//! The parser turns block-level source text into a sequence of [`Fragment`]s:
//!
//! - call blocks (`::name ...:` with an indented body) are dispatched to the
//!   expansion engine as [`Node::UnexpandedBlock`] with [`BlockKind::Call`];
//! - paragraphs are emitted as natural blocks and expanded by the natural
//!   block expander into inline trees;
//! - Markdown block constructs (headings, fenced code, blockquotes, lists,
//!   horizontal rules and pipe tables) are classified here, recursively
//!   parsing container contents while preserving the current lexical scope
//!   and placeholder-recognition mode. A blockquote whose first line is an
//!   alert marker (`> [!NOTE]`) is lowered to a structured `callout`
//!   template invocation instead of a `BlockQuote` node.
//!
//! Containers are parsed synchronously into nested fragments: call blocks and
//! paragraphs inside a blockquote or list item stay inside that container, and
//! are queued for expansion together with the rest of their sibling nodes.

use crate::syntax::ast::{BlockKind, ExpansionShape, Fragment, Node};
use crate::syntax::call::{CallHeader, parse_header_with_placeholders};
use crate::syntax::inline::parse_inline_with_scope;
use crate::syntax::scope::Scope;

use list::parse_list_marker;
use markdown::{
    FenceOpen, is_fence_close, is_hr, parse_fence_open, parse_heading, strip_quote_marker,
};
use util::{
    Line, indent_width, interrupts_paragraph, join_lines, split_lines, starts_block_like,
    strip_columns,
};

mod admonition;
mod alert;
mod footnote;
mod link_def;
mod list;
mod markdown;
mod table;
#[cfg(test)]
mod test;
mod util;

/// Whether the given source lines currently end with an open paragraph
/// (the only place where Markdown lazy continuation lines are allowed).
pub(super) fn lines_end_with_open_paragraph(
    lines: &[(String, bool)],
    placeholders: bool,
    scope: &Scope,
) -> bool {
    if lines.last().is_none_or(|(text, _)| text.trim().is_empty()) {
        return false;
    }
    let source = join_lines(lines);
    let fragments = parse_blocks(&source, placeholders, scope);
    fragments.last().is_some_and(fragment_ends_with_paragraph)
}

fn fragment_ends_with_paragraph(fragment: &Fragment) -> bool {
    match &fragment.node {
        Node::UnexpandedBlock {
            kind: BlockKind::Natural,
            ..
        } => true,
        Node::BlockQuote | Node::List { .. } | Node::ListItem { .. } => fragment
            .children
            .last()
            .is_some_and(fragment_ends_with_paragraph),
        _ => false,
    }
}

/// Parses block-level source text into block fragments.
pub(super) fn parse_blocks(content: &str, placeholders: bool, scope: &Scope) -> Vec<Fragment> {
    let lines = split_lines(content);
    let parser = Parser {
        content,
        lines: &lines,
        placeholders,
        scope,
    };
    parser.parse()
}

/// Compatibility helper for the segmentation tests: returns the top-level
/// payloads produced for a document using an empty root scope.
#[cfg(test)]
pub(super) fn segment(content: &str) -> Vec<Node> {
    let scope = Scope::root();
    parse_blocks(content, true, &scope)
        .into_iter()
        .map(|fragment| fragment.node)
        .collect()
}

pub(super) struct Parser<'a, 's> {
    content: &'a str,
    lines: &'a [Line<'a>],
    placeholders: bool,
    scope: &'s Scope,
}

impl Parser<'_, '_> {
    fn parse(&self) -> Vec<Fragment> {
        let mut out = Vec::new();
        let mut i = 0usize;

        while i < self.lines.len() {
            if self.lines[i].text.trim().is_empty() {
                i += 1;
                continue;
            }

            if let Some(header) =
                parse_header_with_placeholders(self.lines[i].text, self.placeholders)
            {
                let (fragment, next) = self.collect_call(i, header);
                out.push(fragment);
                i = next;
                continue;
            }

            if let Some((level, title)) = parse_heading(self.lines[i].text) {
                let children = parse_inline_with_scope(&title, self.scope, self.placeholders);
                out.push(Fragment::new(Node::Heading { level }, children));
                i += 1;
                continue;
            }

            if let Some(open) = parse_fence_open(self.lines[i].text) {
                let (fragment, next) = self.collect_fence(i, open);
                out.push(fragment);
                i = next;
                continue;
            }

            if is_hr(self.lines[i].text) {
                out.push(Fragment::leaf(Node::HorizontalRule));
                i += 1;
                continue;
            }

            if strip_quote_marker(self.lines[i].text).is_some() {
                let (fragment, next) = self.collect_quote(i);
                out.push(fragment);
                i = next;
                continue;
            }

            if parse_list_marker(self.lines[i].text).is_some() {
                let (fragment, next) = list::parse_list(self, i);
                out.push(fragment);
                i = next;
                continue;
            }

            if let Some((fragment, next)) = footnote::parse_footnote_definition(self, i) {
                out.push(fragment);
                i = next;
                continue;
            }

            if let Some((fragment, next)) = link_def::parse_link_definition(self, i) {
                out.push(fragment);
                i = next;
                continue;
            }

            if let Some((fragment, next)) = admonition::parse_admonition(self, i) {
                out.push(fragment);
                i = next;
                continue;
            }

            if let Some((fragment, next)) = table::parse_table(self, i) {
                out.push(fragment);
                i = next;
                continue;
            }

            let start = i;
            let mut j = i + 1;
            while j < self.lines.len() {
                let text = self.lines[j].text;
                if text.trim().is_empty() {
                    break;
                }
                if interrupts_paragraph(text, self.placeholders) {
                    break;
                }
                j += 1;
            }
            let content = &self.content[self.lines[start].start..self.lines[j - 1].end()];
            out.push(Fragment::leaf(Node::UnexpandedBlock {
                kind: BlockKind::Natural,
                content: content.to_string(),
                expected: ExpansionShape::Block,
            }));
            i = j;
        }

        out
    }

    fn collect_call(&self, start: usize, header: CallHeader) -> (Fragment, usize) {
        let base = indent_width(self.lines[start].text);
        let mut end = self.lines[start].end();
        let mut j = start + 1;
        while j < self.lines.len() {
            let line = &self.lines[j];
            if line.text.trim().is_empty() {
                j += 1;
                continue;
            }
            if indent_width(line.text) > base {
                end = line.end();
                j += 1;
                continue;
            }
            break;
        }

        let content = self.content[self.lines[start].start..end].to_string();
        (
            Fragment::leaf(Node::UnexpandedBlock {
                kind: BlockKind::Call(header),
                content,
                expected: ExpansionShape::Block,
            }),
            j,
        )
    }

    fn collect_fence(&self, start: usize, open: FenceOpen) -> (Fragment, usize) {
        let mut body = String::new();
        let mut j = start + 1;
        while j < self.lines.len() {
            if is_fence_close(self.lines[j].text, open.marker, open.len) {
                j += 1;
                break;
            }
            let stripped = strip_columns(self.lines[j].text, open.indent_cols);
            body.push_str(stripped);
            if self.lines[j].has_newline() {
                body.push('\n');
            }
            j += 1;
        }

        let language = open
            .info
            .split_whitespace()
            .next()
            .filter(|word| !word.is_empty())
            .map(str::to_string);
        (
            Fragment::leaf(Node::CodeBlock {
                language,
                content: body,
            }),
            j,
        )
    }

    fn collect_quote(&self, start: usize) -> (Fragment, usize) {
        let mut inner: Vec<(String, bool)> = Vec::new();
        let mut j = start;
        while j < self.lines.len() {
            let line = &self.lines[j];
            if let Some(stripped) = strip_quote_marker(line.text) {
                inner.push((stripped, line.has_newline()));
                j += 1;
                continue;
            }
            if line.text.trim().is_empty() {
                break;
            }
            // Lazy continuation: a non-blank line that does not start a new
            // block may continue the quote's open paragraph.
            if j > start
                && !starts_block_like(line.text, self.placeholders)
                && lines_end_with_open_paragraph(&inner, self.placeholders, self.scope)
            {
                inner.push((line.text.to_string(), line.has_newline()));
                j += 1;
                continue;
            }
            break;
        }

        if let Some(alert) = inner
            .first()
            .and_then(|(line, _)| alert::parse_alert_header(line))
        {
            let body = join_lines(&inner[1..]);
            let source = self.content[self.lines[start].start..self.lines[j - 1].end()].to_string();
            let fragment = Fragment::leaf(Node::UnexpandedBlock {
                kind: BlockKind::Invocation {
                    header: alert.into_call_header(),
                    body,
                },
                content: source,
                expected: ExpansionShape::Block,
            });
            return (fragment, j);
        }

        let source = join_lines(&inner);
        let children = parse_blocks(&source, self.placeholders, self.scope);
        (Fragment::new(Node::BlockQuote, children), j)
    }
}
