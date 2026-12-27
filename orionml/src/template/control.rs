//! `::if`: conditional branch meta-template.

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::call::{self, CallArg};
use crate::syntax::scope::Value;

use super::args::{self, call_parts};
use super::sections::{self, Section};

pub(super) fn expand_if(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    match build_if(ctx, header.args.as_slice(), &body) {
        Ok(fragments) => fragments,
        Err(message) => args::error_fragments(ctx, message),
    }
}

#[derive(Clone)]
struct Condition {
    key: String,
    operand: CallArg,
    value_arg: Option<CallArg>,
    negate: bool,
}

fn parse_condition(ctx: &ExpandContext, arguments: &[CallArg]) -> Result<Condition, String> {
    let mut condition: Option<(&CallArg, &str)> = None;
    let mut value_arg: Option<&CallArg> = None;
    let mut negate = false;
    let mut saw_negate = false;

    for arg in arguments {
        if arg.key == "condition-not" {
            if saw_negate {
                return Err(
                    "`::if` parameter `condition-not` was specified more than once".to_string(),
                );
            }
            saw_negate = true;
            negate = args::parse_flag(ctx, arg, false)?;
        } else if arg.key == "value" {
            if value_arg.is_some() {
                return Err("`::if` parameter `value` was specified more than once".to_string());
            }
            value_arg = Some(arg);
        } else if arg.key.starts_with("condition-") {
            if condition.is_some() {
                return Err("`::if` accepts only one `condition-*` parameter".to_string());
            }
            condition = Some((arg, arg.key.as_str()));
        } else {
            return Err(format!(
                "`::if` does not accept parameter `{}`; use a `condition-*` parameter",
                arg.key
            ));
        }
    }

    let Some((condition_arg, condition_key)) = condition else {
        return Err(
            "`::if` is missing a condition: use a `condition-exist=...` style parameter"
                .to_string(),
        );
    };

    let needs_value = matches!(
        condition_key,
        "condition-equals" | "condition-prefix" | "condition-local-equals"
    );
    if needs_value && value_arg.is_none() {
        return Err(format!("`{condition_key}` also needs a `value=` parameter"));
    }
    if !needs_value && value_arg.is_some() {
        return Err(
            "`value=` is only used with `condition-equals`, `condition-prefix` and `condition-local-equals`"
                .to_string(),
        );
    }

    Ok(Condition {
        key: condition_key.to_string(),
        operand: condition_arg.clone(),
        value_arg: value_arg.cloned(),
        negate,
    })
}

fn evaluate_condition(ctx: &ExpandContext, condition: &Condition) -> Result<bool, String> {
    let result = evaluate_raw(
        ctx,
        &condition.key,
        &condition.operand,
        condition.value_arg.as_ref(),
    )?;
    Ok(if condition.negate { !result } else { result })
}

struct IfBranches {
    then_body: String,
    elseifs: Vec<(Condition, String)>,
    else_body: Option<String>,
}

fn parse_branches(ctx: &ExpandContext, body: &str) -> Result<IfBranches, String> {
    let sections = sections::parse(body)?;
    let mut then_body: Option<String> = None;
    let mut else_body: Option<String> = None;
    let mut elseifs: Vec<(Condition, String)> = Vec::new();
    let mut saw_then = false;
    let mut saw_else = false;

    for Section { label, body } in sections {
        if saw_else {
            return Err(format!(
                "`::if` has section `[{label}]` after `[else]`; `[else]` must be last"
            ));
        }
        if label == "then" {
            if saw_then {
                return Err("`::if` has more than one `[then]` section".to_string());
            }
            if !saw_then && !elseifs.is_empty() {
                return Err("`::if` `[then]` must come first".to_string());
            }
            saw_then = true;
            then_body = Some(body);
            continue;
        }
        if label == "else" {
            if !saw_then {
                return Err("`::if` `[else]` must come after `[then]`".to_string());
            }
            if else_body.is_some() {
                return Err("`::if` has more than one `[else]` section".to_string());
            }
            saw_else = true;
            else_body = Some(body);
            continue;
        }
        let Some(rest) = label.strip_prefix("elseif") else {
            return Err(format!(
                "`::if` only recognizes `[then]`, `[else]` and `[elseif condition-...]`, got `[{label}]`"
            ));
        };
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            return Err(format!(
                "`::if` only recognizes `[then]`, `[else]` and `[elseif condition-...]`, got `[{label}]`"
            ));
        }
        if !saw_then {
            return Err("`::if` `[elseif ...]` must come after `[then]`".to_string());
        }
        let args_text = rest.trim();
        if args_text.is_empty() {
            return Err(format!(
                "`::if` section `[{label}]` needs condition arguments, for example `[elseif condition-equals={{{{type}}}} value=tip]`"
            ));
        }
        let parsed_args = call::parse_arg_list(args_text, true).ok_or_else(|| {
            format!("`::if` could not parse `[elseif ...]` arguments: `{args_text}`")
        })?;
        let condition = parse_condition(ctx, &parsed_args)
            .map_err(|message| format!("`::if` `[elseif ...]` section: {message}"))?;
        elseifs.push((condition, body));
    }

    let then_body = then_body.ok_or_else(|| "`::if` is missing a `[then]` section".to_string())?;
    Ok(IfBranches {
        then_body,
        elseifs,
        else_body,
    })
}

