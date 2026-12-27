use super::*;

#[test]
fn callout_types_icons_and_titles_render_expected_shapes() {
    let note = render("::callout title=注意:\n  body **text**\n");
    assert!(
        note.contains("class=\"orionml-callout orionml-callout--note\""),
        "{note}"
    );
    assert!(
        note.contains("<p class=\"orionml-callout__title\">"),
        "{note}"
    );
    assert!(
        note.contains(
            "<span class=\"orionml-icon\" data-lucide=\"file-text\" aria-hidden=\"true\"></span>"
        ),
        "{note}"
    );
    assert!(note.contains("注意"), "{note}");
    assert!(note.contains("<strong>text</strong>"), "{note}");

    for (ty, icon) in [
        ("note", "file-text"),
        ("abstract", "clipboard-list"),
        ("info", "info"),
        ("todo", "list-todo"),
        ("tip", "lightbulb"),
        ("success", "circle-check"),
        ("question", "circle-help"),
        ("warning", "triangle-alert"),
        ("caution", "circle-alert"),
        ("important", "badge-alert"),
        ("failure", "circle-x"),
        ("danger", "shield-alert"),
        ("error", "octagon-x"),
        ("bug", "bug"),
        ("example", "flask-conical"),
        ("quote", "quote"),
        ("seealso", "eye"),
    ] {
        let html = render(&format!("::callout type={ty}:\n  body\n"));
        assert!(
            html.contains(&format!("orionml-callout--{ty}")),
            "{ty}: {html}"
        );
        assert!(
            html.contains(&format!("data-lucide=\"{icon}\"")),
            "{ty}: {html}"
        );
        assert!(!html.contains("orionml-template--problem"), "{ty}: {html}");
    }

    let alias = render("::callout type=summary:\n  body\n");
    assert!(alias.contains("orionml-callout--abstract"), "{alias}");
    assert!(alias.contains("data-lucide=\"clipboard-list\""), "{alias}");
    assert!(alias.contains("Abstract"), "{alias}");
    let hint = render("::callout type=hint:\n  body\n");
    assert!(hint.contains("orionml-callout--tip"), "{hint}");
    assert!(hint.contains("Tip"), "{hint}");

    let custom_title = render("::callout type=tip title=\"**自定义**\":\n  body\n");
    assert!(
        custom_title.contains("<strong>自定义</strong>"),
        "{custom_title}"
    );
    assert!(
        custom_title.contains("data-lucide=\"lightbulb\""),
        "{custom_title}"
    );

    let custom_icon = render("::callout type=note icon=star:\n  body\n");
    assert!(
        custom_icon.contains("data-lucide=\"star\""),
        "{custom_icon}"
    );
    let no_icon = render("::callout type=note icon=none:\n  body\n");
    assert!(!no_icon.contains("data-lucide"), "{no_icon}");
    assert!(no_icon.contains("Note"), "{no_icon}");
    let hidden_title = render("::callout type=note title=\"\" icon=star:\n  body\n");
    assert!(
        !hidden_title.contains("<p class=\"orionml-callout__title\">"),
        "{hidden_title}"
    );
    assert!(!hidden_title.contains("data-lucide"), "{hidden_title}");
    assert!(hidden_title.contains("<p>body</p>"), "{hidden_title}");

    let colored = render("::callout type=note color=#0055a4 class=\"extra wide\":\n  body\n");
    assert!(
        colored.contains("class=\"orionml-callout orionml-callout--note extra wide\""),
        "{colored}"
    );
    assert!(
        colored.contains("style=\"background: #0055a4; color: #f5f5f5;\""),
        "{colored}"
    );

    let title_only = render("::callout type=tip title=\"Only title\":\n");
    assert!(
        title_only.contains("orionml-callout orionml-callout--tip"),
        "{title_only}"
    );
    assert!(title_only.contains("Only title"), "{title_only}");
    assert!(
        !title_only.contains("orionml-template--problem"),
        "{title_only}"
    );
}

#[test]
fn callouts_support_collapsible_and_report_invalid_parameters() {
    let fold = render("::callout type=note collapsible=closed title=折叠:\n  body\n");
    assert!(
        fold.contains("<details class=\"orionml-callout__details\">"),
        "{fold}"
    );
    assert!(
        fold.contains("<summary class=\"orionml-callout__title\">"),
        "{fold}"
    );
    assert!(fold.contains("data-lucide=\"file-text\""), "{fold}");
    assert!(fold.contains("<p>body</p>"), "{fold}");

    let open = render("::callout type=note collapsible=on:\n  body\n");
    assert!(
        open.contains("<details class=\"orionml-callout__details\" open=\"\">"),
        "{open}"
    );

    for (source, needle) in [
        ("::callout:\n", "empty body"),
        ("::callout type=nope:\n  body\n", "unknown callout type"),
        ("::callout tone=note:\n  body\n", "replaced by `type=`"),
        ("::callout mark=★:\n  body\n", "replaced by `icon=`"),
        (
            "::callout default=Note:\n  body\n",
            "`default=` was removed",
        ),
        (
            "::callout type=note icon=\"bad icon\":\n  body\n",
            "Lucide icon name",
        ),
        ("::callout type=note color=red:\n  body\n", "#rgb"),
        (
            "::callout type=note title=\"\" collapsible=closed:\n  body\n",
            "cannot hide the title",
        ),
        (
            "::callout type=note collapsible=closed:\n",
            "collapsible ::callout needs body content",
        ),
        (
            "::callout type=note title=one title=two:\n  body\n",
            "parameter `title` was specified more than once",
        ),
    ] {
        let html = render(source);
        assert!(
            html.contains("orionml-template--problem"),
            "{source}: {html}"
        );
        assert!(html.contains(needle), "{source}: {html}");
    }

    let inline = render("x ::callout[]{body} y");
    assert!(inline.contains("orionml-inline-error"), "{inline}");
    assert!(inline.contains("only available as a block"), "{inline}");
}

