//! Heading, list and wikilink rendering helpers for the renderer.

use indextree::NodeId;

use crate::syntax::ast::{Node, TaskStatus};

use super::Renderer;
use super::elements::valid_attribute_name;
use super::format::{
    escape_attribute, escape_text, is_safe_url, normalize_url, render_image, render_link, slugify,
};
use super::link::ResolvedLink;

fn render_task_checkbox(status: TaskStatus) -> String {
    match status {
        TaskStatus::Todo => {
            "<input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled>".to_string()
        }
        TaskStatus::Done => {
            "<input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled checked>"
                .to_string()
        }
        TaskStatus::Inapplicable => {
            "<input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled data-orionml-task=\"inapplicable\">"
                .to_string()
        }
    }
}

impl Renderer<'_, '_> {
    pub(super) fn render_heading(&self, id: NodeId, level: u8) -> String {
        let text = self.plain_text(id);
        let slug = self.unique_heading_slug(&text);
        let inner = self.render_children(id, true);
        format!(
            "<h{level} id=\"{}\">{inner}</h{level}>\n",
            escape_attribute(&slug)
        )
    }

    fn unique_heading_slug(&self, text: &str) -> String {
        let base = slugify(text);
        let mut state = self.state.borrow_mut();
        let slug_state = &mut state.heading_slugs;
        let mut count = *slug_state.counts.get(&base).unwrap_or(&0);
        let mut slug = if count == 0 {
            base.clone()
        } else {
            format!("{base}-{count}")
        };
        while slug_state.used.contains(&slug) {
            count += 1;
            slug = format!("{base}-{count}");
        }
        slug_state.used.insert(slug.clone());
        slug_state.counts.insert(base, count + 1);
        slug
    }

    fn plain_text(&self, id: NodeId) -> String {
        let Some(node) = self.tree.arena.get(id) else {
            return String::new();
        };
        match node.get() {
            Node::Text { content } | Node::Code { content } => content.clone(),
            Node::Image { alt, .. } => alt.clone(),
            Node::Svg { .. } => String::new(),
            Node::Runtime { field } => field.name().to_string(),
            Node::Math { tex, .. } => tex.clone(),
            Node::FootnoteRef { .. } | Node::Icon { .. } => String::new(),
            Node::HardBreak | Node::SoftBreak => " ".to_string(),
            Node::Error { content, .. } => content.clone(),
            Node::Diagnostic { why, content, .. } => {
                if !why.is_empty() {
                    why.clone()
                } else {
                    content.clone().unwrap_or_default()
                }
            }
            _ => {
                let mut out = String::new();
                for child in id.children(&self.tree.arena) {
                    out.push_str(&self.plain_text(child));
                }
                out
            }
        }
    }

