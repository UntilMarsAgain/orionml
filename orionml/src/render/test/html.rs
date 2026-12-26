use super::*;

#[test]
fn html_sanitizes_markdown_slots_and_scripts() {
    let rendered = render_report(&parse(concat!(
        "::html:\n",
        "  <div class=\"box\" onclick=\"x()\"><b>粗</b><script>alert(1)</script><markdown>**内嵌**</markdown></div>\n",
    )));
    assert!(rendered.html.contains("<b>粗</b>"), "{}", rendered.html);
    assert!(!rendered.html.contains("onclick"), "{}", rendered.html);
    assert!(!rendered.html.contains("<script"), "{}", rendered.html);
    assert!(
        rendered.html.contains("<strong>内嵌</strong>"),
        "{}",
        rendered.html
    );
    assert!(!rendered.html.contains("<markdown"), "{}", rendered.html);

    let rendered = render_report(&parse(concat!(
        "::html js:\n",
        "  <div onclick=\"y()\">带脚本</div><script>window.z=1</script>\n",
    )));
    assert!(
        rendered.html.contains("<div onclick=\"y()\">带脚本</div>"),
        "{}",
        rendered.html
    );
    assert!(!rendered.html.contains("<html"), "{}", rendered.html);
    assert_eq!(rendered.scripts.len(), 1);
    assert!(
        rendered.scripts[0].contains("window.z=1"),
        "{:?}",
        rendered.scripts
    );
    assert!(rendered.scripts[0].contains("data-orionml-mode=\"inline\""));

    let rendered = render_report(&parse("::js:\n  const s = \"</script>\";\n"));
    assert_eq!(rendered.scripts.len(), 1);
    assert!(
        rendered.scripts[0].contains("<\\/script>"),
        "{:?}",
        rendered.scripts
    );

    let escaped = render_html(&parse(
        "::html:\n  <p data-x=\"1\" id=\"y\" style=\"color:red\">字</p>\n",
    ));
    assert!(escaped.contains("<p>字</p>"), "{escaped}");
    assert!(!escaped.contains("data-x"), "{escaped}");
    assert!(!escaped.contains("style="), "{escaped}");
}

#[test]
fn ignore_heading_wraps_and_hides_headings_from_outline() {
    let rendered = render_report(&parse(
        "::ignore-heading class=toc-skip:\n  ## 临时标题\n\n# 真标题\n",
    ));
    assert!(
        rendered
            .html
            .contains("<div data-orionml-no-outline=\"\" class=\"toc-skip\">"),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains("<h2 id=\"临时标题\">临时标题</h2>"),
        "{}",
        rendered.html
    );
    assert_eq!(rendered.outline.len(), 1);
    assert_eq!(rendered.outline[0].text, "真标题");
}

#[test]
fn html_markdown_slots_share_resources_outline_and_limits() {
    let rendered = render_report(&parse(concat!(
        "::html:\n",
        "  <section>\n",
        "    <markdown>\n",
        "    ## 槽位标题\n\n",
        "    正文 **粗**\n\n",
        "    ::css:\n",
        "      .slot { color: blue; }\n",
        "    </markdown>\n",
        "  </section>\n",
    )));
    assert!(
        rendered.html.contains("<h2 id=\"槽位标题\">槽位标题</h2>"),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains("<strong>粗</strong>"),
        "{}",
        rendered.html
    );
    assert_eq!(rendered.styles, vec![".slot { color: blue; }"]);
    assert!(
        rendered
            .outline
            .iter()
            .any(|heading| heading.level == 2 && heading.text == "槽位标题"),
        "{:?}",
        rendered.outline
    );

    fn indent(source: &str) -> String {
        source
            .split_inclusive('\n')
            .map(|line| {
                if line.trim().is_empty() {
                    line.to_string()
                } else {
                    format!("  {line}")
                }
            })
            .collect()
    }
    let mut source = "::html:\n  <markdown>\n  内层\n  </markdown>\n".to_string();
    for _ in 1..9 {
        source = format!(
            "::html:\n{}",
            indent(&format!("<markdown>\n{source}</markdown>\n"))
        );
    }

    let parser = crate::parser::Parser::new();
    let tree = parser.parse(&source);
    let context = RenderContext::new()
        .with_parser(parser)
        .with_max_render_depth(4);
    let rendered = render_with(&tree, &context);
    assert!(
        rendered.html.contains("nested rendering exceeds 4 levels"),
        "{}",
        rendered.html
    );
    assert!(rendered.html.contains("stopping here"), "{}", rendered.html);
    assert!(rendered.problems.misused >= 1, "{:?}", rendered.problems);
}

#[test]
fn html_markdown_slots_preserve_rendered_attributes_and_components() {
    let rendered = render_report(&parse(concat!(
        "::html:\n",
        "  <markdown>\n",
        "  ## Slot\n\n",
        "  | a | b |\n",
        "  | :- | -: |\n",
        "  | x | y |\n\n",
        "  $x^2$\n\n",
        "  ::ignore-heading:\n",
        "    ## Hidden\n\n",
        "  ::svg mode=inline:\n",
        "    <svg viewBox=\"0 0 10 10\"><path d=\"M0 0\"/></svg>\n",
        "  </markdown>\n",
    )));
    for needle in [
        "<h2 id=\"slot\">Slot</h2>",
        "<th style=\"text-align:left\">a</th>",
        "<th style=\"text-align:right\">b</th>",
        "data-orionml-tex=\"x^2\"",
        "data-orionml-no-outline",
        "<svg",
        "<path",
    ] {
        assert!(
            rendered.html.contains(needle),
            "missing {needle}: {}",
            rendered.html
        );
    }
    assert_eq!(rendered.outline.len(), 1, "{:?}", rendered.outline);
    assert_eq!(rendered.outline[0].text, "Slot");
}

#[test]
fn html_markdown_slots_support_runtime_and_escaped_placeholders() {
    let rendered = render_report(&parse(concat!(
        "::html:\n",
        "  <markdown>\n",
        "  {{runtime.locale}}\n\n",
        "  \\{{missing}}\n",
        "  </markdown>\n",
    )));
    assert!(
        rendered
            .html
            .contains("<span data-orionml-runtime=\"locale\"></span>"),
        "{}",
        rendered.html
    );
    assert!(rendered.html.contains("{{missing}}"), "{}", rendered.html);
    assert!(
        !rendered.html.contains("\\{{missing}}"),
        "{}",
        rendered.html
    );
    assert_eq!(rendered.problems.misused, 0, "{:?}", rendered.problems);
    assert_eq!(rendered.problems.unknown, 0, "{:?}", rendered.problems);

    let plain = render_report(&parse("::html:\n  <p>\\{{literal}}</p>\n"));
    assert!(plain.html.contains("{{literal}}"), "{}", plain.html);
    assert_eq!(plain.problems.misused, 0, "{:?}", plain.problems);

    let direct = render_report(&parse(concat!(
        "::html title=Hi:\n",
        "  <markdown>**{{title}}**</markdown>\n",
    )));
    assert!(
        direct.html.contains("<strong>Hi</strong>"),
        "{}",
        direct.html
    );
    assert_eq!(direct.problems.misused, 0, "{:?}", direct.problems);
}
