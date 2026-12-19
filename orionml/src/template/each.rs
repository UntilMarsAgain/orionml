//! `::each`: repeated template expansion over labelled sections.

use std::collections::HashSet;

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::call::CallArg;
use crate::syntax::scope::{ExpansionEnv, Scope, Value};

use super::args::{self, call_parts};
use super::body;
use super::sections::{self, Section};

pub(super) fn expand_each(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    match build_each(ctx, header.args.as_slice(), &body) {
        Ok(fragments) => fragments,
        Err(message) => args::error_fragments(ctx, message),
    }
}

struct EachParams {
    as_name: String,
    only: Option<Vec<String>>,
    skip: Option<Vec<String>>,
    min: usize,
    max: Option<usize>,
    nonempty: bool,
    check: bool,
    name: String,
    empty_why: String,
}

fn parse_each_params(ctx: &ExpandContext, arguments: &[CallArg]) -> Result<EachParams, String> {
    let mut as_name = "item".to_string();
    let mut only: Option<Vec<String>> = None;
    let mut skip: Option<Vec<String>> = None;
    let mut min = 0usize;
    let mut max: Option<usize> = None;
    let mut required = false;
    let mut nonempty = false;
    let mut check = false;
    let mut name = "each".to_string();
    let mut empty_why = "no sections to iterate".to_string();
    let mut seen = HashSet::new();

    for arg in arguments {
        if !seen.insert(arg.key.as_str()) {
            return Err(format!(
                "`::each` parameter `{}` was specified more than once",
                arg.key
            ));
        }
        match arg.key.as_str() {
            "as" => {
                let Some(value) = args::optional_text(ctx, arg)? else {
                    return Err("`::each` `as=` cannot be empty".to_string());
                };
                if !args::valid_name(&value) {
                    return Err(format!(
                        "`::each` `as=` must be a plain name, got `{value}`"
                    ));
                }
                as_name = value;
            }
            "only" => only = args::optional_text(ctx, arg)?.map(split_list),
            "skip" => skip = args::optional_text(ctx, arg)?.map(split_list),
            "required" => required = args::parse_flag(ctx, arg, false)?,
            "min" | "max" => {
                let value = args::resolve_arg(ctx, arg)?;
                let number = value.trim().parse::<usize>().map_err(|_| {
                    format!(
                        "`::each` `{}=` only accepts a non-negative integer",
                        arg.key
                    )
                })?;
                if arg.key == "min" {
                    min = number;
                } else {
                    max = Some(number);
                }
            }
            "nonempty" => nonempty = args::parse_flag(ctx, arg, false)?,
            "check" => check = args::parse_flag(ctx, arg, false)?,
            "name" => name = args::optional_text(ctx, arg)?.unwrap_or_else(|| "each".to_string()),
            "empty-why" => {
                empty_why = args::optional_text(ctx, arg)?
                    .unwrap_or_else(|| "no sections to iterate".to_string())
            }
            other => {
                return Err(format!("`::each` does not accept parameter `{other}`"));
            }
        }
    }
    if required && min == 0 {
        min = 1;
    }
    if let Some(max) = max {
        if min > max {
            return Err(format!(
                "`::each` `min=` cannot exceed `max=`: {min} > {max}"
            ));
        }
    }
    Ok(EachParams {
        as_name,
        only,
        skip,
        min,
        max,
        nonempty,
        check,
        name,
        empty_why,
    })
}

