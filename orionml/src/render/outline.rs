//! Outline extraction from final rendered HTML.

use html5ever::tendril::TendrilSink;
use html5ever::{ParseOpts, QualName, local_name, ns, parse_fragment};
use markup5ever_rcdom::{Handle, NodeData, RcDom};

use super::Heading;

pub(super) fn outline_of(html: &str) -> Vec<Heading> {
    let dom = parse_fragment(
        RcDom::default(),
        ParseOpts::default(),
        QualName::new(None, ns!(html), local_name!("body")),
        Vec::new(),
        true,
    )
    .from_utf8()
    .one(html.as_bytes());

    let mut outline = Vec::new();
    let mut stack = vec![dom.document.clone()];
    while let Some(node) = stack.pop() {
        let mut heading = 0;
        if let NodeData::Element { name, attrs, .. } = &node.data {
            if attrs
                .borrow()
                .iter()
                .any(|attr| &*attr.name.local == "data-orionml-no-outline")
            {
                continue;
            }
            heading = match &*name.local {
                "h1" => 1,
                "h2" => 2,
                "h3" => 3,
                "h4" => 4,
                "h5" => 5,
                "h6" => 6,
                _ => 0,
            };
            if heading != 0 {
                let id = attrs
                    .borrow()
                    .iter()
                    .find(|attr| &*attr.name.local == "id")
                    .map(|attr| attr.value.to_string());
                let text = collapse_whitespace(&text_content(&node));
                outline.push(Heading {
                    level: heading,
                    text,
                    id,
                });
            }
        }
        if heading == 0 {
            for child in node.children.borrow().iter().rev() {
                stack.push(child.clone());
            }
        }
    }
    outline
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn text_content(root: &Handle) -> String {
    let mut out = String::new();
    let mut stack = vec![root.clone()];
    while let Some(node) = stack.pop() {
        match &node.data {
            NodeData::Text { contents } => out.push_str(&contents.borrow()),
            NodeData::Element { name, .. }
                if matches!(&*name.local, "script" | "style" | "template") =>
            {
                continue;
            }
            _ => {}
        }
        for child in node.children.borrow().iter().rev() {
            stack.push(child.clone());
        }
    }
    out
}