fn build_if(
    ctx: &ExpandContext,
    arguments: &[CallArg],
    body: &str,
) -> Result<Vec<Fragment>, String> {
    let condition = parse_condition(ctx, arguments)?;
    let branches = parse_branches(ctx, body)?;
    let selected = if evaluate_condition(ctx, &condition)? {
        branches.then_body
    } else {
        let mut chosen = None;
        for (condition, branch_body) in branches.elseifs {
            if evaluate_condition(ctx, &condition)? {
                chosen = Some(branch_body);
                break;
            }
        }
        match chosen {
            Some(branch_body) => branch_body,
            None => branches.else_body.unwrap_or_default(),
        }
    };
    if selected.trim().is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![Fragment::leaf(Node::UnsegmentedDocument {
        content: selected,
    })])
}

fn evaluate_raw(
    ctx: &ExpandContext,
    key: &str,
    arg: &CallArg,
    value_arg: Option<&CallArg>,
) -> Result<bool, String> {
    let value = arg.value.as_ref();
    let local = matches!(key, "condition-local-exist" | "condition-local-equals");
    match key {
        "condition-exist" => {
            let (defined, text) = inspect(ctx, value, false)?;
            Ok(defined && text.is_some_and(|text| !text.trim().is_empty()))
        }
        "condition-defined" => Ok(inspect(ctx, value, false)?.0),
        "condition-empty" => {
            let (defined, text) = inspect(ctx, value, false)?;
            Ok(!defined || text.is_none_or(|text| text.trim().is_empty()))
        }
        "condition-equals" | "condition-prefix" | "condition-local-equals" => {
            let (defined, left) = inspect(ctx, value, local)?;
            if !defined {
                return Ok(false);
            }
            let Some(left) = left else {
                return Ok(false);
            };
            let Some(right) = operand(ctx, value_arg) else {
                return Ok(false);
            };
            let (left, right) = (left.trim(), right.trim());
            Ok(if key == "condition-prefix" {
                left.starts_with(right)
            } else {
                left == right
            })
        }
        "condition-local-exist" => {
            let (defined, text) = inspect(ctx, value, true)?;
            Ok(defined && text.is_some_and(|text| !text.trim().is_empty()))
        }
        "condition-truthy" => {
            let (defined, text) = inspect(ctx, value, false)?;
            Ok(defined && text.is_some_and(|text| truthy(&text)))
        }
        "condition-yes" => {
            let (defined, text) = inspect(ctx, value, false)?;
            Ok(defined && text.is_some_and(|text| yes(&text)))
        }
        "condition-no" => {
            let (defined, text) = inspect(ctx, value, false)?;
            Ok(defined && text.is_some_and(|text| no(&text)))
        }
        other => Err(format!("`::if` does not recognize condition `{other}`")),
    }
}

/// Returns `(defined, resolved_text)` for a condition operand.
fn inspect(
    ctx: &ExpandContext,
    value: Option<&Value>,
    local: bool,
) -> Result<(bool, Option<String>), String> {
    let Some(value) = value else {
        return Ok((true, Some("on".to_string())));
    };
    if let Value::Ref { name, scope, .. } = value {
        let frame = scope.as_deref().unwrap_or(ctx.env.scope.as_ref());
        let found = if local {
            frame.lookup_local(name)
        } else {
            frame.lookup(name)
        };
        return match found {
            None => Ok((false, None)),
            Some(found_value) => {
                let text = found_value.resolve(frame)?;
                Ok((true, Some(text)))
            }
        };
    }
    let text = value.resolve(&ctx.env.scope)?;
    Ok((true, Some(text)))
}

fn operand(ctx: &ExpandContext, arg: Option<&CallArg>) -> Option<String> {
    let arg = arg?;
    let value = arg.value.as_ref();
    inspect(ctx, value, false)
        .ok()
        .and_then(|(defined, text)| if defined { text } else { None })
}

fn truthy(value: &str) -> bool {
    !matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "" | "0" | "false" | "no" | "off"
    )
}

fn yes(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "yes" | "on" | "true" | "1"
    )
}

fn no(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "no" | "off" | "false" | "0"
    )
}
