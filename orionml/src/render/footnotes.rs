//! Per-document footnote collection and rendering.

use std::collections::HashMap;

use indextree::NodeId;

use crate::syntax::ast::Node;
use crate::syntax::footnote::normalize_label;
use crate::syntax::tree::Tree;

use super::Renderer;

/// Footnote definitions and first-use references collected for one parsed
/// tree. IDs carry a renderer namespace so nested `<markdown>` slots never
/// collide with the outer document.
pub(super) struct FootnoteState {
    pub(super) definitions: HashMap<String, NodeId>,
    pub(super) entries: Vec<FootnoteEntry>,
    pub(super) by_label: HashMap<String, usize>,
}

#[derive(Clone)]
pub(super) struct FootnoteEntry {
    pub(super) label: String,
    pub(super) number: usize,
    pub(super) target_id: String,
    pub(super) ref_ids: Vec<String>,
}

impl FootnoteState {
    pub(super) fn new(tree: &Tree) -> Self {
        let mut definitions = HashMap::new();
        collect_definitions(tree, tree.root, &mut definitions);
        Self {
            definitions,
            entries: Vec::new(),
            by_label: HashMap::new(),
        }
    }
}

fn collect_definitions(tree: &Tree, parent: NodeId, definitions: &mut HashMap<String, NodeId>) {
    for child in parent.children(&tree.arena) {
        let Some(node) = tree.arena.get(child).map(|node| node.get()) else {
            continue;
        };
        if let Node::FootnoteDefinition { label } = node {
            if let Some(label) = normalize_label(label) {
                definitions.entry(label).or_insert(child);
            }
            continue;
        }
        collect_definitions(tree, child, definitions);
    }
}

impl Renderer<'_, '_> {
    /// Renders a footnote reference, or returns `None` when no definition
    /// exists so the caller can fall back to literal source text.
    pub(super) fn render_footnote_ref(&self, raw_label: &str) -> Option<String> {
        let label = normalize_label(raw_label)?;
        if !self.footnotes.borrow().definitions.contains_key(&label) {
            return None;
        }

        let mut footnotes = self.footnotes.borrow_mut();
        let entry_index = if let Some(&index) = footnotes.by_label.get(&label) {
            index
        } else {
            let number = footnotes.entries.len() + 1;
            let index = footnotes.entries.len();
            footnotes.entries.push(FootnoteEntry {
                label: label.clone(),
                number,
                target_id: format!("fn-{}{}", self.footnote_namespace, number),
                ref_ids: Vec::new(),
            });
            footnotes.by_label.insert(label, index);
            index
        };
        let entry = &mut footnotes.entries[entry_index];
        let occurrence = entry.ref_ids.len() + 1;
        let ref_id = if occurrence == 1 {
            format!("fnref-{}{}", self.footnote_namespace, entry.number)
        } else {
            format!(
                "fnref-{}{}-{}",
                self.footnote_namespace, entry.number, occurrence
            )
        };
        entry.ref_ids.push(ref_id.clone());
        Some(format!(
            "<sup class=\"orionml-footnote-ref\"><a href=\"#{}\" id=\"{}\" role=\"doc-noteref\">[{}]</a></sup>",
            entry.target_id, ref_id, entry.number
        ))
    }

    /// Emits an internal marker for a `::footnotes` placeholder. The marker
    /// is replaced with the rendered footnotes section after the body pass so
    /// references appearing later in the document are still included.
    pub(super) fn render_footnote_placeholder(&self) -> String {
        let mut placeholders = self.footnote_placeholders.borrow_mut();
        let index = placeholders.len() + 1;
        let marker = format!(
            "<!--orionml-footnotes-placeholder:{}{}-->",
            self.footnote_namespace, index
        );
        placeholders.push(marker.clone());
        marker
    }

    /// Replaces the first footnote placeholder with the footnotes section and
    /// removes any additional placeholders; without a placeholder the section
    /// is appended to the end of the body.
    pub(super) fn apply_footnotes(&self, html: &mut String) {
        let section = self.render_footnotes_section();
        let placeholders = self.footnote_placeholders.borrow();
        let mut placed = false;
        for marker in placeholders.iter() {
            if !placed && html.contains(marker) {
                *html = html.replacen(marker, &section, 1);
                placed = true;
            } else {
                *html = html.replacen(marker, "", 1);
            }
        }
        if !placed {
            html.push_str(&section);
        }
    }

    /// Renders the trailing footnotes section. Definitions are rendered only
    /// when referenced; new references discovered inside definition bodies
    /// append entries to the section as it is built.
    pub(super) fn render_footnotes_section(&self) -> String {
        let mut items = String::new();
        let mut index = 0usize;
        loop {
            let Some(entry) = self.footnotes.borrow().entries.get(index).cloned() else {
                break;
            };
            let entry_index = index;
            index += 1;
            let Some(def_id) = self
                .footnotes
                .borrow()
                .definitions
                .get(&entry.label)
                .copied()
            else {
                continue;
            };

            let children: Vec<NodeId> = def_id.children(&self.tree.arena).collect();
            let ref_ids = self
                .footnotes
                .borrow()
                .entries
                .get(entry_index)
                .map(|entry| entry.ref_ids.clone())
                .unwrap_or_default();
            let backrefs = render_backrefs(&ref_ids);

            let mut content = String::new();
            let mut rendered_first = false;
            if let Some((first, rest)) = children.split_first() {
                let first_is_paragraph = matches!(
                    self.tree.arena.get(*first).map(|node| node.get()),
                    Some(Node::Paragraph)
                );
                if first_is_paragraph {
                    let paragraph = self.render_children(*first, true);
                    content.push_str("<p>");
                    if !backrefs.is_empty() {
                        content.push_str(&backrefs);
                        if !paragraph.is_empty() {
                            content.push(' ');
                        }
                    }
                    content.push_str(&paragraph);
                    content.push_str("</p>\n");
                    for child in rest {
                        content.push_str(&self.render_node(*child, false));
                    }
                    rendered_first = true;
                }
            }
            if !rendered_first {
                if !backrefs.is_empty() {
                    content.push_str("<p class=\"orionml-footnote-backrefs\">");
                    content.push_str(&backrefs);
                    content.push_str("</p>\n");
                }
                for child in &children {
                    content.push_str(&self.render_node(*child, false));
                }
            }
            items.push_str(&format!(
                "<li id=\"{}\">{}</li>\n",
                entry.target_id, content
            ));
        }
        if items.is_empty() {
            return String::new();
        }
        format!(
            "<section class=\"orionml-footnotes\" role=\"doc-endnotes\">\n<hr>\n<ol>\n{items}</ol>\n</section>\n"
        )
    }
}

fn render_backrefs(ref_ids: &[String]) -> String {
    let multiple = ref_ids.len() > 1;
    ref_ids
        .iter()
        .enumerate()
        .map(|(index, id)| {
            let label = if multiple {
                format!("Back to reference {}", index + 1)
            } else {
                "Back to reference".to_string()
            };
            let marker = if multiple {
                format!("↑{}", index + 1)
            } else {
                "↑".to_string()
            };
            format!(
                "<a class=\"orionml-footnote-backref\" href=\"#{id}\" role=\"doc-backlink\" aria-label=\"{label}\">{marker}</a>"
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}
