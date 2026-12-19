//! JavaScript escaping and `<script>` extraction from raw HTML.

use html5ever::serialize::{serialize, SerializeOpts, TraversalScope};
use html5ever::tendril::TendrilSink;
use html5ever::{local_name, ns, parse_fragment, ParseOpts, QualName};
use markup5ever_rcdom::{Handle, NodeData, RcDom, SerializableHandle};

use super::css::find_ci;

/// Replaces every ASCII-case-insensitive `</script` with `<\/script`,
/// preserving the original casing and all other characters.
pub fn escape_script_end(code: &str) -> String {
    const NEEDLE: &str = "</script";
    let mut out = String::with_capacity(code.len());
    let mut rest = code;
    while let Some(at) = find_ci(rest, NEEDLE) {
        out.push_str(&rest[..at]);
        out.push_str("<\\");
        out.push_str(&rest[at + 1..at + NEEDLE.len()]);
        rest = &rest[at + NEEDLE.len()..];
    }
    out.push_str(rest);
    out
}

/// Parses an HTML fragment with the HTML parser and removes every `<script>`
/// element. Returns `(remaining_html, extracted_script_text)`.
///
/// Script text is concatenated in document order with a trailing newline per
/// script element. Extraction uses the parser so comments, attributes and
/// similarly named elements such as `<scripture>` are never mistaken for tags.
pub fn take_scripts(html: &str) -> (String, String) {
    let dom = parse_fragment(
        RcDom::default(),
        ParseOpts::default(),
        QualName::new(None, ns!(html), local_name!("body")),
        Vec::new(),
        true,
    )
    .from_utf8()
    .one(html.as_bytes());

    let mut scripts = String::new();
    let mut stack = vec![dom.document.clone()];
    while let Some(node) = stack.pop() {
        let mut children = node.children.borrow_mut();
        children.retain(|child| {
            let is_script = matches!(
                &child.data,
                NodeData::Element { name, .. } if &*name.local == "script"
            );
            if is_script {
                scripts.push_str(&text_content(child));
                scripts.push('\n');
            }
            !is_script
        });
        for child in children.iter().rev() {
            stack.push(child.clone());
        }
    }

    let mut bytes = Vec::new();
    serialize(
        &mut bytes,
        &SerializableHandle::from(dom.document),
        SerializeOpts {
            traversal_scope: TraversalScope::ChildrenOnly(None),
            ..SerializeOpts::default()
        },
    )
    .expect("serializing to memory cannot fail");
    let remaining = String::from_utf8(bytes).expect("html5ever output is UTF-8");
    (remaining, scripts)
}

fn text_content(root: &Handle) -> String {
    let mut out = String::new();
    let mut stack = vec![root.clone()];
    while let Some(node) = stack.pop() {
        if let NodeData::Text { contents } = &node.data {
            out.push_str(&contents.borrow());
        }
        for child in node.children.borrow().iter().rev() {
            stack.push(child.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{escape_script_end, take_scripts};

    #[test]
    fn escapes_closing_script_preserving_case() {
        assert_eq!(
            escape_script_end("const s = \"</script>\";"),
            "const s = \"<\\/script>\";"
        );
        assert_eq!(
            escape_script_end("const s = \"</SCRIPT>\";"),
            "const s = \"<\\/SCRIPT>\";"
        );
        assert_eq!(escape_script_end("a</scriptx>b"), "a<\\/scriptx>b");
    }

    #[test]
    fn extracts_scripts_using_the_html_parser() {
        let (html, js) = take_scripts("<p>x</p><script>a()</script><scripture>y</scripture>");
        assert!(html.contains("<p>x</p>"), "{html}");
        assert!(html.contains("<scripture>y</scripture>"), "{html}");
        assert_eq!(js, "a()\n");
        assert_eq!(take_scripts("<!-- <script>x</script> -->").1, "");
    }
}
