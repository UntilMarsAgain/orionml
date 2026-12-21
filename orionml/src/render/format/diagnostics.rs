//! Diagnostic and error box formatting.

use crate::syntax::ast::DiagnosticKind;

use super::escape_text;

/// Renders a named internal diagnostic box used by nested-render limits.
pub(crate) fn render_named_problem(name: &str, why: &str) -> String {
    format!(
        "<div class=\"orionml-template orionml-template--problem\">\n<p class=\"orionml-template__head\"><span class=\"orionml-template__badge\">Block usage problem</span><code class=\"orionml-template__name\">{}</code></p>\n<p class=\"orionml-template__why\">{}</p>\n</div>\n",
        escape_text(name),
        escape_text(why)
    )
}

/// Generates a heading slug from its plain-text content.
pub(crate) fn slugify(text: &str) -> String {
    let mut slug = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                slug.push(lower);
            }
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        "section".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Renders an error node in its inline or block form according to its
/// position in the tree.
pub(crate) fn render_error(message: Option<&str>, content: &str, inline: bool) -> String {
    if inline {
        let mut text = String::from("Inline content problem");
        let reason = message
            .filter(|message| !message.is_empty())
            .unwrap_or(content);
        if !reason.is_empty() {
            text.push_str(": ");
            text.push_str(reason);
        }
        format!(
            "<span class=\"orionml-inline-error\">{}</span>",
            escape_text(&text)
        )
    } else {
        let why = message.unwrap_or("");
        let mut out = String::new();
        out.push_str("<div class=\"orionml-template orionml-template--problem\">\n");
        out.push_str("<p class=\"orionml-template__head\"><span class=\"orionml-template__badge\">Block usage problem</span></p>\n");
        out.push_str(&format!(
            "<p class=\"orionml-template__why\">{}</p>\n",
            escape_text(why)
        ));
        if !content.is_empty() {
            out.push_str(&format!(
                "<pre><code>{}</code></pre>\n",
                escape_text(content)
            ));
        }
        out.push_str("</div>\n");
        out
    }
}

/// Renders a structured block diagnostic or an inline error span.
pub(crate) fn render_diagnostic(
    kind: DiagnosticKind,
    name: Option<&str>,
    params: &[(String, String)],
    why: &str,
    content: Option<&str>,
    inline: bool,
) -> String {
    if inline {
        let _ = (kind, content);
        let mut text = String::from("Inline content problem");
        if let Some(name) = name.filter(|name| !name.is_empty()) {
            text.push_str(": ");
            text.push_str(name);
        }
        if !why.is_empty() {
            if text.contains(": ") {
                text.push_str(". ");
            } else {
                text.push_str(": ");
            }
            text.push_str(why);
        }
        return format!(
            "<span class=\"orionml-inline-error\">{}</span>",
            escape_text(&text)
        );
    }

    let (badge, class) = match kind {
        DiagnosticKind::Unknown => ("Unknown block", "orionml-template--unknown"),
        DiagnosticKind::Misused => ("Block usage problem", "orionml-template--problem"),
    };
    let mut out = format!("<div class=\"orionml-template {class}\">\n");
    out.push_str("<p class=\"orionml-template__head\"><span class=\"orionml-template__badge\">");
    out.push_str(badge);
    out.push_str("</span>");
    if let Some(name) = name.filter(|name| !name.is_empty()) {
        out.push_str("<code class=\"orionml-template__name\">");
        out.push_str(&escape_text(name));
        out.push_str("</code>");
    }
    for (key, value) in params {
        out.push_str("<code class=\"orionml-template__param\">");
        if value.is_empty() {
            out.push_str(&escape_text(key));
        } else {
            out.push_str(&escape_text(&format!("{key}={value}")));
        }
        out.push_str("</code>");
    }
    out.push_str("</p>\n");
    out.push_str(&format!(
        "<p class=\"orionml-template__why\">{}</p>\n",
        escape_text(why)
    ));
    if let Some(content) = content.filter(|content| !content.is_empty()) {
        out.push_str("<pre><code>");
        out.push_str(&escape_text(content));
        out.push_str("</code></pre>\n");
    }
    out.push_str("</div>\n");
    out
}
