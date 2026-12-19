//! `::variants`: repeated option panels with choice/theme control.

use std::collections::HashSet;

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node, VariantControl};
use crate::syntax::call::CallArg;

use super::args::{self, call_parts};
use super::body;
use super::sections;

pub(super) fn expand_variants(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    match build_variants(ctx, header.args.as_slice(), &body) {
        Ok(fragments) => fragments,
        Err(message) => args::error_fragments(ctx, message),
    }
}

struct Params {
    control: VariantControl,
    group: String,
    default: Option<String>,
    class: Option<String>,
    bar_class: Option<String>,
    button_class: Option<String>,
    button_on_class: Option<String>,
    panel_class: Option<String>,
    panel_variant_class: bool,
    label: String,
}

fn parse_params(ctx: &ExpandContext, arguments: &[CallArg]) -> Result<Params, String> {
    let mut control = None;
    let mut group = "variants".to_string();
    let mut default = None;
    let mut class = None;
    let mut bar_class = None;
    let mut button_class = None;
    let mut button_on_class = None;
    let mut panel_class = None;
    let mut panel_variant_class = false;
    let mut label = "variants".to_string();
    let mut seen = HashSet::new();

    for arg in arguments {
        if !seen.insert(arg.key.as_str()) {
            return Err(format!(
                "`::variants` parameter `{}` was specified more than once",
                arg.key
            ));
        }
        match arg.key.as_str() {
            "control" => {
                let value = args::resolve_arg(ctx, arg)?;
                control = Some(match value.trim().to_ascii_lowercase().as_str() {
                    "choice" => VariantControl::Choice,
                    "theme" => VariantControl::Theme,
                    other => {
                        return Err(format!(
                            "`::variants` `control=` only accepts choice / theme, got `{other}`"
                        ));
                    }
                });
            }
            "group" => {
                group = args::optional_text(ctx, arg)?.unwrap_or_else(|| "variants".to_string())
            }
            "default" => default = args::optional_text(ctx, arg)?,
            "class" => class = args::optional_text(ctx, arg)?,
            "bar-class" => bar_class = args::optional_text(ctx, arg)?,
            "button-class" => button_class = args::optional_text(ctx, arg)?,
            "button-on-class" => button_on_class = args::optional_text(ctx, arg)?,
            "panel-class" => panel_class = args::optional_text(ctx, arg)?,
            "panel-variant-class" => panel_variant_class = args::parse_flag(ctx, arg, false)?,
            "label" => {
                label = args::optional_text(ctx, arg)?.unwrap_or_else(|| "variants".to_string())
            }
            other => {
                return Err(format!("`::variants` does not accept parameter `{other}`"));
            }
        }
    }
    let control = control.ok_or_else(|| {
        "`::variants` is missing `control=`: use `control=choice` or `control=theme`".to_string()
    })?;
    Ok(Params {
        control,
        group,
        default,
        class,
        bar_class,
        button_class,
        button_on_class,
        panel_class,
        panel_variant_class,
        label,
    })
}

struct Panel {
    value: String,
    label: String,
    body: String,
}

fn build_variants(
    ctx: &ExpandContext,
    arguments: &[CallArg],
    body: &str,
) -> Result<Vec<Fragment>, String> {
    let params = parse_params(ctx, arguments)?;
    let (sections, panel_env) = match body::resolve_source_placeholder(ctx, body) {
        Some(Ok((source, env))) => (sections::parse(&source)?, Some(env)),
        Some(Err(message)) => return Err(message),
        None => (sections::parse(body)?, None),
    };
    if sections.is_empty() {
        return Err(format!(
            "{} is empty: add at least one section",
            params.label
        ));
    }

    let mut panels = Vec::with_capacity(sections.len());
    match params.control {
        VariantControl::Theme => {
            for section in sections {
                let value = match section.label.to_lowercase().as_str() {
                    "light" => "light",
                    "dark" => "dark",
                    "both" | "all" => "*",
                    _ => {
                        return Err(format!(
                            "`::variants` does not recognize section `[{}]`: use [light], [dark] or [both]",
                            section.label
                        ));
                    }
                };
                panels.push(Panel {
                    value: value.to_string(),
                    label: section.label,
                    body: section.body,
                });
            }
        }
        VariantControl::Choice => {
            for (index, section) in sections.into_iter().enumerate() {
                panels.push(Panel {
                    value: index.to_string(),
                    label: section.label,
                    body: section.body,
                });
            }
        }
    }
    if let Some(panel) = panels.iter().find(|panel| panel.body.trim().is_empty()) {
        return Err(format!("section `[{}]` is empty", panel.label));
    }

    let default = match params.control {
        VariantControl::Theme => {
            let value = params
                .default
                .as_deref()
                .unwrap_or("light")
                .trim()
                .to_ascii_lowercase();
            if !matches!(value.as_str(), "light" | "dark") {
                return Err("`::variants` `default=` only accepts light / dark".to_string());
            }
            value
        }
        VariantControl::Choice => {
            if let Some(default) = params.default.as_deref() {
                let default = default.trim();
                if !panels.iter().any(|panel| panel.value == default) {
                    return Err(format!(
                        "`::variants` `default=` only accepts an existing option index, got `{default}`"
                    ));
                }
                default.to_string()
            } else {
                panels
                    .first()
                    .map(|panel| panel.value.clone())
                    .unwrap_or_default()
            }
        }
    };

    let panel_fragments = panels
        .into_iter()
        .map(|panel| {
            let mut document = Fragment::leaf(Node::UnsegmentedDocument {
                content: panel.body,
            });
            if let Some(env) = &panel_env {
                document = document.with_env(env.clone());
            }
            Fragment::new(
                Node::VariantPanel {
                    value: panel.value,
                    label: panel.label,
                },
                vec![document],
            )
        })
        .collect();

    Ok(vec![Fragment::new(
        Node::Variants {
            control: params.control,
            group: params.group,
            default,
            class: params.class,
            bar_class: params.bar_class,
            button_class: params.button_class,
            button_on_class: params.button_on_class,
            panel_class: params.panel_class,
            panel_variant_class: params.panel_variant_class,
        },
        panel_fragments,
    )])
}
