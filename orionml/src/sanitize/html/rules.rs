//! Whitelist rules for `::html` sanitization.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

/// Attributes accepted on every whitelisted element.
const COMMON: &[&str] = &["class", "title", "lang", "dir"];

/// Whitelisted tags and their per-tag attributes.
const RULES: &[(&str, &[&str])] = &[
    ("address", COMMON),
    ("article", COMMON),
    ("aside", COMMON),
    ("blockquote", &["class", "title", "lang", "dir", "cite"]),
    ("details", &["class", "title", "lang", "dir", "open"]),
    ("div", COMMON),
    ("dl", COMMON),
    ("dt", COMMON),
    ("dd", COMMON),
    ("figcaption", COMMON),
    ("figure", COMMON),
    ("footer", COMMON),
    ("hgroup", COMMON),
    ("header", COMMON),
    ("h1", COMMON),
    ("h2", COMMON),
    ("h3", COMMON),
    ("h4", COMMON),
    ("h5", COMMON),
    ("h6", COMMON),
    ("hr", COMMON),
    ("li", &["class", "title", "lang", "dir", "value"]),
    ("main", COMMON),
    ("nav", COMMON),
    (
        "ol",
        &["class", "title", "lang", "dir", "start", "reversed", "type"],
    ),
    ("p", COMMON),
    ("section", COMMON),
    ("summary", COMMON),
    ("ul", COMMON),
    (
        "a",
        &[
            "class", "title", "lang", "dir", "href", "target", "rel", "download",
        ],
    ),
    ("abbr", COMMON),
    ("b", COMMON),
    ("bdi", COMMON),
    ("bdo", COMMON),
    ("cite", COMMON),
    ("code", COMMON),
    ("data", &["class", "title", "lang", "dir", "value"]),
    (
        "del",
        &["class", "title", "lang", "dir", "cite", "datetime"],
    ),
    ("dfn", COMMON),
    ("em", COMMON),
    ("i", COMMON),
    (
        "ins",
        &["class", "title", "lang", "dir", "cite", "datetime"],
    ),
    ("kbd", COMMON),
    ("mark", COMMON),
    ("q", &["class", "title", "lang", "dir", "cite"]),
    ("rp", COMMON),
    ("rt", COMMON),
    ("ruby", COMMON),
    ("s", COMMON),
    ("samp", COMMON),
    ("small", COMMON),
    ("span", COMMON),
    ("strong", COMMON),
    ("sub", COMMON),
    ("sup", COMMON),
    ("time", &["class", "title", "lang", "dir", "datetime"]),
    ("u", COMMON),
    ("var", COMMON),
    ("wbr", COMMON),
    ("br", COMMON),
    ("caption", COMMON),
    ("col", &["class", "title", "lang", "dir", "span"]),
    ("colgroup", &["class", "title", "lang", "dir", "span"]),
    ("table", COMMON),
    ("tbody", COMMON),
    (
        "td",
        &[
            "class", "title", "lang", "dir", "colspan", "rowspan", "headers", "abbr",
        ],
    ),
    ("tfoot", COMMON),
    (
        "th",
        &[
            "class", "title", "lang", "dir", "colspan", "rowspan", "headers", "abbr", "scope",
        ],
    ),
    ("thead", COMMON),
    ("tr", COMMON),
    ("pre", COMMON),
    (
        "img",
        &[
            "class", "title", "lang", "dir", "src", "alt", "width", "height", "loading",
        ],
    ),
    ("picture", COMMON),
    (
        "source",
        &[
            "class", "title", "lang", "dir", "src", "srcset", "type", "media",
        ],
    ),
    (
        "track",
        &[
            "class", "title", "lang", "dir", "src", "kind", "srclang", "label",
        ],
    ),
    (
        "audio",
        &[
            "class", "title", "lang", "dir", "src", "controls", "loop", "muted", "preload",
        ],
    ),
    (
        "video",
        &[
            "class", "title", "lang", "dir", "src", "controls", "loop", "muted", "preload",
            "poster", "width", "height",
        ],
    ),
];

/// Marker element used to carry `<markdown>` slots through the first pass.
pub(super) const MARKER_TAG: &str = "mdpp-markdown";

/// Whitelisted tag names, optionally including the marker element.
pub(super) fn tags(allow_marker: bool) -> HashSet<&'static str> {
    let mut tags: HashSet<&'static str> = RULES.iter().map(|(tag, _)| *tag).collect();
    if allow_marker {
        tags.insert(MARKER_TAG);
    }
    tags
}

/// Per-tag attribute sets, optionally including the marker element.
pub(super) fn attributes(allow_marker: bool) -> HashMap<&'static str, HashSet<&'static str>> {
    let mut map: HashMap<&'static str, HashSet<&'static str>> = RULES
        .iter()
        .map(|(tag, rules)| (*tag, rules.iter().copied().collect()))
        .collect();
    if allow_marker {
        map.insert(MARKER_TAG, ["data-i"].into_iter().collect());
    }
    map
}

/// Tags whose entire subtree is discarded.
pub(super) fn clean_content() -> HashSet<&'static str> {
    [
        "script", "style", "link", "meta", "base", "object", "embed", "applet", "frame",
        "frameset", "noscript", "template", "form", "input", "button", "select", "option",
        "optgroup", "textarea", "label", "fieldset", "legend", "datalist", "output", "progress",
        "meter", "svg", "math", "canvas",
    ]
    .into_iter()
    .collect()
}

/// Final attribute value filter for URL-bearing and special attributes.
pub(super) fn filter_attribute<'a>(
    _element: &str,
    attribute: &str,
    value: &'a str,
) -> Option<Cow<'a, str>> {
    match attribute {
        "target" => matches!(value, "_blank" | "_self").then_some(Cow::Borrowed(value)),
        "srcset" => safe_srcset(value).then_some(Cow::Borrowed(value)),
        "cite" | "poster" | "download" => safe_url(value).then_some(Cow::Borrowed(value)),
        _ => Some(Cow::Borrowed(value)),
    }
}

fn safe_srcset(value: &str) -> bool {
    value.split(',').all(|candidate| {
        let url = candidate.split_whitespace().next().unwrap_or("");
        !url.is_empty() && safe_url(url)
    })
}

/// Allows `http`, `https`, `mailto` and protocol-relative/relative URLs.
///
/// Whitespace and control characters are removed before checking the scheme
/// so disguised values like `java\nscript:` are rejected.
pub(crate) fn safe_url(value: &str) -> bool {
    let probe: String = value
        .chars()
        .filter(|ch| !ch.is_whitespace() && !ch.is_control())
        .collect();
    let Some((scheme, _)) = probe.split_once(':') else {
        return true;
    };
    if scheme.contains(['/', '?', '#']) {
        return true;
    }
    let scheme = scheme.to_ascii_lowercase();
    matches!(scheme.as_str(), "http" | "https" | "mailto")
}

#[cfg(test)]
mod tests {
    use super::safe_url;

    #[test]
    fn url_scheme_check_strips_disguises() {
        assert!(safe_url("https://example.com/a"));
        assert!(safe_url("/relative"));
        assert!(safe_url("#frag"));
        assert!(safe_url("a/b:c"));
        assert!(!safe_url("javascript:alert(1)"));
        assert!(!safe_url("java\nscript:alert(1)"));
        assert!(!safe_url(" data:text/html,x"));
        assert!(!safe_url("vbscript:msgbox(1)"));
    }
}
