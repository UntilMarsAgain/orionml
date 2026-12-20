//! Formatting helpers for the HTML renderer.

use crate::env::RuntimeField;
use crate::syntax::ast::DiagnosticKind;

/// Wraps rendered children in an attribute-less element.
pub(super) fn wrap(tag: &str, inner: String) -> String {
    format!("<{tag}>{inner}</{tag}>")
}

/// Renders an ordinary link (including autolinks).
pub(super) fn render_link(children: &str, target: &str, title: Option<&str>) -> String {
    let external = is_external(target);
    let href = escape_attribute(&normalize_url(target));
    let mut out = String::from("<a");
    if external {
        out.push_str(" class=\"mdpp-external\"");
    }
    out.push_str(" href=\"");
    out.push_str(&href);
    out.push('"');
    if let Some(title) = title {
        out.push_str(" title=\"");
        out.push_str(&escape_attribute(title));
        out.push('"');
    }
    out.push('>');
    if external && !children.is_empty() {
        out.push_str("<span class=\"mdpp-external__text\">");
        out.push_str(children);
        out.push_str("</span>");
    } else {
        out.push_str(children);
    }
    out.push_str("</a>");
    out
}

/// Renders an image.
pub(super) fn render_image(target: &str, title: Option<&str>, alt: &str) -> String {
    let src = escape_attribute(&normalize_url(target));
    let mut out = format!("<img src=\"{src}\" alt=\"{}\"", escape_attribute(alt));
    if let Some(title) = title {
        out.push_str(" title=\"");
        out.push_str(&escape_attribute(title));
        out.push('"');
    }
    out.push('>');
    out
}

/// Renders a browser runtime placeholder as a DOM marker to be filled by the
/// default JavaScript. Time fields use a semantic `<time>` element; other
/// runtime fields use an empty `<span>`.
pub(super) fn render_runtime(field: RuntimeField) -> String {
    use RuntimeField::*;
    let live_time = match field {
        DateTimeUtc => Some(("utc", "datetime")),
        DateTimeLocal => Some(("local", "datetime")),
        DateUtc => Some(("utc", "date")),
        DateLocal => Some(("local", "date")),
        TimeUtc => Some(("utc", "time")),
        TimeLocal => Some(("local", "time")),
        _ => None,
    };
    if let Some((zone, format)) = live_time {
        return format!(
            "<time data-orionml-now=\"{zone}\" data-orionml-format=\"{format}\"></time>"
        );
    }
    let path = match field {
        TimezoneName => "timezone.name",
        TimezoneOffset => "timezone.offset",
        Locale => "locale",
        Platform => "platform",
        UserAgent => "userAgent",
        Mode => "mode",
        InitializedDateTimeUtc => "initialized.datetime.utc",
        InitializedDateTimeLocal => "initialized.datetime.local",
        InitializedDateUtc => "initialized.date.utc",
        InitializedDateLocal => "initialized.date.local",
        InitializedTimeUtc => "initialized.time.utc",
        InitializedTimeLocal => "initialized.time.local",
        InitializedTimestamp => "initialized.timestamp",
        InitializedTimestampMs => "initialized.timestampMs",
        _ => field
            .name()
            .strip_prefix("runtime.")
            .unwrap_or(field.name()),
    };
    format!("<span data-orionml-runtime=\"{path}\"></span>")
}

/// Renders a math node; the front-end math library handles typesetting.
pub(super) fn render_math(tex: &str, display: bool) -> String {
    let class = if display {
        "mdpp-math mdpp-math--display"
    } else {
        "mdpp-math mdpp-math--inline"
    };
    format!(
        "<span class=\"{class}\" data-mdpp-tex=\"{}\">{}</span>",
        escape_attribute(tex),
        escape_text(tex)
    )
}

