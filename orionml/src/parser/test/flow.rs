use super::*;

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
        assert!(
            header
                .arg_value("key")
                .unwrap()
                .resolve(&ctx.env.scope)
                .is_err()
        );
        vec![Node::Error {
            message: Some("seen-block".to_string()),
            content: String::new(),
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
