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

pub(super) use crate::url::{is_safe_link_url as is_safe_url, normalize_url};

/// Renders an ordinary link (including autolinks).
pub(super) fn render_link(children: &str, target: &str, title: Option<&str>) -> String {
    let safe = is_safe_url(target);
    let external = safe && is_external(target);
    let mut out = String::from("<a");
    if external {
        out.push_str(" class=\"orionml-external\"");
    }
    if safe {
        out.push_str(" href=\"");
        out.push_str(&escape_attribute(&normalize_url(target)));
        out.push('"');
    }
    if let Some(title) = title {
        out.push_str(" title=\"");
        out.push_str(&escape_attribute(title));
        out.push('"');
    }
    out.push('>');
    if external && !children.is_empty() {
        out.push_str("<span class=\"orionml-external__text\">");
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
    let mut out = String::from("<img");
    if is_safe_url(target) {
        let src = escape_attribute(&normalize_url(target));
        out.push_str(" src=\"");
        out.push_str(&src);
        out.push('"');
    }
    out.push_str(" alt=\"");
    out.push_str(&escape_attribute(alt));
    out.push('"');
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
        "orionml-math orionml-math--display"
    } else {
        "orionml-math orionml-math--inline"
    };
    format!(
        "<span class=\"{class}\" data-orionml-tex=\"{}\">{}</span>",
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

