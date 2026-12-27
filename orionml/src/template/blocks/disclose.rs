//! `::disclose`: shared details/plain disclosure primitive.

use std::collections::HashSet;

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::inline::parse_inline_with_scope;

use super::super::args::{self, call_parts};
use super::super::style;

struct Params {
    class: Option<String>,
    button_class: Option<String>,
    title: String,
    default_title: String,
    prefix: String,
    prefix_class: Option<String>,
    prefix_icon: String,
    collapsible: Option<String>,
    default_plain: bool,
    open: bool,
    color: Option<String>,
    name: String,
    empty_why: String,
}

fn is_open(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "open" | "opened" | "true" | "yes" | "on" | "1"
    )
}

fn parse(ctx: &ExpandContext, header: &crate::syntax::call::CallHeader) -> Result<Params, String> {
    let mut seen = HashSet::new();
    let mut params = Params {
        class: None,
        button_class: None,
        title: String::new(),
        default_title: String::new(),
        prefix: String::new(),
        prefix_class: None,
        prefix_icon: String::new(),
        collapsible: None,
        default_plain: false,
        open: false,
        color: None,
        name: "disclose".to_string(),
        empty_why: "content is empty: `::disclose` needs something to wrap".to_string(),
    };
    for arg in &header.args {
        if !seen.insert(arg.key.as_str()) {
            return Err(format!(
                "`::disclose` parameter `{}` was specified more than once",
                arg.key
            ));
        }
        let value = args::resolve_arg(ctx, arg)?;
        let trimmed = value.trim();
        match arg.key.as_str() {
            "class" => params.class = (!trimmed.is_empty()).then(|| trimmed.to_string()),
            "button-class" => {
                params.button_class = (!trimmed.is_empty()).then(|| trimmed.to_string())
            }
            "title" => params.title = trimmed.to_string(),
            "default-title" => params.default_title = trimmed.to_string(),
            "prefix" => params.prefix = trimmed.to_string(),
            "prefix-class" => {
                params.prefix_class = (!trimmed.is_empty()).then(|| trimmed.to_string())
            }
            "prefix-icon" => {
                if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("none") {
                    let icon = trimmed.to_ascii_lowercase().replace('_', "-");
                    if !icon
                        .chars()
                        .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
                    {
                        return Err(format!(
                            "`prefix-icon=` must be a Lucide icon name (for example `lightbulb`) or none, got `{trimmed}`"
                        ));
                    }
                    params.prefix_icon = icon;
                }
            }
            "collapsible" => {
                params.collapsible = (!trimmed.is_empty()).then(|| trimmed.to_string())
            }
            "default" => match trimmed.to_ascii_lowercase().as_str() {
                "details" => params.default_plain = false,
                "plain" => params.default_plain = true,
                other => {
                    return Err(format!(
                        "`::disclose` `default=` only accepts details / plain, got `{other}`"
                    ));
                }
            },
            "open" => params.open = is_open(trimmed),
            "color" => params.color = (!trimmed.is_empty()).then(|| trimmed.to_string()),
            "name" => {
                params.name = if trimmed.is_empty() {
                    "disclose".to_string()
                } else {
                    trimmed.to_string()
                };
            }
            "empty-why" => {
                params.empty_why = if trimmed.is_empty() {
                    "content is empty: `::disclose` needs something to wrap".to_string()
                } else {
                    trimmed.to_string()
                };
            }
            other => {
                return Err(format!(
                    "`::disclose` does not accept parameter `{other}`: allowed class / button-class / title / default-title / prefix / prefix-class / prefix-icon / collapsible / default / open / color / name / empty-why"
                ));
            }
        }
    }
    Ok(params)
}

fn element(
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

pub(super) fn expand_disclose(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let result = (|| -> Result<Vec<Fragment>, String> {
        let params = parse(ctx, header)?;
        if body.trim().is_empty() {
            return Err(params.empty_why.clone());
        }
        let mut title_style = String::new();
        if let Some(color) = params.color.as_deref() {
            let Some(hex) = style::normalize_hex(color) else {
                return Err("`color=` only accepts #rgb or #rrggbb".to_string());
            };
            title_style = format!("background: {hex}; color: {};", style::text_on(&hex));
        }
        let title = if params.title.is_empty() {
            params.default_title.as_str()
        } else {
            params.title.as_str()
        };
        let (details, open) = match params.collapsible.as_deref() {
            None => (!params.default_plain, params.open),
            Some(value) => match value.trim().to_ascii_lowercase().as_str() {
                "on" | "true" | "yes" | "1" | "open" | "opened" => (true, true),
                "closed" | "collapsed" => (true, false),
                "off" | "false" | "no" | "0" => (false, false),
                other => {
                    return Err(format!(
                        "`::disclose` `collapsible=` only accepts on / closed / off, got `{other}`"
                    ));
                }
            },
        };
        let mut title_attrs: Vec<(&str, String)> = Vec::new();
        if let Some(class) = params.button_class.as_deref() {
            title_attrs.push(("class", class.to_string()));
        }
        if !title_style.is_empty() {
            title_attrs.push(("style", title_style));
        }
        let mut title_children = Vec::new();
        if !params.prefix_icon.is_empty() {
            title_children.push(Fragment::leaf(Node::Icon {
                name: params.prefix_icon.clone(),
            }));
        }
        if !params.prefix.is_empty() {
            let mut prefix_attrs: Vec<(&str, String)> = Vec::new();
            if let Some(class) = params.prefix_class.as_deref() {
                prefix_attrs.push(("class", class.to_string()));
            }
            prefix_attrs.push(("aria-hidden", "true".to_string()));
            title_children.push(element(
                "span",
                prefix_attrs,
                true,
                vec![Fragment::leaf(Node::Text {
                    content: params.prefix.clone(),
                })],
            ));
        }
        title_children.extend(parse_inline_with_scope(title, &ctx.env.scope, false));
        let body_doc = Fragment::leaf(Node::UnsegmentedDocument {
            content: body.clone(),
        });
        if details {
            let mut detail_attrs: Vec<(&str, String)> = Vec::new();
            if let Some(class) = params.class.as_deref() {
                detail_attrs.push(("class", class.to_string()));
            }
            if open {
                detail_attrs.push(("open", String::new()));
            }
            let summary = element("summary", title_attrs, true, title_children);
            Ok(vec![element(
                "details",
                detail_attrs,
                false,
                vec![summary, body_doc],
            )])
        } else {
            let paragraph = element("p", title_attrs, true, title_children);
            Ok(vec![paragraph, body_doc])
        }
    })();
    result.unwrap_or_else(|message| args::error_fragments_echo(ctx, message, Some(&body)))
}
