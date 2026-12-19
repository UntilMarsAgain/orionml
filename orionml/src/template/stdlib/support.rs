//! Shared helpers for built-in standard templates.

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::call::CallHeader;
use crate::syntax::inline::parse_inline_with_scope;

use super::super::args;

pub(super) fn error(message: impl Into<String>) -> Vec<Fragment> {
    args::error_fragments(message)
}

pub(super) fn text(content: impl Into<String>) -> Fragment {
    Fragment::leaf(Node::Text {
        content: content.into(),
    })
}

pub(super) fn body_doc(body: &str) -> Fragment {
    Fragment::leaf(Node::UnsegmentedDocument {
        content: body.to_string(),
    })
}

pub(super) fn inline_children(ctx: &ExpandContext, text: &str) -> Vec<Fragment> {
    parse_inline_with_scope(text, &ctx.env.scope, false)
}

pub(super) fn element(
    tag: &str,
    attrs: Vec<(&str, String)>,
    inline: bool,
    children: Vec<Fragment>,
) -> Fragment {
    Fragment::new(
        Node::Element {
            tag: tag.to_string(),
            attrs: attrs
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
            inline,
        },
        children,
    )
}

pub(super) fn class_with(base: &str, extra: Option<&str>) -> String {
    match extra.filter(|value| !value.trim().is_empty()) {
        Some(extra) => format!("{base} {extra}"),
        None => base.to_string(),
    }
}

pub(super) fn check_args(header: &CallHeader, allowed: &[&str]) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for arg in &header.args {
        if !allowed.contains(&arg.key.as_str()) {
            return Err(format!(
                "parameter `{}` is not accepted here (allowed: {})",
                arg.key,
                allowed.join(" / ")
            ));
        }
        if !seen.insert(arg.key.as_str()) {
            return Err(format!(
                "parameter `{}` was specified more than once",
                arg.key
            ));
        }
    }
    Ok(())
}

pub(super) fn style_decl(declarations: &[String]) -> Option<String> {
    (!declarations.is_empty()).then(|| declarations.join(" "))
}
