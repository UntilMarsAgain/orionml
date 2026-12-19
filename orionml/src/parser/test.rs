use super::*;

use crate::expand::ExpandContext;
use crate::syntax::ast::{BlockKind, ExpansionShape, Node};
use crate::syntax::call::parse_header;

#[test]
fn new_parser_uses_default_depth_limit() {
    assert_eq!(DEFAULT_MAX_DEPTH, 64);
    assert_eq!(Parser::new().max_depth, 64);
}

#[test]
fn register_dispatches_custom_expanders() {
    fn custom(_ctx: &ExpandContext) -> Vec<Node> {
        vec![Node::Error {
            message: None,
            content: "handled".to_string(),
            inline: false,
        }]
    }

    let mut parser = Parser::new();
    parser.register("custom", custom);
    let tree = parser.parse("::custom:\n");

    let children: Vec<&Node> = tree
        .root
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::Error {
            message: None,
            content: "handled".to_string(),
            inline: false,
        }]
    );
}

#[test]
fn register_overrides_builtin_meta_blocks() {
    fn replacement(_ctx: &ExpandContext) -> Vec<Node> {
        vec![Node::Error {
            message: None,
            content: "replaced".to_string(),
            inline: false,
        }]
    }

    let mut parser = Parser::new();
    // The built-in `::error` meta-block is already registered.
    assert!(parser.register("error", replacement).is_some());
    let tree = parser.parse("::error:\n");

    let children: Vec<&Node> = tree
        .root
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::Error {
            message: None,
            content: "replaced".to_string(),
            inline: false,
        }]
    );
}

#[test]
fn max_depth_limits_expansion() {
    fn looping_expander(ctx: &ExpandContext) -> Vec<Node> {
        let node = ctx.arena.get(ctx.id).expect("node exists").get();
        let Node::UnexpandedBlock {
            kind: BlockKind::Call(header),
            content,
            expected,
        } = node
        else {
            panic!("expected an unexpanded call block");
        };
        vec![Node::UnexpandedBlock {
            kind: BlockKind::Call(header.clone()),
            content: format!("{content}x"),
            expected: *expected,
        }]
    }

    let mut parser = Parser::new();
    parser.register("loop", looping_expander);
    parser.max_depth = 3;
    let tree = parser.parse("::loop:\n");

    // Document depth 0 expands to a call block at depth 1; depths 1 and 2
    // expand (two calls), while depth 3 is left unexpanded.
    let children: Vec<&Node> = tree
        .root
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::UnexpandedBlock {
            kind: BlockKind::Call(parse_header("::loop:").expect("valid header")),
            content: "::loop:\nxx".to_string(),
            expected: ExpansionShape::Block,
        }]
    );
}
