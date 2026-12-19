use super::*;

use crate::expand::ExpandContext;
use crate::syntax::ast::{BlockKind, ExpansionShape, Node};
use crate::syntax::call::parse_header;
use crate::syntax::scope::Value;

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

#[test]
fn placeholders_in_natural_blocks_resolve_or_error() {
    let tree = Parser::new().parse("hello {{name}}\n");
    let blocks: Vec<_> = tree.root.children(&tree.arena).collect();
    assert_eq!(blocks.len(), 1);
    let inline: Vec<&Node> = blocks[0]
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        inline,
        vec![
            &Node::Text {
                content: "hello ".to_string()
            },
            &Node::Error {
                message: Some("undefined template variable `name`".to_string()),
                content: "{{name}}".to_string(),
                inline: true,
            }
        ]
    );

    let tree = Parser::new().parse("hello \\{{name}}\n");
    let blocks: Vec<_> = tree.root.children(&tree.arena).collect();
    let inline: Vec<&Node> = blocks[0]
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        inline,
        vec![&Node::Text {
            content: "hello {{name}}".to_string()
        }]
    );

    let tree = Parser::new().parse("a {{?missing}} b\n");
    let blocks: Vec<_> = tree.root.children(&tree.arena).collect();
    let inline: Vec<&Node> = blocks[0]
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        inline,
        vec![&Node::Text {
            content: "a  b".to_string()
        }]
    );

    let tree = Parser::new().parse("{{missing}}\n");
    let blocks: Vec<_> = tree.root.children(&tree.arena).collect();
    assert_eq!(blocks.len(), 1);
    assert_eq!(
        tree.arena.get(blocks[0]).map(|node| node.get()),
        Some(&Node::Error {
            message: Some("undefined template variable `missing`".to_string()),
            content: "{{missing}}".to_string(),
            inline: false,
        })
    );

    let tree = Parser::new().parse("{{?missing}}\n");
    assert_eq!(tree.root.children(&tree.arena).count(), 0);
}

#[test]
fn call_arguments_keep_placeholder_references_for_the_expander() {
    fn inspect_block(ctx: &ExpandContext) -> Vec<Node> {
        let node = ctx.arena.get(ctx.id).expect("node exists").get();
        let Node::UnexpandedBlock {
            kind: BlockKind::Call(header),
            ..
        } = node
        else {
            panic!("expected a call block");
        };
        let Some(Value::Ref {
            name,
            optional,
            scope,
        }) = header.arg_value("key")
        else {
            panic!("expected a reference, got {:?}", header.arg_value("key"));
        };
        assert_eq!(name, "title");
        assert!(!*optional);
        assert!(scope.is_some());
        assert!(header
            .arg_value("key")
            .unwrap()
            .resolve(&ctx.env.scope)
            .is_err());
        vec![Node::Error {
            message: Some("seen-block".to_string()),
            content: String::new(),
            inline: false,
        }]
    }

    fn inspect_inline(ctx: &ExpandContext) -> Vec<Node> {
        let node = ctx.arena.get(ctx.id).expect("node exists").get();
        let Node::UnexpandedBlock {
            kind: BlockKind::Call(header),
            ..
        } = node
        else {
            panic!("expected an inline call block");
        };
        let Some(Value::Ref { name, scope, .. }) = header.arg_value("key") else {
            panic!("expected a reference, got {:?}", header.arg_value("key"));
        };
        assert_eq!(name, "title");
        assert!(scope.is_some());
        vec![Node::Error {
            message: Some("seen-inline".to_string()),
            content: String::new(),
            inline: true,
        }]
    }

    let mut parser = Parser::new();
    assert!(parser.register("inspect_block", inspect_block).is_none());
    assert!(parser.register("inspect_inline", inspect_inline).is_none());

    let tree = parser.parse("::inspect_block key={{title}}:\n");
    let children: Vec<&Node> = tree
        .root
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::Error {
            message: Some("seen-block".to_string()),
            content: String::new(),
            inline: false,
        }]
    );

    let tree = parser.parse("x ::inspect_inline[key={{title}}] y");
    let blocks: Vec<_> = tree.root.children(&tree.arena).collect();
    assert_eq!(blocks.len(), 1);
    let inline: Vec<&Node> = blocks[0]
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        inline,
        vec![
            &Node::Text {
                content: "x ".to_string()
            },
            &Node::Error {
                message: Some("seen-inline".to_string()),
                content: String::new(),
                inline: true,
            },
            &Node::Text {
                content: " y".to_string()
            }
        ]
    );
}