/// Renders a fenced code block.
pub(super) fn render_code_block(language: Option<&str>, content: &str) -> String {
    let class = language
        .filter(|language| !language.is_empty())
        .map(|language| format!(" class=\"language-{}\"", escape_attribute(language)))
        .unwrap_or_default();
    format!("<pre><code{class}>{}</code></pre>\n", escape_text(content))
}

/// Metadata for rendering a `::code` template block.
pub(super) struct CodeTemplateMeta<'a> {
    pub(super) language: &'a str,
    pub(super) lines: Option<bool>,
    pub(super) line_start: Option<usize>,
    pub(super) highlight: Option<&'a str>,
    pub(super) fold: Option<bool>,
    pub(super) source: Option<&'a str>,
    pub(super) source_text: &'a str,
    pub(super) content: &'a str,
}

/// Renders a `::code` block with optional line-number hints, folding and a
/// source link.
pub(super) fn render_code_template(meta: &CodeTemplateMeta<'_>) -> String {
    let mut pre_attrs = String::from(" class=\"mdpp-template-code\"");
    if let Some(lines) = meta.lines {
        pre_attrs.push_str(" data-mdpp-lines=\"");
        pre_attrs.push_str(if lines { "on" } else { "off" });
        pre_attrs.push('"');
    }
    if let Some(start) = meta.line_start {
        pre_attrs.push_str(&format!(" data-mdpp-line-start=\"{start}\""));
    }
    if let Some(highlight) = meta.highlight {
        pre_attrs.push_str(" data-mdpp-highlight=\"");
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
    out.push_str("<figure class=\"mdpp-code\">\n");
    if let Some(open) = meta.fold {
        out.push_str("<details class=\"mdpp-code__fold\"");
        if open {
            out.push_str(" open=\"open\"");
        }
        out.push_str(
            "><summary class=\"mdpp-code__summary\"><span class=\"mdpp-code__title\">Code</span><span class=\"mdpp-code__actions\">",
        );
        if let Some(source) = meta.source {
            push_source_link(&mut out, source, meta.source_text);
        }
        out.push_str(
            "<span class=\"mdpp-code__toggle\"><span class=\"mdpp-code__toggle-closed\">Show code</span><span class=\"mdpp-code__toggle-open\">Hide code</span></span></span></summary>\n",
        );
        out.push_str(&pre);
        out.push_str("</details>\n");
    } else if let Some(source) = meta.source {
        out.push_str(
            "<figcaption class=\"mdpp-code__head\"><span class=\"mdpp-code__title\">Code</span>",
        );
        push_source_link(&mut out, source, meta.source_text);
        out.push_str("</figcaption>\n");
        out.push_str(&pre);
    }
    out.push_str("</figure>\n");
    out
}

fn push_source_link(out: &mut String, source: &str, source_text: &str) {
    out.push_str("<a class=\"mdpp-code__source\" href=\"");
    out.push_str(&escape_attribute(&normalize_url(source)));
    out.push_str("\" target=\"_blank\" rel=\"noopener noreferrer\">");
    out.push_str(&escape_text(source_text));
    out.push_str("</a>");
}

/// Renders a `::mermaid` diagram source block.
pub(super) fn render_mermaid(source: &str) -> String {
    format!(
        "<div class=\"mdpp-diagram\">\n<pre class=\"mdpp-mermaid\" data-mdpp-source=\"{}\">{}</pre>\n</div>\n",
        escape_attribute(source),
        escape_text(source)
    )
}

/// Renders a `::math` display formula block.
pub(super) fn render_math_block(tex: &str) -> String {
    format!(
        "<div class=\"mdpp-math mdpp-math--display\" data-mdpp-tex=\"{}\">{}</div>\n",
        escape_attribute(tex),
        escape_text(tex)
    )
}

/// Renders a named internal diagnostic box used by nested-render limits.
pub(super) fn render_named_problem(name: &str, why: &str) -> String {
    format!(
        "<div class=\"mdpp-template mdpp-template--problem\">\n<p class=\"mdpp-template__head\"><span class=\"mdpp-template__badge\">Block usage problem</span><code class=\"mdpp-template__name\">{}</code></p>\n<p class=\"mdpp-template__why\">{}</p>\n</div>\n",
        escape_text(name),
        escape_text(why)
    )
}

/// Generates a heading slug from its plain-text content.
pub(super) fn slugify(text: &str) -> String {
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
pub(super) fn render_error(message: Option<&str>, content: &str, inline: bool) -> String {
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
            "<span class=\"mdpp-inline-error\">{}</span>",
            escape_text(&text)
        )
    } else {
        let why = message.unwrap_or("");
        let mut out = String::new();
        out.push_str("<div class=\"mdpp-template mdpp-template--problem\">\n");
        out.push_str("<p class=\"mdpp-template__head\"><span class=\"mdpp-template__badge\">Block usage problem</span></p>\n");
        out.push_str(&format!(
            "<p class=\"mdpp-template__why\">{}</p>\n",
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
pub(super) fn render_diagnostic(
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
            "<span class=\"mdpp-inline-error\">{}</span>",
            escape_text(&text)
        );
    }

    let (badge, class) = match kind {
        DiagnosticKind::Unknown => ("Unknown block", "mdpp-template--unknown"),
        DiagnosticKind::Misused => ("Block usage problem", "mdpp-template--problem"),
    };
    let mut out = format!("<div class=\"mdpp-template {class}\">\n");
    out.push_str("<p class=\"mdpp-template__head\"><span class=\"mdpp-template__badge\">");
    out.push_str(badge);
    out.push_str("</span>");
    if let Some(name) = name.filter(|name| !name.is_empty()) {
        out.push_str("<code class=\"mdpp-template__name\">");
        out.push_str(&escape_text(name));
        out.push_str("</code>");
    }
    for (key, value) in params {
        out.push_str("<code class=\"mdpp-template__param\">");
        if value.is_empty() {
            out.push_str(&escape_text(key));
        } else {
            out.push_str(&escape_text(&format!("{key}={value}")));
        }
        out.push_str("</code>");
    }
    out.push_str("</p>\n");
    out.push_str(&format!(
        "<p class=\"mdpp-template__why\">{}</p>\n",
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

/// Whether a link target is an external link (`http://`, `https://`, `//`).
pub(super) fn is_external(target: &str) -> bool {
    target.starts_with("http://") || target.starts_with("https://") || target.starts_with("//")
}

/// Escapes text for HTML text content (`&`, `<`, `>`, `"`).
pub(super) fn escape_text(text: &str) -> String {
    html_escape::encode_double_quoted_attribute(text).into_owned()
}

/// Escapes an attribute value (`&`, `<`, `>`, `"`, `'`).
pub(super) fn escape_attribute(text: &str) -> String {
    html_escape::encode_quoted_attribute(text).into_owned()
}

/// Percent-encodes non-ASCII characters, spaces and control characters in a
/// URL, keeping existing `%XX` sequences untouched.
pub(super) fn normalize_url(url: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";

    fn push_percent(out: &mut String, byte: u8) {
        out.push('%');
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }

    let bytes = url.as_bytes();
    let mut out = String::with_capacity(url.len());
    let mut i = 0usize;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            out.push_str(&url[i..i + 3]);
            i += 3;
            continue;
        }
        if byte.is_ascii_control() || byte == b' ' {
            push_percent(&mut out, byte);
            i += 1;
            continue;
        }
        if byte.is_ascii() {
            out.push(byte as char);
            i += 1;
            continue;
        }
        let ch = url[i..].chars().next().expect("valid UTF-8");
        let mut buffer = [0u8; 4];
        for encoded in ch.encode_utf8(&mut buffer).as_bytes() {
            push_percent(&mut out, *encoded);
        }
        i += ch.len_utf8();
    }
    out
}
