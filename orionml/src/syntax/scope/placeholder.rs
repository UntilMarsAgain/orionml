//! Placeholder parsing and literal placeholder resolution.

use super::Scope;
use super::value::Value;

/// A parsed placeholder inside `{{...}}`.
pub(crate) struct Placeholder {
    pub(crate) name: String,
    pub(crate) optional: bool,
}

/// Resolves placeholders present in `scope` inside literal/template text,
/// keeping unknown placeholders and `{{@...}}` forms literal. `\\{{` becomes
/// a literal `{{`.
pub(crate) fn resolve_placeholders_literal(text: &str, scope: &Scope) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("\\{{") {
            out.push_str("{{");
            rest = after;
            continue;
        }
        if let Some(after) = rest.strip_prefix("{{") {
            let Some(end) = after.find("}}") else {
                out.push_str("{{");
                rest = after;
                continue;
            };
            let used = 2 + end + 2;
            match parse_placeholder_body(&after[..end]) {
                Ok(placeholder) if !placeholder.name.starts_with('@') => {
                    match scope.resolve_name(&placeholder.name, placeholder.optional) {
                        Ok(value) => out.push_str(&value),
                        Err(_) => out.push_str(&rest[..used]),
                    }
                }
                _ => out.push_str(&rest[..used]),
            }
            rest = &after[end + 2..];
            continue;
        }
        let ch = rest.chars().next().expect("non-empty rest");
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    out
}

/// Parses the inside of a `{{ ... }}` placeholder.
pub(crate) fn parse_placeholder_body(inner: &str) -> Result<Placeholder, String> {
    let raw = inner.trim();
    let (optional, rest) = match raw.strip_prefix('?') {
        Some(rest) => (true, rest.trim()),
        None => (false, raw),
    };
    let rest = match rest.strip_prefix('@') {
        Some(rest) => rest.trim(),
        None => rest,
    };
    if rest.is_empty() {
        return Err("placeholder name cannot be empty".to_string());
    }
    if rest.contains(['{', '}']) {
        return Err("placeholder name cannot contain braces".to_string());
    }
    Ok(Placeholder {
        name: rest.to_string(),
        optional,
    })
}

/// Parses a raw argument value into a [`Value`], recognizing `{{...}}`
/// placeholders unless `placeholders` is false.
pub(crate) fn parse_value(input: &str, placeholders: bool) -> Result<Value, String> {
    if !placeholders {
        return Ok(Value::text(input.to_string()));
    }

    let mut parts: Vec<Value> = Vec::new();
    let mut text = String::new();
    let mut i = 0usize;
    while i < input.len() {
        let rest = &input[i..];
        if rest.starts_with("\\{{") {
            text.push_str("{{");
            i += 3;
            continue;
        }
        if let Some(after) = rest.strip_prefix("{{") {
            let close = after.find("}}").filter(|&end| !after[..end].contains('\n'));
            let Some(end) = close else {
                return Err("placeholder is not closed".to_string());
            };
            if !text.is_empty() {
                parts.push(Value::Text(std::mem::take(&mut text)));
            }
            let placeholder = parse_placeholder_body(&after[..end])?;
            parts.push(Value::Ref {
                name: placeholder.name,
                optional: placeholder.optional,
                scope: None,
            });
            i += 2 + end + 2;
            continue;
        }
        let ch = rest.chars().next().expect("non-empty rest");
        text.push(ch);
        i += ch.len_utf8();
    }
    if !text.is_empty() {
        parts.push(Value::Text(text));
    }
    Ok(match parts.len() {
        0 => Value::text(String::new()),
        1 => parts.pop().expect("one part"),
        _ => Value::Concat(parts),
    })
}
