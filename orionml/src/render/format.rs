//! Formatting helpers for the HTML renderer.

use crate::env::RuntimeField;

mod content;
mod diagnostics;

pub(super) use content::{
    CodeTemplateMeta, render_code_block, render_code_template, render_math_block, render_mermaid,
};
pub(super) use diagnostics::{render_diagnostic, render_error, render_named_problem, slugify};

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
