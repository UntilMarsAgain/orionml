//! Natural block expander: parses a natural block's text content into a
//! paragraph whose children are the inline syntax tree, resolving
//! `{{name}}` / `{{?name}}` placeholders against its captured scope.

use crate::syntax::ast::{Fragment, Node};
use crate::syntax::inline::parse_inline_with_scope;
use crate::syntax::scope::{ExpansionEnv, Value, parse_placeholder_body};

use super::super::ExpandContext;

/// Natural block expander: expands a natural block one level into a
/// [`Node::Paragraph`] whose children are the parsed inline nodes, or a
/// block splice when the whole block is a single placeholder.
pub(crate) fn expand_natural(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some(Node::UnexpandedBlock { content, .. }) = ctx.arena.get(ctx.id).map(|n| n.get()) else {
        return Vec::new();
    };

    let text = paragraph_text(content);
    if ctx.env.recognize_placeholders
        && let Some(produced) = expand_sole_placeholder(ctx, &text)
    {
        return produced;
    }

    let children = parse_inline_with_scope(&text, &ctx.env.scope, ctx.env.recognize_placeholders);
    vec![Fragment::new(Node::Paragraph, children)]
}

/// Handles a natural block whose entire content is one placeholder: its
/// value is treated as block source (so `body`-like values can inject
/// multiple paragraphs), with further placeholder recognition disabled.
fn expand_sole_placeholder(ctx: &ExpandContext, text: &str) -> Option<Vec<Fragment>> {
    let trimmed = text.trim();
    let inner = trimmed.strip_prefix("{{")?.strip_suffix("}}")?;
    let placeholder = parse_placeholder_body(inner).ok()?;

    if let Some(field) = crate::env::RuntimeField::parse(&placeholder.name) {
        return Some(vec![Fragment::new(
            Node::Paragraph,
            vec![Fragment::leaf(Node::Runtime { field })],
        )]);
    }

    if let Some(Value::Source { content, env }) = ctx.env.scope.lookup(&placeholder.name) {
        if content.is_empty() {
            return Some(Vec::new());
        }
        return Some(vec![
            Fragment::leaf(Node::UnsegmentedDocument { content }).with_env(env),
        ]);
    }

    match ctx
        .env
        .scope
        .resolve_name(&placeholder.name, placeholder.optional)
    {
        Ok(value) if value.is_empty() => Some(Vec::new()),
        Ok(value) => {
            let env = ExpansionEnv::new(ctx.env.scope.clone(), false);
            Some(vec![
                Fragment::leaf(Node::UnsegmentedDocument { content: value }).with_env(env),
            ])
        }
        Err(message) => Some(vec![Fragment::leaf(Node::Error {
            message: Some(message),
            content: trimmed.to_string(),
        })]),
    }
}

/// Normalizes a natural block's raw content into paragraph text: strips each
/// line's leading indentation and the block's trailing line terminator.
fn paragraph_text(content: &str) -> String {
    let content = content.strip_suffix('\n').unwrap_or(content);
    content
        .split('\n')
        .map(|line| line.trim_start_matches(&[' ', '\t'][..]))
        .collect::<Vec<_>>()
        .join("\n")
}
