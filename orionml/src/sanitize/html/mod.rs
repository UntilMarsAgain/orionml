//! Whitelist HTML sanitization backed by html5ever and ammonia.
//!
//! The sanitizer parses the input with the HTML5 parser, lifts `<markdown>`
//! slots out first, rebuilds the skeleton through the whitelist, substitutes
//! rendered slots, rebuilds once more, and finally adds `rel="noopener
//! noreferrer"` to links that open a new window.

use std::collections::HashSet;

use ammonia::{Builder, UrlRelative};
use html5ever::serialize::{serialize, SerializeOpts, TraversalScope};
use html5ever::tendril::TendrilSink;
use html5ever::{local_name, ns, Attribute, ParseOpts, QualName};
use markup5ever_rcdom::{Handle, NodeData, RcDom, SerializableHandle};

mod markdown;
mod rules;

use markdown::lift_markdown;

/// Sanitizes an HTML fragment. `render_markdown` renders each lifted
/// `<markdown>` slot and receives the slot body unchanged.
pub fn sanitize(source: &str, render_markdown: &dyn Fn(&str) -> String) -> String {
    let (skeleton, slots) = lift_markdown(source);
    let skeleton = purify(&skeleton, true);

    let mut expanded = String::with_capacity(skeleton.len() + 64);
    let mut rest = skeleton.as_str();
    while let Some(at) = rest.find("<mdpp-markdown ") {
        expanded.push_str(&rest[..at]);
        let tail = &rest[at..];
        let index = read_marker(tail).and_then(|i| slots.get(i));
        let Some(body) = index else {
            expanded.push_str("<mdpp-markdown ");
            rest = &tail["<mdpp-markdown ".len()..];
            continue;
        };
        expanded.push_str(&render_markdown(body));
        let end = tail.find('>').map(|i| i + 1).unwrap_or(tail.len());
        rest = &tail[end..];
    }
    expanded.push_str(rest);

    let cleaned = purify(&expanded, false);
    add_noopener(&cleaned)
}

/// Sanitizes HTML while dropping `<markdown>` slots.
pub fn sanitize_without_markdown(source: &str) -> String {
    sanitize(source, &|_| String::new())
}

fn purify(source: &str, allow_marker: bool) -> String {
    let mut builder = Builder::default();
    builder
        .tags(rules::tags(allow_marker))
        .tag_attributes(rules::attributes(allow_marker))
        .generic_attributes(HashSet::new())
        .url_schemes(["http", "https", "mailto"].into_iter().collect())
        .url_relative(UrlRelative::PassThrough)
        .link_rel(None)
        .clean_content_tags(rules::clean_content())
        .strip_comments(true)
        .attribute_filter(rules::filter_attribute);
    builder.clean(source).to_string()
}

fn read_marker(tail: &str) -> Option<usize> {
    let rest = tail.strip_prefix("<mdpp-markdown ")?;
    let rest = rest.strip_prefix("data-i=\"")?;
    let end = rest.find('"')?;
    rest[..end].parse().ok()
}

/// Adds `noopener noreferrer` to `<a target="_blank">` elements while keeping
/// existing `rel` tokens in their original order.
fn add_noopener(html: &str) -> String {
    if !html.contains("target=\"_blank\"") {
        return html.to_string();
    }
    let dom = html5ever::parse_document(RcDom::default(), ParseOpts::default())
        .from_utf8()
        .one(html.as_bytes());

    let mut stack = vec![dom.document.clone()];
    while let Some(node) = stack.pop() {
        if let NodeData::Element { name, attrs, .. } = &node.data {
            if &*name.local == "a" {
                let mut attrs = attrs.borrow_mut();
                let blank = attrs
                    .iter()
                    .any(|attr| &*attr.name.local == "target" && &*attr.value == "_blank");
                if blank {
                    adjust_rel(&mut attrs);
                }
            }
        }
        for child in node.children.borrow().iter() {
            stack.push(child.clone());
        }
    }

    let body = body_of(&dom.document).unwrap_or_else(|| dom.document.clone());
    let mut bytes = Vec::new();
    serialize(
        &mut bytes,
        &SerializableHandle::from(body),
        SerializeOpts {
            traversal_scope: TraversalScope::ChildrenOnly(None),
            ..SerializeOpts::default()
        },
    )
    .expect("serializing to memory cannot fail");
    String::from_utf8(bytes).expect("html5ever output is UTF-8")
}

