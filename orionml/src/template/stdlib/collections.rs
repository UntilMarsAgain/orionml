//! Collection and navigation standard templates.

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node, VariantControl};

use super::super::args::{self, call_parts};
use super::super::rows::split_cells;
use super::super::sections;
use super::super::style;
use super::support::{self, body_doc, check_args, class_with, element, inline_children, text};

fn error_result(result: Result<Vec<Fragment>, String>) -> Vec<Fragment> {
    result.unwrap_or_else(support::error)
}

pub(super) fn expand_columns(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(header, &["class", "labels"])?;
        let parsed = sections::parse(&body)?;
        let extra = args::named_text(ctx, header, "class")?;
        let class = class_with("mdpp-columns", extra.as_deref());
        let hide_labels = args::named_arg(header, "labels")
            .map(|_| args::named_text(ctx, header, "labels"))
            .transpose()?
            .flatten()
            .is_some_and(|value| {
                matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "no" | "off" | "false" | "0"
                )
            });
        let columns = parsed
            .into_iter()
            .map(|section| {
                let mut children = Vec::new();
                if !hide_labels {
                    children.push(element(
                        "div",
                        vec![("class", "mdpp-columns__head".to_string())],
                        true,
                        vec![text(section.label)],
                    ));
                }
                children.push(body_doc(&section.body));
                element(
                    "div",
                    vec![("class", "mdpp-columns__col".to_string())],
                    false,
                    children,
                )
            })
            .collect();
        Ok(vec![element("div", vec![("class", class)], false, columns)])
    })())
}

pub(super) fn expand_fields(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(header, &["class"])?;
        let extra = args::named_text(ctx, header, "class")?;
        let class = class_with("mdpp-fields", extra.as_deref());
        let rows = body
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| split_cells(line, Some(2)));
        let mut trs = Vec::new();
        for cells in rows {
            let mut children = Vec::new();
            let left = cells.first().cloned().unwrap_or_default();
            let right = cells.get(1).cloned().unwrap_or_default();
            children.push(element(
                "th",
                vec![],
                true,
                if left.is_empty() {
                    Vec::new()
                } else {
                    vec![text(left)]
                },
            ));
            children.push(element(
                "td",
                vec![],
                true,
                if right.is_empty() {
                    Vec::new()
                } else {
                    vec![text(right)]
                },
            ));
            trs.push(element("tr", vec![], false, children));
        }
        let tbody = element("tbody", vec![], false, trs);
        Ok(vec![element(
            "table",
            vec![("class", class)],
            false,
            vec![tbody],
        )])
    })())
}

fn panel(value: &str, label: &str, body: &str) -> Fragment {
    Fragment::new(
        Node::VariantPanel {
            value: value.to_string(),
            label: label.to_string(),
        },
        vec![body_doc(body)],
    )
}

pub(super) fn expand_tabs(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(header, &["default", "class"])?;
        let parsed = sections::parse(&body)?;
        if let Some(section) = parsed.iter().find(|section| section.body.trim().is_empty()) {
            return Err(format!("section `[{}]` is empty", section.label));
        }
        let default = if let Some(default) = args::named_text(ctx, header, "default")? {
            if !parsed
                .iter()
                .enumerate()
                .any(|(index, _)| index.to_string() == default)
            {
                return Err(format!(
                    "`default=` only accepts an existing tab index, got `{default}`"
                ));
            }
            default
        } else {
            "0".to_string()
        };
        let extra = args::named_text(ctx, header, "class")?;
        let panels = parsed
            .into_iter()
            .enumerate()
            .map(|(index, section)| panel(&index.to_string(), &section.label, &section.body))
            .collect();
        Ok(vec![Fragment::new(
            Node::Variants {
                control: VariantControl::Choice,
                group: "tabs".to_string(),
                default,
                class: Some(class_with("mdpp-tabs", extra.as_deref())),
                bar_class: Some("mdpp-tabs__bar".to_string()),
                button_class: Some("mdpp-tabs__tab".to_string()),
                button_on_class: Some("mdpp-tabs__tab--on".to_string()),
                panel_class: Some("mdpp-tabs__panel".to_string()),
                panel_variant_class: false,
            },
            panels,
        )])
    })())
}

