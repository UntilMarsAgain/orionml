use super::*;

#[test]
fn blockquote_alerts_lower_to_callouts() {
    assert_eq!(
        render_report(&parse("> [!NOTE]\n> 正文\n")).html,
        concat!(
            "<div class=\"orionml-callout orionml-callout--note\">\n",
            "<p class=\"orionml-callout__title\"><span class=\"orionml-icon\" data-lucide=\"file-text\" aria-hidden=\"true\"></span>Note</p>\n",
            "<p>正文</p>\n",
            "</div>\n",
        )
    );

    let warning = render("> [!WARNING] 数据删除\n> 这会删除数据。\n");
    assert!(warning.contains("orionml-callout--warning"), "{warning}");
    assert!(
        warning.contains("data-lucide=\"triangle-alert\""),
        "{warning}"
    );
    assert!(warning.contains("数据删除"), "{warning}");
    assert!(warning.contains("这会删除数据。"), "{warning}");

    let inline_title = render("> [!NOTE] **强调**\n> body\n");
    assert!(
        inline_title.contains("<strong>强调</strong>"),
        "{inline_title}"
    );

    let lowercase = render("> [!note]\n> body\n");
    assert!(lowercase.contains("orionml-callout--note"), "{lowercase}");
}

#[test]
fn blockquote_alerts_support_all_types_and_aliases() {
    for (marker, class, icon) in [
        ("NOTE", "note", "file-text"),
        ("ABSTRACT", "abstract", "clipboard-list"),
        ("SUMMARY", "abstract", "clipboard-list"),
        ("INFO", "info", "info"),
        ("TODO", "todo", "list-todo"),
        ("TIP", "tip", "lightbulb"),
        ("HINT", "tip", "lightbulb"),
        ("SUCCESS", "success", "circle-check"),
        ("QUESTION", "question", "circle-help"),
        ("FAQ", "question", "circle-help"),
        ("WARNING", "warning", "triangle-alert"),
        ("CAUTION", "caution", "circle-alert"),
        ("IMPORTANT", "important", "badge-alert"),
        ("FAILURE", "failure", "circle-x"),
        ("DANGER", "danger", "shield-alert"),
        ("ERROR", "error", "octagon-x"),
        ("BUG", "bug", "bug"),
        ("EXAMPLE", "example", "flask-conical"),
        ("QUOTE", "quote", "quote"),
        ("SEEALSO", "seealso", "eye"),
    ] {
        let html = render(&format!("> [!{marker}]\n> body\n"));
        assert!(
            html.contains(&format!("orionml-callout--{class}")),
            "{marker}: {html}"
        );
        assert!(
            html.contains(&format!("data-lucide=\"{icon}\"")),
            "{marker}: {html}"
        );
        assert!(
            !html.contains("orionml-template--problem"),
            "{marker}: {html}"
        );
    }
}

#[test]
fn blockquote_alerts_support_obsidian_fold_markers() {
    let closed = render("> [!faq]- 折叠问题\n> 内容\n");
    assert!(closed.contains("orionml-callout--question"), "{closed}");
    assert!(
        closed.contains("<details class=\"orionml-callout__details\">"),
        "{closed}"
    );
    assert!(
        closed.contains("<summary class=\"orionml-callout__title\">"),
        "{closed}"
    );
    assert!(closed.contains("折叠问题"), "{closed}");

    let open = render("> [!TIP]+ 展开提示\n> 内容\n");
    assert!(open.contains("orionml-callout--tip"), "{open}");
    assert!(
        open.contains("<details class=\"orionml-callout__details\" open=\"\">"),
        "{open}"
    );
}

#[test]
fn ordinary_quotes_and_unrecognized_alerts_stay_blockquotes() {
    let plain = render("> 普通引用\n");
    assert_eq!(plain, "<blockquote>\n<p>普通引用</p>\n</blockquote>\n");

    let unknown = render("> [!UNKNOWN]\n> body\n");
    assert!(unknown.contains("<blockquote>"), "{unknown}");
    assert!(unknown.contains("[!UNKNOWN]"), "{unknown}");
    assert!(!unknown.contains("orionml-callout"), "{unknown}");

    let escaped = render("> \\[!NOTE]\n> body\n");
    assert!(escaped.contains("<blockquote>"), "{escaped}");
    assert!(escaped.contains("[!NOTE]"), "{escaped}");
    assert!(!escaped.contains("orionml-callout"), "{escaped}");

    let not_first = render("> text\n> [!NOTE]\n> body\n");
    assert!(not_first.contains("<blockquote>"), "{not_first}");
    assert!(!not_first.contains("orionml-callout"), "{not_first}");
}

#[test]
fn alert_bodies_support_nested_blocks_calls_footnotes_and_nested_alerts() {
    let html = render(concat!(
        "> [!NOTE]\n",
        "> - 列表项\n",
        ">\n",
        "> ::callout type=tip:\n",
        ">   内部调用\n",
        ">\n",
        "> > [!WARNING]\n",
        "> > 嵌套警告\n",
        ">\n",
        "> [^1]: 提示框脚注\n",
        "\n",
        "正文[^1]\n",
    ));
    assert!(html.contains("orionml-callout--note"), "{html}");
    assert!(html.contains("<li>列表项</li>"), "{html}");
    assert!(html.contains("orionml-callout--tip"), "{html}");
    assert!(html.contains("内部调用"), "{html}");
    assert!(html.contains("orionml-callout--warning"), "{html}");
    assert!(html.contains("嵌套警告"), "{html}");
    assert!(html.contains("提示框脚注"), "{html}");
}

#[test]
fn alert_emits_lucide_feature_flag() {
    let rendered = render_report(&parse("> [!NOTE]\n> body\n"));
    assert!(rendered.features.icons);
    assert!(
        rendered
            .styles
            .iter()
            .any(|css| css.contains(".orionml-callout")),
        "{:?}",
        rendered.styles
    );
}

#[test]
fn triple_colon_fences_are_not_parsed_as_call_blocks() {
    for source in [
        "::: {.callout-note}\n  body\n:::\n",
        ":::{.callout-note}\nbody\n:::\n",
    ] {
        let html = render(source);
        assert!(
            !html.contains("orionml-template--unknown"),
            "{source}: {html}"
        );
        assert!(
            !html.contains("orionml-template--problem"),
            "{source}: {html}"
        );
        assert!(html.contains("<p>"), "{source}: {html}");
    }
}

#[test]
fn empty_alert_body_is_reported_as_a_callout_problem() {
    let html = render("> [!NOTE]\n");
    assert!(html.contains("orionml-template--problem"), "{html}");
    assert!(html.contains("empty body"), "{html}");
}
