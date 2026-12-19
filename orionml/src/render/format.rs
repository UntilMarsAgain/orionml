//! Formatting helpers for the HTML renderer.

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
        let mut text = String::from("行内内容有问题");
        let reason = message
            .filter(|message| !message.is_empty())
            .unwrap_or(content);
        if !reason.is_empty() {
            text.push('：');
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
        out.push_str("<p class=\"mdpp-template__head\"><span class=\"mdpp-template__badge\">块的用法有问题</span></p>\n");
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
