//! Extraction and dedenting of call block bodies.

/// Extracts the body from a block call's raw source, removing the header line
/// and the common leading indentation of non-blank body lines.
pub(super) fn extract_body(content: &str) -> String {
    let mut split = content.splitn(2, '\n');
    let _header = split.next().unwrap_or("");
    let Some(rest) = split.next() else {
        return String::new();
    };
    let had_newline = rest.ends_with('\n');
    let rest = rest.strip_suffix('\n').unwrap_or(rest);
    let lines: Vec<&str> = rest.split('\n').collect();
    let min_indent = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| leading_whitespace_bytes(line))
        .min()
        .unwrap_or(0);

    let mut out = String::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        if line.trim().is_empty() {
            continue;
        }
        let indent = leading_whitespace_bytes(line).min(min_indent);
        out.push_str(&line[indent..]);
    }
    if had_newline {
        out.push('\n');
    }
    out
}

fn leading_whitespace_bytes(line: &str) -> usize {
    line.char_indices()
        .find(|(_, ch)| !matches!(ch, ' ' | '\t'))
        .map(|(index, _)| index)
        .unwrap_or(line.len())
}

use std::sync::Arc;

use crate::expand::ExpandContext;
use crate::syntax::scope::{ExpansionEnv, Value, parse_placeholder_body};

/// If `source` is a whole-body source placeholder such as `{{body}}`, returns
/// its text together with the caller environment captured on the value.
pub(super) fn resolve_source_placeholder(
    ctx: &ExpandContext,
    source: &str,
) -> Option<Result<(String, Arc<ExpansionEnv>), String>> {
    let trimmed = source.trim();
    let inner = trimmed.strip_prefix("{{")?.strip_suffix("}}")?;
    let placeholder = parse_placeholder_body(inner).ok()?;
    match ctx.env.scope.lookup(&placeholder.name) {
        Some(Value::Source { content, env }) => Some(Ok((content, env))),
        Some(Value::Ref {
            name,
            optional,
            scope,
        }) => {
            let env = scope
                .map(|scope| ExpansionEnv::new(scope, true))
                .unwrap_or_else(|| Arc::clone(ctx.env));
            Some(
                env.scope
                    .resolve_name(&name, optional)
                    .map(|content| (content, env)),
            )
        }
        Some(value) => Some(
            value
                .resolve(&ctx.env.scope)
                .map(|content| (content, Arc::clone(ctx.env))),
        ),
        None if placeholder.optional => Some(Ok((String::new(), Arc::clone(ctx.env)))),
        None => Some(Err(format!(
            "undefined template variable `{}`",
            placeholder.name
        ))),
    }
}
