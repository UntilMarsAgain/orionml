use super::*;

#[test]
fn rendered_collects_resources_outline_features_and_problems() {
    let source = concat!(
        "# Hello\n\n## Sub\n\n",
        "::element data-orionml-no-outline:\n  ## Hidden\n\n",
        "```rust\nx\n```\n\n",
        "$y$\n\n",
        "::mermaid:\n  graph TD;\n    A-->B;\n\n",
        "::math:\n  x^2\n\n",
        "::css:\n  .a { color: red; }\n\n",
        "::css:\n  .a { color: red; }\n\n",
        "::js:\n  console.log(1)\n\n",
        "::js:\n  console.log(1)\n\n",
        "::missing:\n\n",
        "::problem name=x why=bad:\n",
    );
    let tree = parse(source);
    let rendered = render_report(&tree);

    assert_eq!(rendered.title(), Some("Hello"));
    assert_eq!(
        rendered
            .outline
            .iter()
            .map(|heading| (heading.level, heading.text.as_str()))
            .collect::<Vec<_>>(),
        vec![(1, "Hello"), (2, "Sub")]
    );
    assert_eq!(rendered.styles, vec![".a { color: red; }"]);
    assert_eq!(rendered.scripts.len(), 1);
    assert!(
        rendered.scripts[0].contains("console.log(1)"),
        "{:?}",
        rendered.scripts
    );
    assert!(rendered.scripts[0].contains("data-orionml-mode=\"inline\""));
    assert_eq!(rendered.assets.len(), 1);
    assert_eq!(rendered.assets[0].kind, AssetKind::Js);
    assert_eq!(rendered.assets[0].content, "console.log(1)");
    assert!(rendered.features.highlight);
    assert!(rendered.features.math);
    assert!(rendered.features.mermaid);
    assert_eq!(rendered.problems.unknown, 1);
    assert_eq!(rendered.problems.misused, 1);
    assert!(!rendered.html.contains("<style>"), "{}", rendered.html);
    assert!(!rendered.html.contains("<script"), "{}", rendered.html);
    let combined = rendered.html_with_styles();
    assert!(combined.starts_with("<style>\n.a { color: red; }\n</style>\n"));
    assert!(combined.ends_with("</script>\n"));
}

#[test]
fn css_and_js_substitute_placeholders_sanitize_and_escape() {
    let html = render_html(&parse(
        "::css color=red:\n  .a { color: {{color}}; content: \"</style><p>x</p>\"; }\n",
    ));
    assert!(
        html.contains(".a { color: red; content: \"<p>x</p>\"; }"),
        "{html}"
    );
    assert_eq!(html.matches("</style>").count(), 1, "{html}");

    let html = render_html(&parse(
        "::js:\n  const a = \"</script>\"; const b = \"</SCRIPT>\";\n",
    ));
    assert!(html.contains("const a = \"<\\/script>\";"), "{html}");
    assert!(html.contains("const b = \"<\\/SCRIPT>\";"), "{html}");
    assert_eq!(
        html.matches("</script>").count(),
        1,
        "only the resource wrapper closes: {html}"
    );

    let empty = render_report(&parse("::css:\n  \n"));
    assert!(empty.styles.is_empty());
    let error = render_html(&parse("::css:\n  a { color: {{missing}}; }\n"));
    assert!(error.contains("orionml-template--problem"), "{error}");
    assert!(error.contains("missing"), "{error}");
}

#[test]
fn linked_asset_mode_emits_links_and_assets() {
    let context = RenderContext::new().with_asset_prefix("assets");
    let rendered = render_with(&parse("::js:\n  x()\n\n::js:\n  x()\n"), &context);
    assert_eq!(rendered.assets.len(), 1);
    assert_eq!(rendered.scripts.len(), 1);
    assert!(
        rendered.scripts[0].contains("src=\"assets/orionml-"),
        "{:?}",
        rendered.scripts
    );
    assert!(
        rendered.scripts[0].contains(".js\""),
        "{:?}",
        rendered.scripts
    );
    assert_eq!(
        rendered.assets[0].file_name(),
        rendered.scripts[0]
            .split("src=\"assets/")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap()
    );
}

#[test]
fn identical_css_and_js_content_are_separate_assets() {
    let source = concat!(
        "::tabs:\n",
        "  [A]\n",
        "    ::css:\n",
        "      /* same */\n",
        "    ::js:\n",
        "      /* same */\n",
        "    a\n",
        "  [B]\n",
        "    b\n",
    );
    let rendered = render_report(&parse(source));
    assert_eq!(rendered.assets.len(), 2, "{:?}", rendered.assets);
    assert_eq!(rendered.assets[0].kind, AssetKind::Css);
    assert_eq!(rendered.assets[1].kind, AssetKind::Js);
    assert!(
        rendered.html.contains("data-orionml-asset=\"css\""),
        "{:?}",
        rendered.html
    );
    assert!(
        rendered.html.contains("data-orionml-asset=\"js\""),
        "{:?}",
        rendered.html
    );

    let context = RenderContext::new().with_asset_prefix("assets");
    let linked = render_with(&parse(source), &context);
    assert_eq!(linked.assets.len(), 2, "{:?}", linked.assets);
    assert_eq!(linked.assets[0].kind, AssetKind::Css);
    assert_eq!(linked.assets[1].kind, AssetKind::Js);
    assert!(linked.assets[0].file_name().ends_with(".css"));
    assert!(linked.assets[1].file_name().ends_with(".js"));
    assert!(
        linked.html.contains("data-orionml-href=\"assets/orionml-"),
        "{:?}",
        linked.html
    );
}

