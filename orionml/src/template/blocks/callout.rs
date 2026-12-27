//! Native `::callout` block with a unified type table and Lucide icons.

use std::collections::HashSet;

use crate::expand::ExpandContext;
use crate::syntax::ast::{ExpansionShape, Fragment, Node};
use crate::syntax::inline::parse_inline_with_scope;

use super::super::args::{self, call_parts};
use super::super::style;

const CALLOUT_CSS: &str = include_str!("../../../assets/callout.css");

struct CalloutType {
    name: &'static str,
    title: &'static str,
    icon: &'static str,
    aliases: &'static [&'static str],
}

const TYPES: &[CalloutType] = &[
    CalloutType {
        name: "note",
        title: "Note",
        icon: "file-text",
        aliases: &[],
    },
    CalloutType {
        name: "abstract",
        title: "Abstract",
        icon: "clipboard-list",
        aliases: &["summary", "tldr"],
    },
    CalloutType {
        name: "info",
        title: "Info",
        icon: "info",
        aliases: &[],
    },
    CalloutType {
        name: "todo",
        title: "Todo",
        icon: "list-todo",
        aliases: &[],
    },
    CalloutType {
        name: "tip",
        title: "Tip",
        icon: "lightbulb",
        aliases: &["hint"],
    },
    CalloutType {
        name: "success",
        title: "Success",
        icon: "circle-check",
        aliases: &["check", "done"],
    },
    CalloutType {
        name: "question",
        title: "Question",
        icon: "circle-help",
        aliases: &["help", "faq"],
    },
    CalloutType {
        name: "warning",
        title: "Warning",
        icon: "triangle-alert",
        aliases: &["attention"],
    },
    CalloutType {
        name: "caution",
        title: "Caution",
        icon: "circle-alert",
        aliases: &[],
    },
    CalloutType {
        name: "important",
        title: "Important",
        icon: "badge-alert",
        aliases: &[],
    },
    CalloutType {
        name: "failure",
        title: "Failure",
        icon: "circle-x",
        aliases: &["fail", "missing"],
    },
    CalloutType {
        name: "danger",
        title: "Danger",
        icon: "shield-alert",
        aliases: &[],
    },
    CalloutType {
        name: "error",
        title: "Error",
        icon: "octagon-x",
        aliases: &[],
    },
    CalloutType {
        name: "bug",
        title: "Bug",
        icon: "bug",
        aliases: &[],
    },
    CalloutType {
        name: "example",
        title: "Example",
        icon: "flask-conical",
        aliases: &[],
    },
    CalloutType {
        name: "quote",
        title: "Quote",
        icon: "quote",
        aliases: &["cite"],
    },
    CalloutType {
        name: "seealso",
        title: "See also",
        icon: "eye",
        aliases: &[],
    },
];

fn resolve_type(value: &str) -> Option<&'static CalloutType> {
    let key = value.trim().to_ascii_lowercase();
    if key.is_empty() {
        return None;
    }
    TYPES
        .iter()
        .find(|ty| ty.name == key || ty.aliases.contains(&key.as_str()))
}

fn type_names() -> String {
    TYPES
        .iter()
        .map(|ty| ty.name)
        .collect::<Vec<_>>()
        .join(" / ")
}

fn resolve_icon(raw: Option<&str>, ty: &CalloutType) -> Result<Option<String>, String> {
    let Some(raw) = raw else {
        return Ok(Some(ty.icon.to_string()));
    };
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if trimmed.is_empty() || matches!(lower.as_str(), "none" | "off" | "false" | "no" | "0") {
        return Ok(None);
    }
    if matches!(lower.as_str(), "auto" | "on" | "true" | "yes" | "1") {
        return Ok(Some(ty.icon.to_string()));
    }
    let name = lower.replace('_', "-");
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
    {
        return Err(format!(
            "`icon=` must be a Lucide icon name (for example `lightbulb`) or auto / none, got `{trimmed}`"
        ));
    }
    Ok(Some(name))
}

fn parse_collapsible(value: &str) -> Result<Option<bool>, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "on" | "open" | "opened" | "true" | "yes" | "1" => Ok(Some(true)),
        "closed" | "collapsed" => Ok(Some(false)),
        "off" | "false" | "no" | "0" | "" => Ok(None),
        other => Err(format!(
            "`collapsible=` only accepts on / closed / off, got `{other}`"
        )),
    }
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

struct Params {
    ty: &'static CalloutType,
    title: Option<String>,
    title_explicit: bool,
    icon: Option<String>,
    color: Option<String>,
    class: Option<String>,
    collapsible: Option<bool>,
}

