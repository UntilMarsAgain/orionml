//! Code, diagram and formula formatting.

use super::{escape_attribute, escape_text, normalize_url};

/// Renders a fenced code block.
pub(crate) fn render_code_block(language: Option<&str>, content: &str) -> String {
    let class = language
        .filter(|language| !language.is_empty())
        .map(|language| format!(" class=\"language-{}\"", escape_attribute(language)))
        .unwrap_or_default();
    format!("<pre><code{class}>{}</code></pre>\n", escape_text(content))
}

/// Metadata for rendering a `::code` template block.
pub(crate) struct CodeTemplateMeta<'a> {
    pub(crate) language: &'a str,
    pub(crate) lines: Option<bool>,
    pub(crate) line_start: Option<usize>,
    pub(crate) highlight: Option<&'a str>,
    pub(crate) fold: Option<bool>,
    pub(crate) source: Option<&'a str>,
    pub(crate) source_text: &'a str,
    pub(crate) content: &'a str,
}

/// Renders a `::code` block with optional line-number hints, folding and a
/// source link.
pub(crate) fn render_code_template(meta: &CodeTemplateMeta<'_>) -> String {
    let mut pre_attrs = String::from(" class=\"orionml-template-code\"");
    if let Some(lines) = meta.lines {
        pre_attrs.push_str(" data-orionml-lines=\"");
        pre_attrs.push_str(if lines { "on" } else { "off" });
        pre_attrs.push('"');
    }
    if let Some(start) = meta.line_start {
        pre_attrs.push_str(&format!(" data-orionml-line-start=\"{start}\""));
    }
    if let Some(highlight) = meta.highlight {
        pre_attrs.push_str(" data-orionml-highlight=\"");
        pre_attrs.push_str(&escape_attribute(highlight));
        pre_attrs.push('"');
    }
    let code_attrs = if meta.language.is_empty() {
        String::new()
    } else {
        format!(" class=\"language-{}\"", escape_attribute(meta.language))
    };
    let pre = format!(
        "<pre{pre_attrs}><code{code_attrs}>{}</code></pre>\n",
        escape_text(meta.content)
    );

    let wrapper = meta.source.is_some() || meta.fold.is_some();
    if !wrapper {
        return pre;
    }
    let mut out = String::new();
    out.push_str("<figure class=\"orionml-code\">\n");
    if let Some(open) = meta.fold {
        out.push_str("<details class=\"orionml-code__fold\"");
        if open {
            out.push_str(" open=\"open\"");
        }
        out.push_str(
            "><summary class=\"orionml-code__summary\"><span class=\"orionml-code__title\">Code</span><span class=\"orionml-code__actions\">",
        );
        if let Some(source) = meta.source {
            push_source_link(&mut out, source, meta.source_text);
        }
        out.push_str(
            "<span class=\"orionml-code__toggle\"><span class=\"orionml-code__toggle-closed\">Show code</span><span class=\"orionml-code__toggle-open\">Hide code</span></span></span></summary>\n",
        );
        out.push_str(&pre);
        out.push_str("</details>\n");
    } else if let Some(source) = meta.source {
        out.push_str(
            "<figcaption class=\"orionml-code__head\"><span class=\"orionml-code__title\">Code</span>",
        );
        push_source_link(&mut out, source, meta.source_text);
        out.push_str("</figcaption>\n");
        out.push_str(&pre);
    }
    out.push_str("</figure>\n");
    out
}

fn push_source_link(out: &mut String, source: &str, source_text: &str) {
    out.push_str("<a class=\"orionml-code__source\" href=\"");
    out.push_str(&escape_attribute(&normalize_url(source)));
    out.push_str("\" target=\"_blank\" rel=\"noopener noreferrer\">");
    out.push_str(&escape_text(source_text));
    out.push_str("</a>");
}

/// Renders a `::mermaid` diagram source block.
pub(crate) fn render_mermaid(source: &str) -> String {
    format!(
        "<div class=\"orionml-diagram\">\n<pre class=\"orionml-mermaid\" data-orionml-source=\"{}\">{}</pre>\n</div>\n",
        escape_attribute(source),
        escape_text(source)
    )
}

/// Renders a `::math` display formula block.
pub(crate) fn render_math_block(tex: &str) -> String {
    format!(
        "<div class=\"orionml-math orionml-math--display\" data-orionml-tex=\"{}\">{}</div>\n",
        escape_attribute(tex),
        escape_text(tex)
    )
}
