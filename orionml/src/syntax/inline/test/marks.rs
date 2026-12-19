use super::*;

#[test]
fn star_emphasis_basics() {
    assert_inline("*a*", vec![em(vec![text("a")])]);
    assert_inline("**a**", vec![strong(vec![text("a")])]);
    assert_inline("***a***", vec![em(vec![strong(vec![text("a")])])]);
    assert_inline("a*b*c", vec![text("a"), em(vec![text("b")]), text("c")]);
}

#[test]
fn star_emphasis_nests() {
    assert_inline(
        "**a *b* c**",
        vec![strong(vec![text("a "), em(vec![text("b")]), text(" c")])],
    );
    assert_inline(
        "*a **b** c*",
        vec![em(vec![text("a "), strong(vec![text("b")]), text(" c")])],
    );
    assert_inline(
        "*foo**bar**baz*",
        vec![em(vec![
            text("foo"),
            strong(vec![text("bar")]),
            text("baz"),
        ])],
    );
}

#[test]
fn star_emphasis_edge_cases() {
    assert_inline("**", vec![text("**")]);
    assert_inline("* a*", vec![text("* a*")]);
    assert_inline("*a *", vec![text("*a *")]);
    assert_inline("*a\nb*", vec![em(vec![text("a"), soft_break(), text("b")])]);
    assert_inline(
        "*a `code` b*",
        vec![em(vec![text("a "), code("code"), text(" b")])],
    );
}

#[test]
fn underscores_are_not_emphasis() {
    assert_inline("_a_", vec![sub(vec![text("a")])]);
    assert_inline("__a__", vec![underline(vec![text("a")])]);
}

// ---- strikethrough -------------------------------------------------------

#[test]
fn strikethrough_basics() {
    assert_inline("~~删除~~", vec![strike(vec![text("删除")])]);
    assert_inline("~~*a*~~", vec![strike(vec![em(vec![text("a")])])]);
    assert_inline(
        "~~a ~~b~~ c~~",
        vec![strike(vec![
            text("a "),
            strike(vec![text("b")]),
            text(" c"),
        ])],
    );
}

#[test]
fn strikethrough_triple_and_edge_cases() {
    assert_inline(
        "~~~文字~~~",
        vec![text("~"), strike(vec![text("文字")]), text("~")],
    );
    assert_inline("~~ 贴边 ~~", vec![text("~~ 贴边 ~~")]);
    assert_inline("~~~~", vec![text("~~~~")]);
    assert_inline("~~a", vec![text("~~a")]);
}

// ---- highlight -----------------------------------------------------------

#[test]
fn highlight_basics() {
    assert_inline("==重点==", vec![highlight(vec![text("重点")])]);
    assert_inline(
        "==**加粗**==",
        vec![highlight(vec![strong(vec![text("加粗")])])],
    );
    assert_inline(
        "==a==b==c==",
        vec![
            highlight(vec![text("a")]),
            text("b"),
            highlight(vec![text("c")]),
        ],
    );
}

#[test]
fn escaped_delimiters_and_code_spans_do_not_close_inline_markers() {
    assert_inline("_a\\_b_", vec![sub(vec![text("a_b")])]);
    assert_inline("^a\\^b^", vec![sup(vec![text("a^b")])]);
    assert_inline(
        "==a `==` b==",
        vec![highlight(vec![text("a "), code("=="), text(" b")])],
    );
    assert_inline("==a \\== b==", vec![highlight(vec![text("a == b")])]);
    assert_inline("$a\\$b$", vec![math("a\\$b", false)]);
}

#[test]
fn highlight_triple_and_edge_cases() {
    assert_inline(
        "===a===",
        vec![text("="), highlight(vec![text("a")]), text("=")],
    );
    assert_inline("== a ==", vec![text("== a ==")]);
    assert_inline("==a", vec![text("==a")]);
    assert_inline("x === y", vec![text("x === y")]);
}

// ---- math ----------------------------------------------------------------

#[test]
fn inline_and_display_math() {
    assert_inline("$E=mc^2$", vec![math("E=mc^2", false)]);
    assert_inline("$$a^2 + b^2 = c^2$$", vec![math("a^2 + b^2 = c^2", true)]);
    assert_inline("$$  a  $$", vec![math("a", true)]);
    assert_inline(
        "上 $a\nb$ 下",
        vec![text("上 "), math("a\nb", false), text(" 下")],
    );
}

#[test]
fn math_edge_cases() {
    assert_inline("$ 5 $", vec![text("$ 5 $")]);
    assert_inline("价格 $5 到 $9", vec![text("价格 $5 到 $9")]);
    assert_inline("`$HOME`", vec![code("$HOME")]);
    assert_inline("\\$5", vec![text("$5")]);
}

// ---- underline / subscript / superscript ---------------------------------

#[test]
fn underline_subscript_superscript_basics() {
    assert_inline("__内容__", vec![underline(vec![text("内容")])]);
    assert_inline("_内容_", vec![sub(vec![text("内容")])]);
    assert_inline("^内容^", vec![sup(vec![text("内容")])]);
    assert_inline(
        "H_2_O 与 E=mc^2^ 与 一__重点__二",
        vec![
            text("H"),
            sub(vec![text("2")]),
            text("O 与 E=mc"),
            sup(vec![text("2")]),
            text(" 与 一"),
            underline(vec![text("重点")]),
            text("二"),
        ],
    );
}

#[test]
fn underline_subscript_superscript_rules() {
    assert_inline(
        "__重点_2_注__",
        vec![underline(vec![
            text("重点"),
            sub(vec![text("2")]),
            text("注"),
        ])],
    );
    assert_inline("___a___", vec![text("___a___")]);
    assert_inline("^^^^a^^^^", vec![text("^^^^a^^^^")]);
    assert_inline("_ 5_", vec![text("_ 5_")]);
    assert_inline("^5 ^", vec![text("^5 ^")]);
    assert_inline("_2 3_", vec![text("_2 3_")]);
    assert_inline("^a b^", vec![text("^a b^")]);
    assert_inline(
        "_a_b_c_",
        vec![sub(vec![text("a")]), text("b"), sub(vec![text("c")])],
    );
    assert_inline(
        "__a__b__c__",
        vec![
            underline(vec![text("a")]),
            text("b"),
            underline(vec![text("c")]),
        ],
    );
    assert_inline(
        "__跨\n行__",
        vec![underline(vec![text("跨"), soft_break(), text("行")])],
    );
    assert_inline(r"\^c\^", vec![text("^c^")]);
}

// ---- wiki links ----------------------------------------------------------

#[test]
fn soft_and_hard_line_breaks() {
    assert_inline("a  \nb", vec![text("a"), hard_break(), text("b")]);
    assert_inline("a   \nb", vec![text("a"), hard_break(), text("b")]);
    assert_inline("a\\\nb", vec![text("a"), hard_break(), text("b")]);
    assert_inline("a\nb", vec![text("a"), soft_break(), text("b")]);
    assert_inline("a \nb", vec![text("a"), soft_break(), text("b")]);
}

#[test]
fn trailing_spaces_at_paragraph_end_are_dropped() {
    assert_inline("a  ", vec![text("a")]);
}

// ---- raw HTML and unimplemented inline calls -----------------------------
