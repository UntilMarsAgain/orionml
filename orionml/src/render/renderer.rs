//! Core renderer walk over expanded tree nodes.

use std::cell::RefCell;
use std::rc::Rc;

use indextree::NodeId;

use crate::parser::Parser;
use crate::syntax::ast::{DiagnosticKind, Node, TableAlignment};
use crate::syntax::tree::Tree;

use super::footnotes::FootnoteState;
use super::format::{
    CodeTemplateMeta, escape_attribute, escape_text, render_code_block, render_code_template,
    render_diagnostic, render_error, render_image, render_link, render_math, render_math_block,
    render_mermaid, render_runtime, wrap,
};
use super::link::LinkResolver;
use super::link_refs::LinkDefinitions;
use super::state::{RenderRecursion, RenderState, VariantScope};
use super::variants;
use super::{Features, elements};

pub(super) struct Renderer<'tree, 'links> {
    pub(super) tree: &'tree Tree,
    pub(super) links: Option<&'links dyn LinkResolver>,
    pub(super) parser: Option<&'links Parser>,
    pub(super) state: Rc<RefCell<RenderState>>,
    pub(super) recursion: Rc<RenderRecursion>,
    pub(super) max_render_depth: usize,
    pub(super) footnotes: RefCell<FootnoteState>,
    pub(super) footnote_placeholders: RefCell<Vec<String>>,
    pub(super) link_definitions: LinkDefinitions,
    pub(super) footnote_namespace: String,
}

impl<'tree, 'links> Renderer<'tree, 'links> {
    pub(super) fn new(
        tree: &'tree Tree,
        links: Option<&'links dyn LinkResolver>,
        parser: Option<&'links Parser>,
        state: Rc<RefCell<RenderState>>,
        recursion: Rc<RenderRecursion>,
        max_render_depth: usize,
        footnote_namespace: String,
    ) -> Self {
        Self {
            tree,
            links,
            parser,
            state,
            recursion,
            max_render_depth,
            footnotes: RefCell::new(FootnoteState::new(tree)),
            footnote_placeholders: RefCell::new(Vec::new()),
            link_definitions: LinkDefinitions::new(tree),
            footnote_namespace,
        }
    }

    pub(super) fn render_children(&self, parent: NodeId, inline: bool) -> String {
        let mut out = String::new();
        for child in parent.children(&self.tree.arena) {
            out.push_str(&self.render_node(child, inline));
        }
        out
    }

