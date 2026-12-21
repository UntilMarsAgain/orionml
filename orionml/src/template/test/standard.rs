use super::*;

#[test]
fn callout_family_and_fold_render_expected_shapes() {
    let note = render("::note title=注意:\n  body **text**\n");
    assert!(
        note.contains("orionml-callout orionml-callout--note"),
        "{note}"
    );
    assert!(note.contains("orionml-callout__mark"), "{note}");
    assert!(note.contains("注意"), "{note}");
    assert!(note.contains("<strong>text</strong>"), "{note}");

    let fold = render("::note collapsible=closed title=折叠:\n  body\n");
    assert!(
        fold.contains("<details class=\"orionml-callout__details\">"),
        "{fold}"
    );
    assert!(
        fold.contains("<summary class=\"orionml-callout__title\">"),
        "{fold}"
    );
    assert!(fold.contains("orionml-callout__mark"), "{fold}");

    let direct_callout = render("::callout tone=info:\n  content\n");
    assert!(
        direct_callout.contains("orionml-callout orionml-callout--info"),
        "{direct_callout}"
    );
    assert!(
        !direct_callout.contains("orionml-template--problem"),
        "{direct_callout}"
    );
    assert!(
        direct_callout.contains("<p>content</p>"),
        "{direct_callout}"
    );

    let tip = render("::tip:\n  t\n");
    assert!(tip.contains("orionml-callout--tip"), "{tip}");
    let warning = render("::warning:\n  w\n");
    assert!(warning.contains("orionml-callout--warning"), "{warning}");
    let danger = render("::danger:\n  d\n");
    assert!(danger.contains("orionml-callout--danger"), "{danger}");
    let error = render("::error:\n  e\n");
    assert!(error.contains("orionml-callout--error"), "{error}");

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
