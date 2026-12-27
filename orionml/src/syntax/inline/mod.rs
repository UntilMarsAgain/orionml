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
//! - math is parsed into [`crate::syntax::ast::Node::Math`] nodes carrying the TeX source; the
//!   front-end math library is responsible for typesetting;
//! - `[[…]]` keeps the raw target and the plain-text display; link resolution
//!   and colour are decided when the tree is consumed, not here.
//!
//! The entry point is [`parse_inline`], which turns a block's text content
//! into a fragment tree whose nodes are [`crate::syntax::ast::Node`] variants.

use crate::syntax::ast::Fragment;
use crate::syntax::scope::Scope;

use scanner::Scanner;

pub(crate) use links::parse_definition_tail;

mod emphasis;
mod links;
mod scanner;
#[cfg(test)]
mod test;
mod util;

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