    pub(super) fn render_node(&self, id: NodeId, inline: bool) -> String {
        let Some(node) = self.tree.arena.get(id) else {
            return String::new();
        };
        match node.get() {
            Node::Root => self.render_children(id, false),
            Node::Paragraph => {
                let inner = self.render_children(id, true);
                if inner.is_empty() {
                    String::new()
                } else {
                    format!("<p>{inner}</p>\n")
                }
            }
            Node::Text { content } => escape_text(content),
            Node::Code { content } => format!("<code>{}</code>", escape_text(content)),
            Node::Emphasis => wrap("em", self.render_children(id, true)),
            Node::Strong => wrap("strong", self.render_children(id, true)),
            Node::Strikethrough => wrap("s", self.render_children(id, true)),
            Node::Highlight => wrap("mark", self.render_children(id, true)),
            Node::Underline => wrap("u", self.render_children(id, true)),
            Node::Subscript => wrap("sub", self.render_children(id, true)),
            Node::Superscript => wrap("sup", self.render_children(id, true)),
            Node::Link { target, title } => {
                render_link(&self.render_children(id, true), target, title.as_deref())
            }
            Node::LinkReference {
                label,
                suffix,
                image,
            } => self.render_link_reference(id, label, suffix, *image),
            Node::Image { target, title, alt } => render_image(target, title.as_deref(), alt),
            Node::WikiLink { target } => self.render_wikilink(id, target),
            Node::Math { tex, display } => {
                self.record_feature(|features| features.math = true);
                render_math(tex, *display)
            }
            Node::FootnoteRef { label } => self
                .render_footnote_ref(label)
                .unwrap_or_else(|| format!("[^{}]", escape_text(label))),
            Node::Icon { name } => {
                self.record_feature(|features| features.icons = true);
                format!(
                    "<span class=\"orionml-icon\" data-lucide=\"{}\" aria-hidden=\"true\"></span>",
                    escape_attribute(name)
                )
            }
            Node::FootnoteDefinition { .. } | Node::LinkDefinition { .. } => String::new(),
            Node::FootnotePlaceholder => self.render_footnote_placeholder(),
            Node::Runtime { field } => render_runtime(*field),
            Node::HardBreak => "<br>\n".to_string(),
            Node::SoftBreak => "\n".to_string(),
            Node::Error { message, content } => {
                self.record_error(message.as_deref());
                render_error(message.as_deref(), content, inline)
            }
            Node::Diagnostic {
                kind,
                name,
                params,
                why,
                content,
            } => {
                self.record_diagnostic(*kind);
                render_diagnostic(
                    *kind,
                    name.as_deref(),
                    params,
                    why,
                    content.as_deref(),
                    inline,
                )
            }
            Node::Element {
                tag,
                attrs,
                inline: element_inline,
            } => {
                let rendered = elements::render_element(self, id, tag, attrs, *element_inline);
                if !inline && *element_inline && tag == "img" {
                    format!("{rendered}\n")
                } else {
                    rendered
                }
            }
            Node::InlineContent => {
                let inner = self.render_children(id, true);
                if inline || inner.is_empty() {
                    inner
                } else {
                    format!("{inner}\n")
                }
            }
            Node::Guard | Node::TemplateBoundary { .. } => self.render_children(id, inline),
            Node::Variants {
                control,
                group,
                default,
                class,
                bar_class,
                button_class,
                button_on_class,
                panel_class,
                panel_variant_class,
            } => variants::render_variants(
                self,
                id,
                *control,
                group,
                default,
                class.as_deref(),
                bar_class.as_deref(),
                button_class.as_deref(),
                button_on_class.as_deref(),
                panel_class.as_deref(),
                *panel_variant_class,
            ),
            Node::VariantPanel { .. } => self.render_children(id, false),
            Node::Heading { level } => self.render_heading(id, *level),
            Node::CodeBlock { language, content } => {
                if language.as_deref().is_some_and(|word| !word.is_empty()) {
                    self.record_feature(|features| features.highlight = true);
                }
                render_code_block(language.as_deref(), content)
            }
            Node::CodeTemplate {
                language,
                lines,
                line_start,
                highlight,
                fold,
                source,
                source_text,
                content,
            } => {
                if !language.is_empty() {
                    self.record_feature(|features| features.highlight = true);
                }
                render_code_template(&CodeTemplateMeta {
                    language,
                    lines: *lines,
                    line_start: *line_start,
                    highlight: highlight.as_deref(),
                    fold: *fold,
                    source: source.as_deref(),
                    source_text,
                    content,
                })
            }
            Node::Mermaid { source } => {
                self.record_feature(|features| features.mermaid = true);
                render_mermaid(source)
            }
            Node::MathBlock { tex } => {
                self.record_feature(|features| features.math = true);
                render_math_block(tex)
            }
            Node::Demo { content } => {
                self.record_feature(|features| features.highlight = true);
                // Expected behavior: `::demo` does not carry the expansion
                // lexical environment; its body is re-parsed standalone at
                // render time so template locals/body are intentionally hidden.
                // Its render state is isolated too, so resources, features,
                // diagnostics and slug counters cannot leak into the page.
                let asset_mode = self.state.borrow().asset_mode.clone();
                let demo_state = Rc::new(RefCell::new(RenderState::new(asset_mode)));
                let html = self.render_nested_with_state(content, "demo", None, demo_state);
                let code = html.trim();
                render_code_template(&CodeTemplateMeta {
                    language: "html",
                    lines: None,
                    line_start: None,
                    highlight: None,
                    fold: None,
                    source: None,
                    source_text: "View source",
                    content: code,
                })
            }
            Node::CssResource { content } => self.render_css_resource(content),
            Node::JsResource { content, once } => self.render_js_resource(content, *once),
            Node::Svg {
                source,
                extra_attrs,
            } => self.render_svg_node(source, extra_attrs, inline),
            Node::HtmlBlock {
                content,
                slots,
                js,
                once,
            } => self.render_html_block_node(content, slots, *js, *once),
            Node::BlockQuote => {
                let inner = self.render_children(id, false);
                format!("<blockquote>\n{inner}</blockquote>\n")
            }
            Node::List {
                ordered,
                start,
                tight,
            } => self.render_list(id, *ordered, *start, *tight),
            Node::ListItem { task } => self.render_list_item(id, false, *task),
            Node::HorizontalRule => "<hr>\n".to_string(),
            Node::Table { .. } => {
                let inner = self.render_children(id, false);
                format!("<table>\n{inner}</table>\n")
            }
            Node::TableHead => {
                let inner = self.render_children(id, false);
                format!("<thead>\n{inner}</thead>\n")
            }
            Node::TableBody => {
                let inner = self.render_children(id, false);
                format!("<tbody>\n{inner}</tbody>\n")
            }
            Node::TableRow => {
                let inner = self.render_children(id, false);
                format!("<tr>\n{inner}</tr>\n")
            }
            Node::TableCell { header, align } => {
                let tag = if *header { "th" } else { "td" };
                let style = match align {
                    Some(TableAlignment::Left) => " style=\"text-align:left\"",
                    Some(TableAlignment::Center) => " style=\"text-align:center\"",
                    Some(TableAlignment::Right) => " style=\"text-align:right\"",
                    Some(TableAlignment::None) | None => "",
                };
                let inner = self.render_children(id, true);
                format!("<{tag}{style}>{inner}</{tag}>\n")
            }
            Node::UnsegmentedDocument { content } | Node::UnexpandedBlock { content, .. } => {
                escape_text(content)
            }
        }
    }

