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
        kind,
        content,
        expected,
    } = node
    else {
        return None;
    };
    let header = kind.call_header()?;
    let body = match kind {
        BlockKind::Invocation { body, .. } => body.clone(),
        _ if *expected == ExpansionShape::Inline => content.clone(),
        _ => super::body::extract_body(content),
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

/// Rejects any parameter passed to a block that accepts none.
pub(super) fn reject_args(header: &CallHeader, name: &str) -> Result<(), String> {
    let args = unique_args(header)?;
    if let Some(arg) = args.first() {
        return Err(format!(
            "`::{name}` does not accept parameters (got `{}`)",
            arg.key
        ));
    }
    Ok(())
}

/// Validates that all arguments are unique and in `allowed`.
pub(super) fn validate_args<'a>(
    header: &'a CallHeader,
    name: &str,
    allowed: &[&str],
) -> Result<Vec<&'a CallArg>, String> {
    let args = unique_args(header)?;
    for arg in &args {
        if !allowed.contains(&arg.key.as_str()) {
            return Err(format!(
                "`::{name}` does not accept parameter `{}`",
                arg.key
            ));
        }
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

/// Turns a usage error into a structured block diagnostic fragment.
pub(super) fn error_fragments(ctx: &ExpandContext, message: impl Into<String>) -> Vec<Fragment> {
    error_fragments_echo(ctx, message, None)
}

/// Like [`error_fragments`], with an optional echoed body.
pub(super) fn error_fragments_echo(
    ctx: &ExpandContext,
    message: impl Into<String>,
    content: Option<&str>,
) -> Vec<Fragment> {
    vec![crate::template::call_diagnostic(
        ctx,
        crate::syntax::ast::DiagnosticKind::Misused,
        message,
        content.map(str::to_string),
    )]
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