fn parse(ctx: &ExpandContext, header: &crate::syntax::call::CallHeader) -> Result<Params, String> {
    let mut seen = HashSet::new();
    let mut type_value: Option<String> = None;
    let mut title_param: Option<String> = None;
    let mut icon_param: Option<String> = None;
    let mut color: Option<String> = None;
    let mut class: Option<String> = None;
    let mut collapsible: Option<bool> = None;

    for arg in &header.args {
        if !seen.insert(arg.key.as_str()) {
            return Err(format!(
                "`::callout` parameter `{}` was specified more than once",
                arg.key
            ));
        }
        match arg.key.as_str() {
            "type" => type_value = Some(args::resolve_arg(ctx, arg)?),
            "title" => title_param = Some(args::resolve_arg(ctx, arg)?),
            "icon" => icon_param = Some(args::resolve_arg(ctx, arg)?),
            "color" => color = args::optional_text(ctx, arg)?,
            "class" => class = args::optional_text(ctx, arg)?,
            "collapsible" => {
                let value = args::resolve_arg(ctx, arg)?;
                collapsible = parse_collapsible(&value)?;
            }
            "tone" => {
                return Err(
                    "`tone=` was replaced by `type=` in ::callout (0.2); write `type=...`"
                        .to_string(),
                );
            }
            "mark" => {
                return Err(
                    "`mark=` was replaced by `icon=` in ::callout (0.2); use a Lucide icon name or icon=none"
                        .to_string(),
                );
            }
            "default" => {
                return Err(
                    "`default=` was removed from ::callout (0.2); default titles come from `type=` and can be overridden with `title=`"
                        .to_string(),
                );
            }
            other => {
                return Err(format!(
                    "`::callout` does not accept parameter `{other}`: allowed type / title / icon / color / class / collapsible"
                ));
            }
        }
    }

    let ty = match type_value.as_deref() {
        Some(value) => resolve_type(value).ok_or_else(|| {
            format!(
                "unknown callout type `{}`; expected one of: {}",
                value.trim(),
                type_names()
            )
        })?,
        None => resolve_type("note").expect("note is a built-in callout type"),
    };
    let title_explicit = title_param.is_some();
    let title = match title_param {
        None => Some(ty.title.to_string()),
        Some(text) if text.trim().is_empty() => None,
        Some(text) => Some(text.trim().to_string()),
    };
    let icon = resolve_icon(icon_param.as_deref(), ty)?;
    if title.is_none() && collapsible.is_some() {
        return Err("`title=\"\"` cannot hide the title of a collapsible callout".to_string());
    }

    Ok(Params {
        ty,
        title,
        title_explicit,
        icon,
        color,
        class,
        collapsible,
    })
}

pub(super) fn expand_callout(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    if expected == ExpansionShape::Inline {
        return args::error_fragments(ctx, "`::callout` is only available as a block");
    }
    let result = (|| -> Result<Vec<Fragment>, String> {
        let params = parse(ctx, header)?;
        let body_empty = body.trim().is_empty();
        if body_empty && params.collapsible.is_some() {
            return Err("empty body: a collapsible ::callout needs body content".to_string());
        }
        if body_empty && (params.title.is_none() || !params.title_explicit) {
            return Err(
                "empty body: ::callout needs content (or an explicit title= for a title-only callout)"
                    .to_string(),
            );
        }

        let style_attr = match params.color.as_deref() {
            Some(value) => {
                let Some(hex) = style::normalize_hex(value) else {
                    return Err("`color=` only accepts #rgb or #rrggbb".to_string());
                };
                Some(format!(
                    "background: {hex}; color: {};",
                    style::text_on(&hex)
                ))
            }
            None => None,
        };

        let mut classes = vec![
            "orionml-callout".to_string(),
            format!("orionml-callout--{}", params.ty.name),
        ];
        if let Some(extra) = params.class.as_deref() {
            classes.extend(extra.split_whitespace().map(str::to_string));
        }
        let mut wrapper_attrs: Vec<(&str, String)> = vec![("class", classes.join(" "))];
        if let Some(style_attr) = style_attr {
            wrapper_attrs.push(("style", style_attr));
        }

        let title_children = if let Some(title) = params.title.as_deref() {
            let mut children = Vec::new();
            if let Some(icon) = params.icon.clone() {
                children.push(Fragment::leaf(Node::Icon { name: icon }));
            }
            children.extend(parse_inline_with_scope(
                title,
                &ctx.env.scope,
                ctx.env.recognize_placeholders,
            ));
            Some(children)
        } else {
            None
        };

        let wrapper_children = if body_empty {
            vec![element(
                "p",
                vec![("class", "orionml-callout__title".to_string())],
                true,
                title_children.expect("title-only callout has a title"),
            )]
        } else if let Some(open) = params.collapsible {
            let summary = element(
                "summary",
                vec![("class", "orionml-callout__title".to_string())],
                true,
                title_children.expect("collapsible callout keeps its title"),
            );
            let mut detail_attrs = vec![("class", "orionml-callout__details".to_string())];
            if open {
                detail_attrs.push(("open", String::new()));
            }
            vec![element(
                "details",
                detail_attrs,
                false,
                vec![
                    summary,
                    Fragment::leaf(Node::UnsegmentedDocument {
                        content: body.clone(),
                    }),
                ],
            )]
        } else {
            let mut children = Vec::new();
            if let Some(title_children) = title_children {
                children.push(element(
                    "p",
                    vec![("class", "orionml-callout__title".to_string())],
                    true,
                    title_children,
                ));
            }
            children.push(Fragment::leaf(Node::UnsegmentedDocument {
                content: body.clone(),
            }));
            children
        };

        let wrapper = element("div", wrapper_attrs, false, wrapper_children);
        Ok(vec![
            Fragment::leaf(Node::CssResource {
                content: CALLOUT_CSS.to_string(),
            }),
            wrapper,
        ])
    })();
    result.unwrap_or_else(|message| args::error_fragments_echo(ctx, message, Some(&body)))
}