    fn record_feature(&self, update: impl FnOnce(&mut Features)) {
        update(&mut self.state.borrow_mut().features);
    }

    fn record_error(&self, message: Option<&str>) {
        let unknown = message
            .is_some_and(|message| message.starts_with("no expander registered for template `"));
        let mut state = self.state.borrow_mut();
        if unknown {
            state.problems.unknown += 1;
        } else {
            state.problems.misused += 1;
        }
    }

    fn record_diagnostic(&self, kind: DiagnosticKind) {
        let mut state = self.state.borrow_mut();
        match kind {
            DiagnosticKind::Unknown => state.problems.unknown += 1,
            DiagnosticKind::Misused => state.problems.misused += 1,
        }
    }

    pub(super) fn record_misused(&self) {
        self.state.borrow_mut().problems.misused += 1;
    }

    pub(super) fn next_variant_sequence(&self) -> usize {
        let mut state = self.state.borrow_mut();
        state.variant_seq += 1;
        state.variant_seq
    }

    fn render_svg_node(
        &self,
        source: &str,
        extra_attrs: &[(String, String)],
        inline: bool,
    ) -> String {
        let sequence = {
            let mut state = self.state.borrow_mut();
            state.svg_seq += 1;
            state.svg_seq
        };
        let prefix = format!("orionml-svg-{sequence}-");
        let attrs: Vec<(&str, String)> = extra_attrs
            .iter()
            .map(|(key, value)| (key.as_str(), value.clone()))
            .collect();
        match crate::sanitize::sanitize_svg(source, &prefix, &attrs) {
            Ok(markup) => markup,
            Err(message) => {
                self.record_misused();
                render_error(Some(&message), source, inline)
            }
        }
    }

    pub(super) fn render_variant_panel(
        &self,
        group_id: &str,
        value: &str,
        panel_id: NodeId,
    ) -> String {
        let previous = self.state.borrow_mut().variant_scope.replace(VariantScope {
            group: group_id.to_string(),
            value: value.to_string(),
        });
        let out = self.render_children(panel_id, false);
        self.state.borrow_mut().variant_scope = previous;
        out
    }
}