    pub(super) fn render_list(
        &self,
        id: NodeId,
        ordered: bool,
        start: Option<u64>,
        tight: bool,
    ) -> String {
        let tag = if ordered { "ol" } else { "ul" };
        let start_attr = if ordered {
            start
                .filter(|start| *start != 1)
                .map(|start| format!(" start=\"{start}\""))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let contains_task = id.children(&self.tree.arena).any(|child| {
            matches!(
                self.tree.arena.get(child).map(|node| node.get()),
                Some(Node::ListItem { task: Some(_) })
            )
        });
        let class_attr = if contains_task {
            " class=\"contains-task-list\""
        } else {
            ""
        };
        let mut inner = String::new();
        for child in id.children(&self.tree.arena) {
            if let Some(Node::ListItem { task }) = self.tree.arena.get(child).map(|node| node.get())
            {
                inner.push_str(&self.render_list_item(child, tight, *task));
            } else {
                inner.push_str(&self.render_node(child, false));
            }
        }
        format!("<{tag}{start_attr}{class_attr}>\n{inner}</{tag}>\n")
    }

    pub(super) fn render_list_item(
        &self,
        id: NodeId,
        tight: bool,
        task: Option<TaskStatus>,
    ) -> String {
        let class_attr = match task {
            Some(TaskStatus::Inapplicable) => {
                " class=\"task-list-item task-list-item--inapplicable\""
            }
            Some(_) => " class=\"task-list-item\"",
            None => "",
        };
        let checkbox = task.map(render_task_checkbox).unwrap_or_default();
        let mut checkbox_placed = checkbox.is_empty();
        let mut inner = String::new();
        for child in id.children(&self.tree.arena) {
            let is_paragraph = matches!(
                self.tree.arena.get(child).map(|node| node.get()),
                Some(Node::Paragraph)
            );
            if !checkbox_placed && is_paragraph {
                let content = self.render_children(child, true);
                if tight {
                    inner.push_str(&checkbox);
                    if !content.is_empty() {
                        inner.push(' ');
                        inner.push_str(&content);
                    }
                } else {
                    inner.push_str("<p>");
                    inner.push_str(&checkbox);
                    if !content.is_empty() {
                        inner.push(' ');
                        inner.push_str(&content);
                    }
                    inner.push_str("</p>\n");
                }
                checkbox_placed = true;
                continue;
            }
            if !checkbox_placed {
                inner.push_str(&checkbox);
                if !inner.ends_with('\n') {
                    inner.push('\n');
                }
                checkbox_placed = true;
            }
            if tight && is_paragraph {
                inner.push_str(&self.render_children(child, true));
            } else {
                if tight && !inner.is_empty() && !inner.ends_with('\n') {
                    inner.push('\n');
                }
                inner.push_str(&self.render_node(child, false));
            }
        }
        if !checkbox_placed {
            inner.push_str(&checkbox);
        }
        if !tight && inner.contains('\n') {
            format!("<li{class_attr}>\n{inner}</li>\n")
        } else {
            format!("<li{class_attr}>{inner}</li>\n")
        }
    }

    pub(super) fn render_link_reference(
        &self,
        id: NodeId,
        label: &str,
        suffix: &str,
        image: bool,
    ) -> String {
        if let Some(definition) = self.link_definitions.get(label) {
            if image {
                let alt = self.plain_text(id);
                return render_image(&definition.target, definition.title.as_deref(), &alt);
            }
            let inner = self.render_children(id, true);
            return render_link(&inner, &definition.target, definition.title.as_deref());
        }
        let inner = self.render_children(id, true);
        let suffix = escape_text(suffix);
        if image {
            format!("![{inner}]{suffix}")
        } else {
            format!("[{inner}]{suffix}")
        }
    }

    pub(super) fn render_wikilink(&self, id: NodeId, target: &str) -> String {
        let display = self.render_children(id, true);
        let resolved = self.links.and_then(|resolver| resolver.resolve(target));

        match resolved {
            Some(ResolvedLink::Node(render)) => render(&display),
            Some(ResolvedLink::Link { url, attributes }) => {
                let mut classes: Vec<String> = vec!["orionml-wikilink".to_string()];
                let mut extra: Vec<(String, String)> = Vec::new();
                for (key, value) in attributes {
                    if key == "class" {
                        classes.extend(value.split_whitespace().map(str::to_string));
                    } else if valid_attribute_name(&key) && !key.eq_ignore_ascii_case("href") {
                        extra.push((key, value));
                    }
                }

                let mut out = String::from("<a class=\"");
                out.push_str(&escape_attribute(&classes.join(" ")));
                out.push_str("\" data-orionml-doc=\"");
                out.push_str(&escape_attribute(target));
                out.push('"');
                if is_safe_url(&url) {
                    out.push_str(" href=\"");
                    out.push_str(&escape_attribute(&normalize_url(&url)));
                    out.push('"');
                }
                for (key, value) in extra {
                    out.push(' ');
                    out.push_str(&key);
                    out.push_str("=\"");
                    out.push_str(&escape_attribute(&value));
                    out.push('"');
                }
                out.push('>');
                out.push_str(&display);
                out.push_str("</a>");
                out
            }
            None => {
                let doc = escape_attribute(target);
                format!(
                    "<a class=\"orionml-wikilink orionml-wikilink--missing\" data-orionml-doc=\"{doc}\" data-orionml-missing=\"true\">{display}</a>"
                )
            }
        }
    }
}