#[test]
fn callout_marks_the_icon_feature_and_standalone_fold_still_works() {
    let rendered = render_report(&parse("::callout type=tip icon=star:\n  body\n"));
    assert!(rendered.features.icons);
    assert!(
        rendered
            .styles
            .iter()
            .any(|css| css.contains(".orionml-callout")),
        "{:?}",
        rendered.styles
    );

    let plain = render_report(&parse("::callout type=tip icon=none:\n  body\n"));
    assert!(!plain.features.icons);

    let standalone_fold = render("::fold title=更多 open=open:\n  folded\n");
    assert!(
        standalone_fold.contains("<details class=\"orionml-fold\" open=\"\">"),
        "{standalone_fold}"
    );
    assert!(
        standalone_fold.contains("<summary class=\"orionml-fold--custom\">更多</summary>"),
        "{standalone_fold}"
    );
}

#[test]
fn layout_standard_templates_render() {
    let aside = render("::aside title=旁注 align=left:\n  content\n");
    assert!(
        aside.contains("class=\"orionml-aside orionml-aside--left\""),
        "{aside}"
    );
    assert!(aside.contains("orionml-aside__title"), "{aside}");

    let banner = render("::banner text=\"**标题**\" color=#0055a4:\n");
    assert!(banner.contains("orionml-banner--tinted"), "{banner}");
    assert!(banner.contains("<strong>标题</strong>"), "{banner}");
    assert!(
        !banner
            .split("</style>")
            .last()
            .unwrap_or(&banner)
            .contains("border-radius: 0;"),
        "{banner}"
    );

    let hatnote = render("::hatnote icon=★ title=另见 color=#0055a4:\n  body\n");
    assert!(hatnote.contains("orionml-hatnote__icon"), "{hatnote}");
    assert!(
        hatnote.contains("--orionml-hatnote-accent: #0055a4;"),
        "{hatnote}"
    );

    let quote = render("::quote origin=某人:\n  body\n");
    assert!(
        quote.contains("<blockquote class=\"orionml-quote\">"),
        "{quote}"
    );
    assert!(quote.contains("— 某人"), "{quote}");

    let title = render("::title text=大标题 color=#123456:\n");
    assert!(title.contains("class=\"orionml-title-block\""), "{title}");
    assert!(title.contains("color: #123456;"), "{title}");

    let small = render("::small type=inline:\n  small **text**\n");
    assert!(small.contains("<span class=\"orionml-small\">"), "{small}");
    assert!(small.contains("<strong>text</strong>"), "{small}");

    let signature = render("::signature:\n  name\n");
    assert!(signature.contains("orionml-signature"), "{signature}");

    let indent = render("::indent indent=2:\n  body\n");
    assert!(indent.contains("--orionml-indent: 2;"), "{indent}");

    let flatlist = render("::flatlist:\n  * a\n  * b\n");
    assert!(
        flatlist.contains("orionml-flatlist orionml-hlist"),
        "{flatlist}"
    );
}

#[test]
fn collection_standard_templates_render() {
    let columns = render("::columns:\n  [One]\n    a\n  [Two]\n    b\n");
    assert!(columns.contains("orionml-columns__col"), "{columns}");
    assert!(columns.contains("One"), "{columns}");

    let fields = render("::fields:\n  作者 | 某人\n  版本 | 0.1.0\n");
    assert!(
        fields.contains("<table class=\"orionml-fields\">"),
        "{fields}"
    );
    assert!(fields.contains("<th>\n作者\n</th>"), "{fields}");
    assert!(fields.contains("<td>\n某人\n</td>"), "{fields}");

    let tabs = render("::tabs default=1:\n  [甲]\n    one\n  [乙]\n    two\n");
    assert!(tabs.contains("orionml-tabs"), "{tabs}");
    assert!(tabs.contains("data-orionml-default=\"1\""), "{tabs}");
    assert!(tabs.contains("orionml-tabs__tab--on"), "{tabs}");

    let theme = render("::theme:\n  [light]\n    L\n  [dark]\n    D\n  [both]\n    B\n");
    assert!(theme.contains("orionml-theme__part--light"), "{theme}");
    assert!(theme.contains("data-orionml-value=\"*\""), "{theme}");

    let navbox = render(
        "::navbox title=导航 state=collapsed:\n  [above]\n    上\n  [header]\n    总览\n  [分类]\n    * 一\n  [link 某页|显示]\n    说明\n  [below]\n    下\n",
    );
    assert!(navbox.contains("class=\"orionml-navbox\""), "{navbox}");
    assert!(
        navbox.contains("data-orionml-state=\"collapsed\""),
        "{navbox}"
    );
    assert!(navbox.contains("orionml-navbox__toggle"), "{navbox}");
    assert!(navbox.contains("orionml-navbox__above"), "{navbox}");
    assert!(navbox.contains("orionml-navbox__below"), "{navbox}");
    assert!(navbox.contains("data-orionml-doc=\"某页\""), "{navbox}");

    let bad = render("::navbox:\n  [above]\n    only above\n");
    assert!(bad.contains("orionml-template--problem"), "{bad}");
}
