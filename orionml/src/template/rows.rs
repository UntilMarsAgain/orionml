//! `::rows`: repeated template expansion over pipe-split rows.

use std::collections::HashSet;

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::call::CallArg;
use crate::syntax::scope::{ExpansionEnv, Scope, Value};

use super::args::{self, call_parts};
use super::body;
use super::sections;

pub(super) fn expand_rows(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    match build_rows(ctx, header.args.as_slice(), &body) {
        Ok(fragments) => fragments,
        Err(message) => args::error_fragments(ctx, message),
    }
}

fn build_rows(
    ctx: &ExpandContext,
    arguments: &[CallArg],
    body: &str,
) -> Result<Vec<Fragment>, String> {
    let mut as_name = "row".to_string();
    let mut max: Option<usize> = None;
    let mut seen = HashSet::new();
    for arg in arguments {
        if !seen.insert(arg.key.as_str()) {
            return Err(format!(
                "`::rows` parameter `{}` was specified more than once",
                arg.key
            ));
        }
        match arg.key.as_str() {
            "as" => {
                let Some(value) = args::optional_text(ctx, arg)? else {
                    return Err("`::rows` `as=` cannot be empty".to_string());
                };
                if !args::valid_name(&value) {
                    return Err(format!(
                        "`::rows` `as=` must be a plain name, got `{value}`"
                    ));
                }
                as_name = value;
            }
            "max" => {
                let value = args::resolve_arg(ctx, arg)?;
                let number = value
                    .trim()
                    .parse::<usize>()
                    .ok()
                    .filter(|number| *number > 0)
                    .ok_or_else(|| "`::rows` `max=` only accepts a positive integer".to_string())?;
                max = Some(number);
            }
            other => return Err(format!("`::rows` does not accept parameter `{other}`")),
        }
    }

    let parsed = sections::parse(body)?;
    let labels: Vec<&str> = parsed
        .iter()
        .map(|section| section.label.as_str())
        .collect();
    if labels.as_slice() != ["__template__", "__data__"] {
        return Err(format!(
            "`::rows` only accepts `[__template__]` and `[__data__]` in that order, got {labels:?}"
        ));
    }
    let template = parsed[0].body.clone();
    if template.trim().is_empty() {
        return Err(
            "`::rows` `[__template__]` is empty: template content must be indented below it"
                .to_string(),
        );
    }
    let (data, data_env) = match body::resolve_source_placeholder(ctx, &parsed[1].body) {
        Some(Ok((source, env))) => (source, env),
        Some(Err(message)) => return Err(message),
        None => (parsed[1].body.clone(), ctx.env.clone()),
    };
    let rows: Vec<Vec<String>> = data
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| split_cells(line, max))
        .collect();
    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let count = rows.len();
    let mut out = Vec::with_capacity(count);
    for (index, cells) in rows.into_iter().enumerate() {
        let mut vars = Vec::with_capacity(cells.len() + 5);
        for (cell_index, cell) in cells.iter().enumerate() {
            vars.push((
                format!("{}.{cell_index}", as_name),
                Value::source(cell.clone(), data_env.clone()),
            ));
        }
        vars.push((
            format!("{}.count", as_name),
            Value::text(cells.len().to_string()),
        ));
        vars.push((format!("{}.index", as_name), Value::text(index.to_string())));
        vars.push((
            format!("{}.first", as_name),
            Value::text(if index == 0 { "yes" } else { "" }),
        ));
        vars.push((
            format!("{}.last", as_name),
            Value::text(if index + 1 == count { "yes" } else { "" }),
        ));
        let scope = Scope::child(vars, ctx.env.scope.clone())
            .map_err(|message| format!("`::rows`: {message}"))?;
        let env = ExpansionEnv::new(scope, ctx.env.recognize_placeholders);
        out.push(
            Fragment::leaf(Node::UnsegmentedDocument {
                content: template.clone(),
            })
            .with_env(env),
        );
    }
    Ok(out)
}

pub(super) fn split_cells(line: &str, max: Option<usize>) -> Vec<String> {
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut split_count = 0usize;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                if chars.peek() == Some(&'|') {
                    current.push('|');
                    chars.next();
                } else {
                    current.push('\\');
                }
            }
            '|' if max.is_none_or(|max| split_count + 1 < max) => {
                cells.push(current.trim().to_string());
                current.clear();
                split_count += 1;
            }
            _ => current.push(ch),
        }
    }
    cells.push(current.trim().to_string());
    cells
}