#[test]
fn sole_placeholders_splice_blocks_and_escaped_braces_stay_literal() {
    let tree = Parser::new().parse("{{missing}}\n");
    let children: Vec<&Node> = tree
        .root
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::Error {
            message: Some("undefined template variable `missing`".to_string()),
            content: "{{missing}}".to_string(),
            inline: false,
        }]
    );

    let tree = Parser::new().parse("\\{{title}}\n");
    let blocks: Vec<_> = tree.root.children(&tree.arena).collect();
    assert_eq!(blocks.len(), 1);
    assert_eq!(
        tree.arena.get(blocks[0]).map(|node| node.get()),
        Some(&Node::Paragraph)
    );
    let inline: Vec<&Node> = blocks[0]
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        inline,
        vec![&Node::Text {
            content: "{{title}}".to_string()
        }]
    );
}

#[test]
fn error_meta_template_resolves_message_placeholders() {
    let tree = Parser::new().parse("::error message={{missing}}:\n");
    let children: Vec<&Node> = tree
        .root
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::Error {
            message: Some("undefined template variable `missing`".to_string()),
            content: "::error message={{missing}}:\n".to_string(),
            inline: false,
        }]
    );

    let tree = Parser::new().parse("x ::error[message={{?missing}}] y");
    let blocks: Vec<_> = tree.root.children(&tree.arena).collect();
    let inline: Vec<&Node> = blocks[0]
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        inline,
        vec![
            &Node::Text {
                content: "x ".to_string()
            },
            &Node::Error {
                message: Some(String::new()),
                content: String::new(),
                inline: true,
            },
            &Node::Text {
                content: " y".to_string()
            },
        ]
    );
}

#[test]
fn global_variables_define_the_root_scope() {
    let mut parser = Parser::new();
    parser.define_variable("version", "1.2.3").unwrap();

    let tree = parser.parse("Version {{version}}.\n");
    let blocks: Vec<_> = tree.root.children(&tree.arena).collect();
    assert_eq!(blocks.len(), 1);
    let inline: Vec<&Node> = blocks[0]
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        inline,
        vec![&Node::Text {
            content: "Version 1.2.3.".to_string()
        }]
    );

    let tree = parser.parse("{{version}}\n");
    let blocks: Vec<_> = tree.root.children(&tree.arena).collect();
    assert_eq!(blocks.len(), 1);
    let inline: Vec<&Node> = blocks[0]
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        inline,
        vec![&Node::Text {
            content: "1.2.3".to_string()
        }]
    );
}

#[test]
fn global_variables_are_visible_to_call_arguments() {
    fn echo_version(ctx: &ExpandContext) -> Vec<Node> {
        let Node::UnexpandedBlock {
            kind: BlockKind::Call(header),
            ..
        } = ctx.arena.get(ctx.id).expect("node exists").get()
        else {
            panic!("expected a call block");
        };
        let resolved = header
            .arg_value("version")
            .expect("version argument")
            .resolve(&ctx.env.scope)
            .expect("resolves against the root scope");
        vec![Node::Error {
            message: Some(resolved),
            content: String::new(),
            inline: false,
        }]
    }

    let mut parser = Parser::new();
    parser.define_variable("version", "1.2.3").unwrap();
    assert!(parser.register("echo", echo_version).is_none());

    let tree = parser.parse("::echo version={{version}}:\n");
    let children: Vec<&Node> = tree
        .root
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::Error {
            message: Some("1.2.3".to_string()),
            content: String::new(),
            inline: false,
        }]
    );
}

#[test]
fn global_variable_definitions_are_validated() {
    let mut parser = Parser::new();
    parser.define_variable("version", "1.2.3").unwrap();
    assert!(parser.define_variable("version", "2.0").is_err());
    assert!(parser.define_variable("", "x").is_err());
    for reserved in ["body", "template", "type"] {
        assert!(
            parser.define_variable(reserved, "x").is_err(),
            "reserved name `{reserved}` must be rejected"
        );
    }
}