fn split_list(value: String) -> Vec<String> {
    value
        .split(',')
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

struct Templates {
    default: String,
    typed: Vec<(String, String)>,
    data: String,
}

fn parse_templates(body: &str) -> Result<Templates, String> {
    let parsed = sections::parse(body)?;
    let mut default: Option<String> = None;
    let mut typed: Vec<(String, String)> = Vec::new();
    let mut data: Option<String> = None;
    for Section { label, body } in parsed {
        if data.is_some() {
            return Err("`[__data__]` must be the last section".to_string());
        }
        if label == "__data__" {
            if data.is_some() {
                return Err("`::each` accepts only one `[__data__]` section".to_string());
            }
            data = Some(body);
            continue;
        }
        if label == "__template__" {
            if default.is_some() {
                return Err("`::each` accepts only one default `[__template__]`".to_string());
            }
            default = Some(body);
            continue;
        }
        if let Some(rest) = label.strip_prefix("__template__ ") {
            let kind = rest.trim();
            if kind.is_empty() {
                return Err(format!(
                    "`::each` typed template is missing a type: `[{label}]`"
                ));
            }
            if kind.chars().any(char::is_whitespace) {
                return Err(format!(
                    "`::each` template type must be one word: `[{label}]`"
                ));
            }
            if typed.iter().any(|(seen, _)| seen == kind) {
                return Err(format!(
                    "`::each` typed template `{kind}` was specified more than once"
                ));
            }
            typed.push((kind.to_string(), body));
            continue;
        }
        return Err(format!(
            "`::each` only recognizes `[__template__]`, `[__template__ type]` and `[__data__]`, got `[{label}]`"
        ));
    }
    let default =
        default.ok_or_else(|| "`::each` is missing a default `[__template__]`".to_string())?;
    let data = data.ok_or_else(|| "`::each` is missing `[__data__]`".to_string())?;
    Ok(Templates {
        default,
        typed,
        data,
    })
}

struct Item {
    raw_label: String,
    label: String,
    kind: String,
    body: String,
    template: String,
}

fn split_label(label: &str) -> (&str, &str) {
    let mut parts = label.splitn(2, char::is_whitespace);
    let head = parts.next().unwrap_or(label);
    let rest = parts.next().unwrap_or("").trim_start();
    (head, rest)
}

fn keep_label(label: &str, params: &EachParams) -> bool {
    if let Some(only) = &params.only {
        if !only.iter().any(|item| item == label) {
            return false;
        }
    }
    if let Some(skip) = &params.skip {
        if skip.iter().any(|item| item == label) {
            return false;
        }
    }
    true
}

fn build_each(
    ctx: &ExpandContext,
    arguments: &[CallArg],
    body: &str,
) -> Result<Vec<Fragment>, String> {
    let params = parse_each_params(ctx, arguments)?;
    let templates = parse_templates(body)?;
    if templates.default.trim().is_empty() && !params.check {
        return Err(format!(
            "`::each` `[__template__]` is empty: template content must be indented below it (block `{}`)",
            params.name
        ));
    }

    let (raw_items, data_env) = match body::resolve_source_placeholder(ctx, &templates.data) {
        Some(Ok((source, env))) => {
            let sections = if source.trim().is_empty() {
                Vec::new()
            } else {
                sections::parse(&source)?
            };
            (sections, env)
        }
        Some(Err(message)) => return Err(message),
        None => {
            let sections = if templates.data.trim().is_empty() {
                Vec::new()
            } else {
                sections::parse(&templates.data)?
            };
            (sections, ctx.env.clone())
        }
    };
    let mut items: Vec<Item> = Vec::new();
    for raw in raw_items {
        let raw_label = raw.label.clone();
        let (head, rest) = split_label(&raw.label);
        if let Some((kind, template)) = templates.typed.iter().find(|(kind, _)| kind == head) {
            items.push(Item {
                raw_label: raw_label.clone(),
                label: rest.to_string(),
                kind: kind.clone(),
                body: raw.body,
                template: template.clone(),
            });
        } else {
            items.push(Item {
                raw_label: raw_label.clone(),
                label: raw.label,
                kind: String::new(),
                body: raw.body,
                template: templates.default.clone(),
            });
        }
    }
    items.retain(|item| keep_label(&item.raw_label, &params));

    if items.len() < params.min {
        return Err(params.empty_why);
    }
    if let Some(max) = params.max {
        if items.len() > max {
            return Err(format!(
                "`::each` allows at most {max} sections, got {}",
                items.len()
            ));
        }
    }
    if params.nonempty {
        if let Some(item) = items.iter().find(|item| item.body.trim().is_empty()) {
            return Err(format!(
                "`::each` section `[{}]` is empty: it needs content indented below it",
                item.raw_label
            ));
        }
    }
    if params.check {
        return Ok(Vec::new());
    }
    if let Some(item) = items.iter().find(|item| item.template.trim().is_empty()) {
        let detail = if item.kind.is_empty() {
            "`::each` `[__template__]` is empty: template content must be indented below it"
                .to_string()
        } else {
            format!(
                "`::each` `[__template__ {}]` is empty: template content must be indented below it",
                item.kind
            )
        };
        return Err(detail);
    }
    if items.is_empty() {
        return Ok(Vec::new());
    }

    let count = items.len();
    let mut out = Vec::with_capacity(count);
    for (index, item) in items.into_iter().enumerate() {
        let vars = vec![
            (
                format!("{}.label", params.as_name),
                Value::source(item.label.clone(), data_env.clone()),
            ),
            (
                format!("{}.type", params.as_name),
                Value::text(item.kind.clone()),
            ),
            (
                format!("{}.body", params.as_name),
                Value::source(item.body.clone(), data_env.clone()),
            ),
            (
                format!("{}.empty", params.as_name),
                Value::text(if item.label.trim().is_empty() {
                    "yes"
                } else {
                    ""
                }),
            ),
            (
                format!("{}.body_empty", params.as_name),
                Value::text(if item.body.trim().is_empty() {
                    "yes"
                } else {
                    ""
                }),
            ),
            (
                format!("{}.index", params.as_name),
                Value::text(index.to_string()),
            ),
            (
                format!("{}.count", params.as_name),
                Value::text(count.to_string()),
            ),
            (
                format!("{}.first", params.as_name),
                Value::text(if index == 0 { "yes" } else { "" }),
            ),
            (
                format!("{}.last", params.as_name),
                Value::text(if index + 1 == count { "yes" } else { "" }),
            ),
        ];
        let scope = Scope::child(vars, ctx.env.scope.clone())
            .map_err(|message| format!("`::each`: {message}"))?;
        let env = ExpansionEnv::new(scope, ctx.env.recognize_placeholders);
        out.push(
            Fragment::leaf(Node::UnsegmentedDocument {
                content: item.template,
            })
            .with_env(env),
        );
    }
    Ok(out)
}
