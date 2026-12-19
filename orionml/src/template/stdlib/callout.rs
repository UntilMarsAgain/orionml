//! Callout family: `::callout` and the semantic wrappers.

use crate::expand::ExpandContext;
use crate::syntax::ast::Fragment;

use super::super::args::{self, call_parts};
use super::super::style;
use super::support::{self, body_doc, check_args, element, text};

struct Defaults {
    tone: &'static str,
    mark: &'static str,
    default_title: &'static str,
    name: &'static str,
}

const CALLOUT: Defaults = Defaults {
    tone: "",
    mark: "",
    default_title: "",
    name: "callout",
};

pub(super) fn expand_callout(ctx: &ExpandContext) -> Vec<Fragment> {
    expand_callout_with(ctx, &CALLOUT)
}

pub(super) fn expand_note(ctx: &ExpandContext) -> Vec<Fragment> {
    expand_callout_with(
        ctx,
        &Defaults {
            tone: "note",
            mark: "ℹ",
            default_title: "说明",
            name: "note",
        },
    )
}

pub(super) fn expand_tip(ctx: &ExpandContext) -> Vec<Fragment> {
    expand_callout_with(
        ctx,
        &Defaults {
            tone: "tip",
            mark: "★",
            default_title: "建议",
            name: "tip",
        },
    )
}

pub(super) fn expand_warning(ctx: &ExpandContext) -> Vec<Fragment> {
    expand_callout_with(
        ctx,
        &Defaults {
            tone: "warning",
            mark: "⚠",
            default_title: "注意",
            name: "warning",
        },
    )
}

pub(super) fn expand_danger(ctx: &ExpandContext) -> Vec<Fragment> {
    expand_callout_with(
        ctx,
        &Defaults {
            tone: "danger",
            mark: "▲",
            default_title: "危险",
            name: "danger",
        },
    )
}

pub(super) fn expand_error(ctx: &ExpandContext) -> Vec<Fragment> {
    expand_callout_with(
        ctx,
        &Defaults {
            tone: "error",
            mark: "✕",
            default_title: "错误",
            name: "error",
        },
    )
}

fn expand_callout_with(ctx: &ExpandContext, defaults: &Defaults) -> Vec<Fragment> {
    let Some((header, body, _expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    let result = (|| -> Result<Vec<Fragment>, String> {
        if defaults.name == "callout" {
            check_args(
                header,
                &[
                    "tone",
                    "mark",
                    "default",
                    "name",
                    "title",
                    "color",
                    "class",
                    "collapsible",
                ],
            )?;
        } else {
            check_args(header, &["title", "color", "class", "collapsible"])?;
        }
        let tone = if defaults.name == "callout" {
            args::named_text(ctx, header, "tone")?.unwrap_or_default()
        } else {
            defaults.tone.to_string()
        };
        let mark = if defaults.name == "callout" {
            args::named_text(ctx, header, "mark")?.unwrap_or_default()
        } else {
            defaults.mark.to_string()
        };
        let default_title = if defaults.name == "callout" {
            args::named_text(ctx, header, "default")?
                .unwrap_or_else(|| defaults.default_title.to_string())
        } else {
            defaults.default_title.to_string()
        };
        let title = args::named_text(ctx, header, "title")?
            .filter(|title| !title.is_empty())
            .unwrap_or(default_title);
        let extra_class = args::named_text(ctx, header, "class")?;
        let color = args::named_text(ctx, header, "color")?;
        let collapsible = args::named_text(ctx, header, "collapsible")?;
        let shape = match collapsible.as_deref().map(str::trim).unwrap_or("") {
            "" | "off" | "false" | "no" | "0" => None,
            "on" | "true" | "yes" | "1" | "open" | "opened" => Some(true),
            "closed" | "collapsed" => Some(false),
            other => {
                return Err(format!(
                    "`collapsible=` only accepts on / closed / off, got `{other}`"
                ));
            }
        };
        if body.trim().is_empty() {
            return Err(format!(
                "content is empty: `::{}` needs a body",
                defaults.name
            ));
        }
        let tone_class = if tone.is_empty() {
            "mdpp-callout".to_string()
        } else {
            format!("mdpp-callout mdpp-callout--{tone}")
        };
        let class = support::class_with(&tone_class, extra_class.as_deref());
        let mut attrs = vec![("class", class)];
        let declarations = style::color_declarations(color.as_deref(), None)?;
        if let Some(style) = support::style_decl(&declarations) {
            attrs.push(("style", style));
        }

        let mut title_parts = Vec::new();
        if !mark.is_empty() {
            title_parts.push(element(
                "span",
                vec![
                    ("class", "mdpp-callout__mark".to_string()),
                    ("aria-hidden", "true".to_string()),
                ],
                true,
                vec![text(mark)],
            ));
        }
        if !title.is_empty() {
            title_parts.push(text(title));
        }

        let children = match shape {
            None => {
                let mut children = Vec::new();
                if !title_parts.is_empty() {
                    children.push(element(
                        "p",
                        vec![("class", "mdpp-callout__title".to_string())],
                        true,
                        title_parts,
                    ));
                }
                children.push(body_doc(&body));
                children
            }
            Some(open) => {
                let mut summary_attrs = vec![("class", "mdpp-callout__title".to_string())];
                let _ = &mut summary_attrs;
                let summary = element("summary", summary_attrs, true, title_parts);
                let mut details_attrs = vec![("class", "mdpp-callout__details".to_string())];
                if open {
                    details_attrs.push(("open", String::new()));
                }
                let details = element(
                    "details",
                    details_attrs,
                    false,
                    vec![summary, body_doc(&body)],
                );
                vec![details]
            }
        };
        Ok(vec![element("div", attrs, false, children)])
    })();
    result.unwrap_or_else(support::error)
}
