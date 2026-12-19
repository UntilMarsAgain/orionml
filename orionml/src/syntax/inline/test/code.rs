use super::*;

#[test]
fn inline_code_basics() {
    assert_inline("`code`", vec![code("code")]);
    assert_inline("``a ` b``", vec![code("a ` b")]);
}

#[test]
fn inline_code_folds_newlines_and_trims_one_space() {
    assert_inline("`a\nb`", vec![code("a b")]);
    assert_inline("` a `", vec![code("a")]);
    assert_inline("`  `", vec![code("  ")]);
    assert_inline("` a\nb `", vec![code("a b")]);
}

#[test]
fn unmatched_backticks_stay_text() {
    assert_inline("`a", vec![text("`a")]);
    assert_inline("``a`", vec![text("``a`")]);
}

#[test]
fn inline_code_does_not_parse_markup_inside() {
    assert_inline("`*a* [[x]] $y$`", vec![code("*a* [[x]] $y$")]);
}

// ---- backslash escapes ---------------------------------------------------

#[test]
fn backslash_escapes_ascii_punctuation_only() {
    assert_inline(r"\*not\*", vec![text("*not*")]);
    assert_inline(r"\\", vec![text("\\")]);
    assert_inline(r"\a", vec![text("\\a")]);
    assert_inline(r"\[x](u)", vec![text("[x](u)")]);
    assert_inline(r"\_a\_", vec![text("_a_")]);
}

#[test]
fn backslash_before_newline_is_hard_break() {
    assert_inline("a\\\nb", vec![text("a"), hard_break(), text("b")]);
}

// ---- entities ------------------------------------------------------------

#[test]
fn entities_are_decoded() {
    assert_inline("&amp;", vec![text("&")]);
    assert_inline("&copy;", vec![text("©")]);
    assert_inline("&#123;", vec![text("{")]);
    assert_inline("&#x1F600;", vec![text("😀")]);
    assert_inline("&#X1f600;", vec![text("😀")]);
    assert_inline("&frac12;", vec![text("½")]);
}

#[test]
fn invalid_entities_stay_text() {
    assert_inline("&#xD800;", vec![text("&#xD800;")]);
    assert_inline("&#;", vec![text("&#;")]);
    assert_inline("&amp", vec![text("&amp")]);
    assert_inline("&nope;", vec![text("&nope;")]);
}

#[test]
fn decoded_entities_are_not_reprocessed() {
    assert_inline("&amp;lt;", vec![text("&lt;")]);
    assert_inline("&ast;x&ast;", vec![text("*x*")]);
}

// ---- angle autolinks -----------------------------------------------------

#[test]
fn raw_html_is_disabled_by_default() {
    assert_inline("<span>", vec![text("<span>")]);
    assert_inline("<div>raw</div>", vec![text("<div>raw</div>")]);
    assert_inline("&lt;b&gt;", vec![text("<b>")]);
}
