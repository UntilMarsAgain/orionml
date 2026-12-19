//! Shared helpers for reading and resolving meta-template arguments.

use std::collections::HashSet;

use crate::expand::ExpandContext;
use crate::syntax::ast::{BlockKind, ExpansionShape, Fragment, Node};
use crate::syntax::call::{CallArg, CallHeader};

/// Returns the call header and body source for the node being expanded.
pub(super) fn call_parts<'a>(
    ctx: &'a ExpandContext<'_>,
) -> Option<(&'a CallHeader, String, ExpansionShape)> {
    let node = ctx.arena.get(ctx.id)?.get();
    let Node::UnexpandedBlock {
        kind: BlockKind::Call(header),
        content,
        expected,
    } = node
    else {
        return None;
    };
    let body = if *expected == ExpansionShape::Inline {
        content.clone()
    } else {
        super::body::extract_body(content)
    };
    Some((header, body, *expected))
}

/// Rejects duplicate argument names and returns all arguments in source order.
pub(super) fn unique_args(header: &CallHeader) -> Result<Vec<&CallArg>, String> {
    let mut seen = HashSet::new();
    let mut args = Vec::with_capacity(header.args.len());
    for arg in &header.args {
        if arg.key.is_empty() {
            return Err("parameter name cannot be empty".to_string());
        }
        if !seen.insert(arg.key.as_str()) {
            return Err(format!(
                "parameter `{}` was specified more than once",
                arg.key
            ));
        }
        args.push(arg);
    }
    Ok(args)
}

/// Resolves an argument value. Bare flags resolve to `"on"`.
pub(super) fn resolve_arg(ctx: &ExpandContext, arg: &CallArg) -> Result<String, String> {
    match &arg.value {
        None => Ok("on".to_string()),
        Some(value) => value.resolve(&ctx.env.scope),
    }
}

/// Parses a boolean-ish argument value. Bare flags are true.
pub(super) fn parse_flag(
    ctx: &ExpandContext,
    arg: &CallArg,
    default_when_empty: bool,
) -> Result<bool, String> {
    let Some(value) = &arg.value else {
        return Ok(true);
    };
    let text = value.resolve(&ctx.env.scope)?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(default_when_empty);
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" | "1" => Ok(true),
        "off" | "false" | "no" | "0" => Ok(false),
        other => Err(format!(
            "`{}` only accepts on / off, got `{other}`",
            arg.key
        )),
    }
}

/// Resolves an argument to a trimmed optional string (empty means absent).
pub(super) fn optional_text(ctx: &ExpandContext, arg: &CallArg) -> Result<Option<String>, String> {
    let text = match &arg.value {
        None => "on".to_string(),
        Some(value) => value.resolve(&ctx.env.scope)?,
    };
    let trimmed = text.trim();
    Ok((!trimmed.is_empty()).then(|| trimmed.to_string()))
}

/// Turns the first syntax error or placeholder error into an error fragment.
pub(super) fn error_fragments(message: impl Into<String>) -> Vec<Fragment> {
    vec![Fragment::leaf(Node::Error {
        message: Some(message.into()),
        content: String::new(),
    })]
}

/// Validates a data-variable prefix such as `as=item`.
pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control() || matches!(ch, '.' | '@' | '{' | '}'))
}

/// Returns the first named argument.
pub(super) fn named_arg<'a>(header: &'a CallHeader, key: &str) -> Option<&'a CallArg> {
    header.args.iter().find(|arg| arg.key == key)
}

/// Resolves an optional named argument to trimmed text.
pub(super) fn named_text(
    ctx: &ExpandContext,
    header: &CallHeader,
    key: &str,
) -> Result<Option<String>, String> {
    match named_arg(header, key) {
        Some(arg) => optional_text(ctx, arg),
        None => Ok(None),
    }
}

/// Resolves a boolean named argument (absent is false).
pub(super) fn named_flag(
    ctx: &ExpandContext,
    header: &CallHeader,
    key: &str,
    default_when_empty: bool,
) -> Result<bool, String> {
    match named_arg(header, key) {
        Some(arg) => parse_flag(ctx, arg, default_when_empty),
        None => Ok(default_when_empty),
    }
}
