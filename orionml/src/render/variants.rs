//! Rendering for `::variants` groups and panels.

use indextree::NodeId;

use crate::syntax::ast::{Node, VariantControl};

use super::format::{escape_attribute, escape_text};
use super::Renderer;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_variants(
    renderer: &Renderer<'_, '_>,
    id: NodeId,
    control: VariantControl,
    group: &str,
    default: &str,
    class: Option<&str>,
    bar_class: Option<&str>,
    button_class: Option<&str>,
    button_on_class: Option<&str>,
    panel_class: Option<&str>,
    panel_variant_class: bool,
) -> String {
    let sequence = {
        let mut seq = renderer.variant_seq.borrow_mut();
        *seq += 1;
        *seq
    };
    let group_id = format!("{group}-{sequence}");
    let control_name = match control {
        VariantControl::Choice => "choice",
        VariantControl::Theme => "theme",
    };

    let mut panels: Vec<(NodeId, String, String)> = Vec::new();
    for child in id.children(&renderer.tree.arena) {
        if let Some(Node::VariantPanel { value, label }) =
            renderer.tree.arena.get(child).map(|node| node.get())
        {
            panels.push((child, value.clone(), label.clone()));
        }
    }

    let mut out = String::from("<div");
    if let Some(class) = class {
        out.push_str(" class=\"");
        out.push_str(&escape_attribute(class));
        out.push('"');
    }
    out.push_str(" data-mdpp-group=\"");
    out.push_str(&escape_attribute(&group_id));
    out.push_str("\" data-mdpp-control=\"");
    out.push_str(control_name);
    out.push_str("\" data-mdpp-default=\"");
    out.push_str(&escape_attribute(default));
    out.push('"');
    if let Some(on_class) = button_on_class {
        out.push_str(" data-mdpp-on-class=\"");
        out.push_str(&escape_attribute(on_class));
        out.push('"');
    }
    out.push_str(">\n");

    if control == VariantControl::Choice {
        if let Some(bar_class) = bar_class {
            out.push_str("<div class=\"");
            out.push_str(&escape_attribute(bar_class));
            out.push_str("\" role=\"tablist\">\n");
            for (_, value, label) in &panels {
                let selected = value == default;
                let mut class = String::new();
                if let Some(base) = button_class {
                    class.push_str(base);
                }
                if selected {
                    if let Some(active) = button_on_class {
                        if !class.is_empty() {
                            class.push(' ');
                        }
                        class.push_str(active);
                    }
                }
                out.push_str("<button");
                if !class.is_empty() {
                    out.push_str(" class=\"");
                    out.push_str(&escape_attribute(&class));
                    out.push('"');
                }
                out.push_str(" type=\"button\" role=\"tab\" data-mdpp-tab=\"");
                out.push_str(&escape_attribute(value));
                out.push_str("\" aria-selected=\"");
                out.push_str(if selected { "true" } else { "false" });
                out.push_str("\" data-mdpp-option=\"");
                out.push_str(&escape_attribute(value));
                out.push_str("\">");
                out.push_str(&escape_text(label));
                out.push_str("</button>\n");
            }
            out.push_str("</div>\n");
        }
    }

    for (panel_id, value, label) in &panels {
        let mut class = String::new();
        if let Some(base) = panel_class {
            class.push_str(base);
            if panel_variant_class && value != "*" {
                let variant = base.split_whitespace().last().unwrap_or(base);
                if !class.is_empty() {
                    class.push(' ');
                }
                class.push_str(variant);
                class.push_str("--");
                class.push_str(value);
            }
        }
        out.push_str("<div");
        if !class.is_empty() {
            out.push_str(" class=\"");
            out.push_str(&escape_attribute(&class));
            out.push('"');
        }
        match control {
            VariantControl::Choice => {
                out.push_str(" role=\"tabpanel\" data-mdpp-label=\"");
                out.push_str(&escape_attribute(label));
                out.push_str("\" data-mdpp-panel=\"");
                out.push_str(&escape_attribute(value));
                out.push('"');
                if value != default {
                    out.push_str(" hidden=\"hidden\"");
                }
            }
            VariantControl::Theme => {
                out.push_str(" data-mdpp-value=\"");
                out.push_str(&escape_attribute(value));
                out.push('"');
            }
        }
        out.push_str(">\n");
        out.push_str(&renderer.render_children(*panel_id, false));
        out.push_str("</div>\n");
    }
    out.push_str("</div>\n");
    out
}