pub(super) fn expand_theme(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(header, &["class"])?;
        let parsed = sections::parse(&body)?;
        let mut panels = Vec::new();
        for section in parsed {
            let value = match section.label.to_lowercase().as_str() {
                "light" => "light",
                "dark" => "dark",
                "both" | "all" => "*",
                _ => {
                    return Err(format!(
                        "`::theme` only recognizes `[light]`, `[dark]` and `[both]`, got `[{}]`",
                        section.label
                    ));
                }
            };
            if section.body.trim().is_empty() {
                return Err(format!("section `[{}]` is empty", section.label));
            }
            panels.push(panel(value, &section.label, &section.body));
        }
        if panels.is_empty() {
            return Err("`::theme` needs at least one section".to_string());
        }
        let extra = args::named_text(ctx, header, "class")?;
        Ok(vec![Fragment::new(
            Node::Variants {
                control: VariantControl::Theme,
                group: "theme".to_string(),
                default: "light".to_string(),
                class: Some(class_with("mdpp-theme", extra.as_deref())),
                bar_class: None,
                button_class: None,
                button_on_class: None,
                panel_class: Some("mdpp-theme__part".to_string()),
                panel_variant_class: true,
            },
            panels,
        )])
    })())
}

fn color_vars(
    ctx: &ExpandContext,
    header: &crate::syntax::call::CallHeader,
) -> Result<Vec<String>, String> {
    let mut declarations = Vec::new();
    for (key, var) in [
        ("group-bg", "--navbox-group-bg"),
        ("title-bg", "--navbox-title-bg"),
        ("header-bg", "--navbox-head-bg"),
    ] {
        let Some(value) = args::named_text(ctx, header, key)? else {
            continue;
        };
        let Some(hex) = style::normalize_hex(&value) else {
            return Err(format!("`{key}=` only accepts #rgb or #rrggbb"));
        };
        declarations.push(format!(
            "{var}: {hex}; {}-fg: {};",
            var,
            style::text_on(&hex)
        ));
    }
    Ok(declarations)
}

