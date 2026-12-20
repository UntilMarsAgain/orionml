//! JavaScript escaping and `<script>` extraction from raw HTML.

use html5ever::serialize::{SerializeOpts, TraversalScope, serialize};
use html5ever::tendril::TendrilSink;
use html5ever::{ParseOpts, QualName, local_name, ns, parse_fragment};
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

/// Parses an HTML fragment with the HTML parser and removes inline `<script>`
/// elements, leaving external `src=` scripts in place. Returns
/// `(remaining_html, extracted_script_text)`.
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
    take_scripts_from_node(&dom.document, &mut scripts);

    let root = fragment_root(&dom.document);
    let mut bytes = Vec::new();
    serialize(
        &mut bytes,
        &SerializableHandle::from(root),
        SerializeOpts {
            traversal_scope: TraversalScope::ChildrenOnly(None),
            ..SerializeOpts::default()
        },
    )
    .expect("serializing to memory cannot fail");
    let remaining = String::from_utf8(bytes).expect("html5ever output is UTF-8");
    (remaining, scripts)
}

/// Returns the element wrapping a parsed fragment's nodes, so serializing its
/// children emits the fragment itself rather than a synthetic `<html>` root.
fn fragment_root(document: &Handle) -> Handle {
    for child in document.children.borrow().iter() {
        if let NodeData::Element { name, .. } = &child.data
            && &*name.local == "html"
        {
            return child.clone();
        }
    }
    document.clone()
}

/// Walks the DOM in document order, removing inline `<script>` elements and
/// appending their text to `scripts`. External scripts (`src=`) are left in
/// place because their source cannot be represented as inline script text.
fn take_scripts_from_node(node: &Handle, scripts: &mut String) {
    let mut index = 0usize;
    loop {
        let child = {
            let children = node.children.borrow();
            if index >= children.len() {
                break;
            }
            children[index].clone()
        };
        let is_script = matches!(
            &child.data,
            NodeData::Element { name, .. } if &*name.local == "script"
        );
        if is_script {
            let external = match &child.data {
                NodeData::Element { attrs, .. } => attrs
                    .borrow()
                    .iter()
                    .any(|attr| &*attr.name.local == "src"),
                _ => false,
            };
            if external {
                index += 1;
            } else {
                scripts.push_str(&text_content(&child));
                scripts.push('\n');
                node.children.borrow_mut().remove(index);
            }
        } else {
            take_scripts_from_node(&child, scripts);
            index += 1;
        }
    }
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

    #[test]
    fn extracts_nested_scripts_in_document_order() {
        let (html, js) = take_scripts(
            "<script>a()</script><div><script>b()</script></div><script>c()</script>",
        );
        assert_eq!(js, "a()\nb()\nc()\n");
        assert!(!html.contains("<script"), "{html}");
        assert!(html.contains("<div></div>"), "{html}");
    }

    #[test]
    fn keeps_fragments_unwrapped_and_preserves_external_scripts() {
        let (html, js) = take_scripts(
            "<div>x</div><script src=\"https://example.com/a.js\"></script>",
        );
        assert_eq!(js, "");
        assert!(!html.contains("<html"), "{html}");
        assert!(html.contains("<div>x</div>"), "{html}");
        assert!(
            html.contains("<script src=\"https://example.com/a.js\"></script>"),
            "{html}"
        );
    }
}
