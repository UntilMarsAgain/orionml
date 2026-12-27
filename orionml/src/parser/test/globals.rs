use super::*;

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
        }]
    );
}

#[test]
fn builtin_environment_variables_are_available_and_reserved() {
    let mut parser = Parser::new();
    for reserved in [
        "orionml.version",
        "build.time.utc",
        "platform.os",
        "runtime.datetime.utc",
        "orionml",
        "build",
        "platform",
        "runtime",
    ] {
        assert!(
            parser.define_variable(reserved, "x").is_err(),
            "built-in name `{reserved}` must be reserved"
        );
    }
    let html = crate::render::render_html(
        &parser.parse(
            "{{orionml.version}}|{{build.mode}}|{{platform.os}}|{{orionml.rust.version}}|{{platform.exe_suffix}}\n",
        ),
    );
    assert!(html.contains(env!("CARGO_PKG_VERSION")), "{html}");
    assert!(html.contains("|library|"), "{html}");
    assert!(html.contains(std::env::consts::OS), "{html}");
    assert!(!html.contains("undefined template variable"), "{html}");
}

#[test]
fn global_variable_definitions_are_validated() {
    let mut parser = Parser::new();
    parser.define_variable("version", "1.2.3").unwrap();
    assert!(parser.define_variable("version", "2.0").is_err());
    assert!(parser.define_variable("", "x").is_err());
    for reserved in ["body", "template", "layout"] {
        assert!(
            parser.define_variable(reserved, "x").is_err(),
            "reserved name `{reserved}` must be rejected"
        );
    }
}
