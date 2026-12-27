use super::*;

fn text(value: &str) -> Value {
    Value::text(value)
}

#[test]
fn root_scope_has_no_variables() {
    let root = Scope::root();
    assert!(root.lookup("x").is_none());
    assert_eq!(root.resolve_name("x", true).unwrap(), "");
    assert!(root.resolve_name("x", false).is_err());
}

#[test]
fn nested_scopes_shadow_and_resolve_references_in_their_own_scope() {
    let root = Scope::root();
    let outer = Scope::new(
        "B",
        ExpansionShape::Block,
        vec![("key1".to_string(), text("a"))],
        text("b"),
        Some(root),
    )
    .expect("valid scope");
    let inner = Scope::new(
        "C",
        ExpansionShape::Block,
        vec![
            (
                "key2".to_string(),
                Value::Ref {
                    name: "key1".to_string(),
                    optional: false,
                    scope: Some(outer.clone()),
                },
            ),
            ("key1".to_string(), text("z")),
        ],
        Value::Ref {
            name: "body".to_string(),
            optional: false,
            scope: Some(outer.clone()),
        },
        Some(outer.clone()),
    )
    .expect("valid scope");

    // Inner local key1 shadows outer for names written in C.
    assert_eq!(inner.resolve_name("key1", false).unwrap(), "z");
    // key2 is a reference captured in B, so it still resolves B's key1.
    assert_eq!(inner.resolve_name("key2", false).unwrap(), "a");
    // Inner body is a reference captured in B, so it resolves B's body.
    assert_eq!(inner.resolve_name("body", false).unwrap(), "b");
    assert_eq!(outer.resolve_name("body", false).unwrap(), "b");
    // Inner has its own reserved body.
    assert_eq!(inner.resolve_name("template", false).unwrap(), "C");
    assert_eq!(inner.resolve_name("layout", false).unwrap(), "block");
}

#[test]
fn optional_and_required_missing_values() {
    let root = Scope::root();
    let optional = Value::reference("missing", true);
    let required = Value::reference("missing", false);
    assert_eq!(optional.resolve(&root).unwrap(), "");
    assert!(required.resolve(&root).is_err());
}

#[test]
fn reference_chains_resolve_without_cycles() {
    let root = Scope::root();
    let b = Scope::new(
        "B",
        ExpansionShape::Block,
        vec![("key1".to_string(), text("a"))],
        text("b"),
        Some(root.clone()),
    )
    .expect("valid scope");
    let c = Scope::new(
        "C",
        ExpansionShape::Block,
        vec![(
            "key2".to_string(),
            Value::Ref {
                name: "key1".to_string(),
                optional: false,
                scope: Some(b.clone()),
            },
        )],
        text("c"),
        Some(b.clone()),
    )
    .expect("valid scope");
    let d = Scope::new(
        "D",
        ExpansionShape::Block,
        vec![(
            "key3".to_string(),
            Value::Ref {
                name: "key2".to_string(),
                optional: false,
                scope: Some(c.clone()),
            },
        )],
        text("d"),
        Some(c.clone()),
    )
    .expect("valid scope");
    assert_eq!(d.resolve_name("key3", false).unwrap(), "a");
}

#[test]
fn parse_value_handles_placeholders_and_escapes() {
    assert_eq!(parse_value("plain", true).unwrap(), text("plain"));
    assert_eq!(
        parse_value("x={{name}}", true).unwrap(),
        Value::Concat(vec![text("x="), Value::reference("name", false)])
    );
    assert_eq!(parse_value("\\{{name}}", true).unwrap(), text("{{name}}"));
    assert!(parse_value("{{unclosed", true).is_err());
    assert_eq!(
        parse_value("{{unclosed", false).unwrap(),
        text("{{unclosed")
    );
}

#[test]
fn duplicate_and_reserved_parameter_names_are_rejected() {
    let duplicate = Scope::new(
        "T",
        ExpansionShape::Block,
        vec![
            ("key".to_string(), text("a")),
            ("key".to_string(), text("b")),
        ],
        text("body"),
        None,
    );
    assert!(duplicate.is_err());

    for reserved in RESERVED_NAMES {
        let scope = Scope::new(
            "T",
            ExpansionShape::Block,
            vec![(reserved.to_string(), text("x"))],
            text("body"),
            None,
        );
        assert!(scope.is_err(), "reserved name `{reserved}` must fail");
    }
}

#[test]
fn inherited_values_resolve_in_their_defining_scope() {
    let root = Scope::root();
    let outer = Scope::new(
        "B",
        ExpansionShape::Block,
        vec![
            ("key1".to_string(), text("outer")),
            (
                "alias".to_string(),
                Value::Ref {
                    name: "key1".to_string(),
                    optional: false,
                    scope: None,
                },
            ),
        ],
        text("body"),
        Some(root),
    )
    .expect("valid scope");
    let inner = Scope::new(
        "C",
        ExpansionShape::Block,
        vec![("key1".to_string(), text("inner"))],
        text("inner-body"),
        Some(outer),
    )
    .expect("valid scope");

    // `alias` is defined in B; its unbound reference to `key1` must
    // resolve in B, not in the shadowing C frame.
    assert_eq!(inner.resolve_name("alias", false).unwrap(), "outer");
    assert_eq!(inner.resolve_name("key1", false).unwrap(), "inner");
}

#[test]
fn placeholder_names_reject_empty_and_braces() {
    assert!(parse_placeholder_body("").is_err());
    assert!(parse_placeholder_body("?").is_err());
    assert!(parse_placeholder_body("a{b").is_err());
    assert_eq!(parse_placeholder_body(" a b ").unwrap().name, "a b");
    assert_eq!(parse_placeholder_body("@name").unwrap().name, "@name");
    assert!(parse_value("x={{a\nb}}", true).is_err());
}

#[test]
fn root_scope_can_define_global_parameters() {
    let root = Scope::root_with_params(vec![
        ("version".to_string(), text("1.2.3")),
        ("empty".to_string(), text("")),
    ])
    .expect("valid root scope");
    assert_eq!(root.resolve_name("version", false).unwrap(), "1.2.3");
    assert_eq!(root.resolve_name("empty", false).unwrap(), "");
    assert!(root.resolve_name("missing", false).is_err());
    assert!(Scope::root_with_params(vec![("body".to_string(), text("x"))]).is_err());
    assert!(
        Scope::root_with_params(vec![
            ("version".to_string(), text("1")),
            ("version".to_string(), text("2")),
        ])
        .is_err()
    );
}