pub(super) fn expand_navbox(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(
            header,
            &[
                "title",
                "state",
                "class",
                "group-bg",
                "title-bg",
                "header-bg",
            ],
        )?;
        let title = args::named_text(ctx, header, "title")?;
        let state = args::named_text(ctx, header, "state")?;
        if title.is_none() && state.is_some() {
            return Err(
                "`state=` is only valid when a title bar is present (`title=`) ".to_string(),
            );
        }
        let state = match state.as_deref().map(str::trim).unwrap_or("expanded") {
            "expanded" => "expanded",
            "collapsed" => "collapsed",
            "plain" | "off" => "plain",
            other => {
                return Err(format!(
                    "`state=` only accepts expanded / collapsed / plain / off, got `{other}`"
                ));
            }
        };
        let parsed = sections::parse(&body)?;
        let mut above = None;
        let mut below = None;
        let mut rows = Vec::new();
        let mut data_count = 0usize;
        for section in parsed {
            match section.label.as_str() {
                "above" => {
                    if above.is_some() {
                        return Err("`[above]` may only appear once".to_string());
                    }
                    above = Some(section);
                }
                "below" => {
                    if below.is_some() {
                        return Err("`[below]` may only appear once".to_string());
                    }
                    below = Some(section);
                }
                _ => {
                    data_count += 1;
                    rows.push(section);
                }
            }
        }
        if data_count == 0 {
            return Err("`::navbox` has no data rows".to_string());
        }
        let extra = args::named_text(ctx, header, "class")?;
        let class = class_with("mdpp-navbox", extra.as_deref());
        let declarations = color_vars(ctx, header)?;
        let mut attrs = vec![("class", class), ("data-mdpp-state", state.to_string())];
        if let Some(style) = support::style_decl(&declarations) {
            attrs.push(("style", style));
        }

        let mut children = Vec::new();
        if let Some(title) = title {
            let mut bar_children = vec![element(
                "span",
                vec![("class", "mdpp-navbox__title".to_string())],
                true,
                inline_children(ctx, &title),
            )];
            if state != "plain" {
                let collapsed = state == "collapsed";
                let button_attrs = vec![
                    ("class", "mdpp-navbox__toggle".to_string()),
                    ("type", "button".to_string()),
                    ("aria-expanded", (!collapsed).to_string()),
                    ("data-mdpp-label-show", "显示".to_string()),
                    ("data-mdpp-label-hide", "隐藏".to_string()),
                ];
                bar_children.push(element(
                    "button",
                    button_attrs,
                    true,
                    vec![text(if collapsed { "显示" } else { "隐藏" })],
                ));
            }
            children.push(element(
                "div",
                vec![("class", "mdpp-navbox__bar".to_string())],
                false,
                bar_children,
            ));
        }

        let mut trs = Vec::new();
        if let Some(above) = above {
            trs.push(navbox_full_row("mdpp-navbox__above", above.body.as_str()));
        }
        for section in rows {
            let (head, rest) = split_label(&section.label);
            if head == "header" && !rest.is_empty() {
                return Err(format!(
                    "`[{}]` is not supported: use `[header]` without a number",
                    section.label
                ));
            }
            if head == "header" {
                if section.body.trim().is_empty() {
                    return Err("`[header]` is empty: a header spans the table".to_string());
                }
                trs.push(navbox_full_row("mdpp-navbox__head", section.body.as_str()));
            } else if head == "link" {
                if rest.trim().is_empty() {
                    return Err("`[link]` needs a page name: write `[link Page]`".to_string());
                }
                if section.body.trim().is_empty() {
                    return Err(format!(
                        "`[link {}]` is missing its body content",
                        rest.trim()
                    ));
                }
                let link = format!("[[{}]]", rest.trim());
                trs.push(navbox_pair_row(
                    element(
                        "th",
                        vec![
                            ("class", "mdpp-navbox__group".to_string()),
                            ("scope", "row".to_string()),
                        ],
                        true,
                        inline_children(ctx, &link),
                    ),
                    body_doc(&section.body),
                ));
            } else {
                trs.push(navbox_pair_row(
                    element(
                        "th",
                        vec![
                            ("class", "mdpp-navbox__group".to_string()),
                            ("scope", "row".to_string()),
                        ],
                        true,
                        inline_children(ctx, &section.label),
                    ),
                    body_doc(&section.body),
                ));
            }
        }
        if let Some(below) = below {
            trs.push(navbox_full_row("mdpp-navbox__below", below.body.as_str()));
        }

        let table = element(
            "table",
            vec![("class", "mdpp-navbox__table".to_string())],
            false,
            vec![element("tbody", vec![], false, trs)],
        );
        let body_wrap = element(
            "div",
            vec![("class", "mdpp-navbox__body".to_string())],
            false,
            vec![table],
        );
        children.push(body_wrap);
        Ok(vec![element("div", attrs, false, children)])
    })())
}

fn split_label(label: &str) -> (&str, &str) {
    let mut parts = label.splitn(2, char::is_whitespace);
    let head = parts.next().unwrap_or(label);
    let rest = parts.next().unwrap_or("").trim_start();
    (head, rest)
}

fn navbox_full_row(class: &str, body: &str) -> Fragment {
    element(
        "tr",
        vec![],
        false,
        vec![element(
            "td",
            vec![("class", class.to_string()), ("colspan", "2".to_string())],
            false,
            vec![body_doc(body)],
        )],
    )
}

fn navbox_pair_row(label: Fragment, body: Fragment) -> Fragment {
    element(
        "tr",
        vec![],
        false,
        vec![
            label,
            element(
                "td",
                vec![("class", "mdpp-navbox__cell".to_string())],
                false,
                vec![body],
            ),
        ],
    )
}