#[test]
fn duplicate_deferred_assets_are_deduplicated() {
    let rendered = render_report(&parse(concat!(
        "::tabs:\n",
        "  [A]\n",
        "    ::css:\n",
        "      .dup { color: red; }\n",
        "    ::css:\n",
        "      .dup { color: red; }\n",
        "    ::js:\n",
        "      dup()\n",
        "    ::js:\n",
        "      dup()\n",
        "    body\n",
        "  [B]\n",
        "    b\n",
    )));
    assert_eq!(rendered.assets.len(), 2, "{:?}", rendered.assets);
    assert_eq!(
        rendered.html.matches("data-orionml-asset=\"css\"").count(),
        1
    );
    assert_eq!(
        rendered.html.matches("data-orionml-asset=\"js\"").count(),
        1
    );
}

#[test]
fn empty_resources_are_ignored_in_variants() {
    let rendered = render_report(&parse(concat!(
        "::tabs:\n",
        "  [A]\n",
        "    ::css:\n",
        "    ::js:\n",
        "    body\n",
        "  [B]\n",
        "    b\n",
    )));
    assert!(rendered.assets.is_empty(), "{:?}", rendered.assets);
    assert!(!rendered.html.contains("data-orionml-asset"));
}

#[test]
fn demo_marks_highlight_feature_for_its_rendered_source() {
    let rendered = render_report(&parse("::demo:\n  **x**\n"));
    assert!(rendered.features.highlight);
}

#[test]
fn demo_isolates_render_state_from_the_outer_page() {
    let rendered = render_report(&parse(concat!(
        "# Same\n\n",
        "::demo:\n",
        "  # Same\n\n",
        "  ::css:\n",
        "    .demo-only { color: red; }\n\n",
        "  ::js:\n",
        "    demoOnly()\n\n",
        "  $x$\n\n",
        "  ::mermaid:\n",
        "    graph TD;\n\n",
        "  ::missing:\n\n",
        "  ::variants control=choice group=tabs:\n",
        "    [A]\n",
        "      inner\n",
        "\n",
        "# Same\n\n",
        "::variants control=choice group=tabs class=outer:\n",
        "  [Outer]\n",
        "    ::demo:\n",
        "      ::css:\n",
        "        .nested-demo { color: red; }\n",
    )));

    assert!(rendered.styles.is_empty(), "{:?}", rendered.styles);
    assert!(rendered.scripts.is_empty(), "{:?}", rendered.scripts);
    assert!(rendered.assets.is_empty(), "{:?}", rendered.assets);
    assert!(!rendered.html.contains("data-orionml-asset"));
    assert!(!rendered.features.math, "{:?}", rendered.features);
    assert!(!rendered.features.mermaid, "{:?}", rendered.features);
    assert!(rendered.features.highlight);
    assert_eq!(rendered.problems.unknown, 0, "{:?}", rendered.problems);
    assert_eq!(rendered.problems.misused, 0, "{:?}", rendered.problems);

    let ids: Vec<Option<&str>> = rendered
        .outline
        .iter()
        .map(|heading| heading.id.as_deref())
        .collect();
    assert_eq!(ids, vec![Some("same"), Some("same-1")]);
    assert!(
        rendered.html.contains("data-orionml-group=\"tabs-1\""),
        "{}",
        rendered.html
    );
    assert!(
        !rendered.html.contains("data-orionml-group=\"tabs-2\""),
        "{}",
        rendered.html
    );
}

#[test]
fn variant_scopes_emit_deferred_css_and_js_placeholders() {
    let rendered = render_report(&parse(concat!(
        "::tabs:\n",
        "  [甲]\n",
        "    ::css:\n",
        "      .tab-a { color: red; }\n",
        "    ::js once:\n",
        "      console.log(\"甲\");\n",
        "    甲文\n",
        "  [乙]\n",
        "    乙文\n",
    )));
    assert!(
        rendered.styles.iter().all(|css| !css.contains(".tab-a")),
        "{:?}",
        rendered.styles
    );
    assert!(rendered.scripts.is_empty(), "{:?}", rendered.scripts);
    assert!(
        rendered.html.contains("data-orionml-asset=\"css\""),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains("data-orionml-group=\"tabs-1\""),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains("data-orionml-value=\"0\""),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains("data-orionml-key=\"tabs-1:0:css:"),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains("data-orionml-asset=\"js\""),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains("data-orionml-once=\"once\""),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains(".tab-a { color: red; }"),
        "{}",
        rendered.html
    );
}