fn adjust_rel(attrs: &mut Vec<Attribute>) {
    let Some(index) = attrs.iter().position(|attr| &*attr.name.local == "rel") else {
        attrs.push(Attribute {
            name: QualName::new(None, ns!(html), local_name!("rel")),
            value: "noopener noreferrer".into(),
        });
        return;
    };
    let mut tokens: Vec<String> = attrs[index]
        .value
        .split_whitespace()
        .map(str::to_string)
        .collect();
    for wanted in ["noopener", "noreferrer"] {
        if !tokens
            .iter()
            .any(|token| token.eq_ignore_ascii_case(wanted))
        {
            tokens.push(wanted.to_string());
        }
    }
    attrs[index].value = tokens.join(" ").into();
}

fn body_of(document: &Handle) -> Option<Handle> {
    let mut stack = vec![document.clone()];
    while let Some(node) = stack.pop() {
        if let NodeData::Element { name, .. } = &node.data {
            if &*name.local == "body" {
                return Some(node);
            }
        }
        for child in node.children.borrow().iter() {
            stack.push(child.clone());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::sanitize;

    fn clean(source: &str) -> String {
        sanitize(source, &|body| format!("<em>{body}</em>"))
    }

    #[test]
    fn whitelist_drops_unsafe_tags_attributes_and_urls() {
        for source in [
            "<style>body{display:none}</style>",
            "<svg><script>alert(1)</script></svg>",
            "<math><mtext><script>alert(1)</script></mtext></math>",
            "<object data=\"x\"></object>",
            "<form action=\"/x\"><input name=\"a\"></form>",
        ] {
            let html = clean(source);
            assert!(!html.contains("alert"), "{source}: {html}");
            assert!(!html.contains("<svg"), "{source}: {html}");
            assert!(!html.contains("display:none"), "{source}: {html}");
        }
        let html = clean(r#"<p onclick="x()" data-x="1" id="y" style="color:red">字</p>"#);
        assert!(html.contains("字"), "{html}");
        for dropped in ["onclick", "data-x", "id=", "style="] {
            assert!(!html.contains(dropped), "{html}");
        }
        for source in [
            r#"<a href="javascript:alert(1)">点</a>"#,
            "<a href=\"java\nscript:alert(1)\">点</a>",
            r#"<a href=" javascript:alert(1)">点</a>"#,
            r#"<a href="vbscript:msgbox(1)">点</a>"#,
            r#"<a href="data:text/html,x">点</a>"#,
        ] {
            assert!(!clean(source).contains("href"), "{source}");
        }
    }

    #[test]
    fn keeps_safe_markup_and_adds_noopener_for_blank_targets() {
        let html = clean(
            r#"<table><tr><th scope="col">甲</th><td colspan="2">乙</td></tr></table>
               <ul><li>一</li></ul><blockquote cite="/src"><p>引</p></blockquote>
               <details open><summary>细</summary><p>内</p></details>"#,
        );
        for needle in [
            "<table>",
            r#"<th scope="col">"#,
            r#"<td colspan="2">"#,
            "<li>一</li>",
            "<details open",
        ] {
            assert!(html.contains(needle), "missing {needle}: {html}");
        }
        let blank = clean(r#"<a href="https://example.com" target="_blank" rel="nofollow">外</a>"#);
        assert!(blank.contains("nofollow"), "{blank}");
        assert!(blank.contains("noopener"), "{blank}");
        assert!(blank.contains("noreferrer"), "{blank}");
        assert!(blank.contains("rel=\""), "{blank}");
    }

    #[test]
    fn markdown_slots_are_rendered_and_cleaned_again() {
        let html = clean("<div><markdown>**粗**</markdown></div>");
        assert!(
            html.contains("<em>**粗**</em>") || html.contains("<markdown>"),
            "{html}"
        );
        let html = sanitize("<div><markdown>**粗**</markdown></div>", &|body| {
            format!("<strong>{}</strong>", body.trim_matches('*'))
        });
        assert!(html.contains("<strong>粗</strong>"), "{html}");
        assert!(html.contains("<div>"), "{html}");
        let unclosed = clean("<p>前</p><markdown>后面");
        assert!(
            unclosed.contains("前") && unclosed.contains("后面"),
            "{unclosed}"
        );
    }

    #[test]
    fn malformed_markup_and_void_elements_follow_html_rules() {
        let html = clean("<b>粗<p>段落</b>后面<br><img src=\"x.png\">");
        assert!(html.contains("<b>"), "{html}");
        assert!(html.contains("</b>"), "{html}");
        assert!(html.contains("<br>") && !html.contains("</br>"), "{html}");
        assert!(!html.contains("</img>"), "{html}");
    }
}
