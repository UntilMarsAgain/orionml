use super::{parse_inline, parse_inline_with_scope};
use crate::syntax::ast::{BlockKind, ExpansionShape, Fragment, Node};
use crate::syntax::call::{CallArg, CallHeader};
use crate::syntax::scope::{Scope, Value};

fn text(content: &str) -> Fragment {
    Fragment::leaf(Node::Text {
        content: content.to_string(),
    })
}

fn code(content: &str) -> Fragment {
    Fragment::leaf(Node::Code {
        content: content.to_string(),
    })
}

fn container(node: Node, children: Vec<Fragment>) -> Fragment {
    Fragment::new(node, children)
}

fn em(children: Vec<Fragment>) -> Fragment {
    container(Node::Emphasis, children)
}

fn strong(children: Vec<Fragment>) -> Fragment {
    container(Node::Strong, children)
}

fn strike(children: Vec<Fragment>) -> Fragment {
    container(Node::Strikethrough, children)
}

fn highlight(children: Vec<Fragment>) -> Fragment {
    container(Node::Highlight, children)
}

fn underline(children: Vec<Fragment>) -> Fragment {
    container(Node::Underline, children)
}

fn sub(children: Vec<Fragment>) -> Fragment {
    container(Node::Subscript, children)
}

fn sup(children: Vec<Fragment>) -> Fragment {
    container(Node::Superscript, children)
}

fn link(target: &str, title: Option<&str>, children: Vec<Fragment>) -> Fragment {
    Fragment::new(
        Node::Link {
            target: target.to_string(),
            title: title.map(str::to_string),
        },
        children,
    )
}

fn link_ref(label: &str, suffix: &str, image: bool, children: Vec<Fragment>) -> Fragment {
    Fragment::new(
        Node::LinkReference {
            label: label.to_string(),
            suffix: suffix.to_string(),
            image,
        },
        children,
    )
}

fn image(target: &str, title: Option<&str>, alt: &str) -> Fragment {
    Fragment::leaf(Node::Image {
        target: target.to_string(),
        title: title.map(str::to_string),
        alt: alt.to_string(),
    })
}

fn wiki(target: &str, display: &str) -> Fragment {
    Fragment::new(
        Node::WikiLink {
            target: target.to_string(),
        },
        vec![text(display)],
    )
}

fn math(tex: &str, display: bool) -> Fragment {
    Fragment::leaf(Node::Math {
        tex: tex.to_string(),
        display,
    })
}

fn footnote_ref(label: &str) -> Fragment {
    Fragment::leaf(Node::FootnoteRef {
        label: label.to_string(),
    })
}

fn hard_break() -> Fragment {
    Fragment::leaf(Node::HardBreak)
}

fn soft_break() -> Fragment {
    Fragment::leaf(Node::SoftBreak)
}

fn assert_inline(input: &str, expected: Vec<Fragment>) {
    assert_eq!(parse_inline(input), expected, "input: {input:?}");
}

// ---- inline code ---------------------------------------------------------

mod calls;
mod code;
mod links;
mod marks;
