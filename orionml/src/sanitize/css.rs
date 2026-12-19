//! CSS sanitization: remove anything that can close a `<style>` element.

/// Removes every ASCII-case-insensitive `</style` sequence together with
/// everything up to and including the next `>`.
///
/// Matching is byte-oriented so non-ASCII case conversion can never shift
/// offsets; `@import`, `url(...)` and custom properties are preserved.
pub fn sanitize_css(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(position) = find_ci(rest, "</style") {
        out.push_str(&rest[..position]);
        let tail = &rest[position..];
        let end = find_ci(tail, ">").map(|i| i + 1).unwrap_or(tail.len());
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// Finds `needle` in `haystack` using ASCII case-insensitive byte comparison.
pub(crate) fn find_ci(haystack: &str, needle: &str) -> Option<usize> {
    let hay = haystack.as_bytes();
    let needle = needle.as_bytes();
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    hay.windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle))
}

#[cfg(test)]
mod tests {
    use super::sanitize_css;

    #[test]
    fn removes_closing_style_sequences_case_insensitively() {
        assert_eq!(sanitize_css("a</style>b"), "ab");
        assert_eq!(sanitize_css("a</STYLE>b"), "ab");
        assert_eq!(sanitize_css("a</style"), "a");
        assert_eq!(sanitize_css("a</style >b"), "ab");
    }

    #[test]
    fn keeps_non_ascii_offsets_and_import_rules() {
        let css = "İİİİİİİİ</style>x><script>alert(1)</script>";
        let out = sanitize_css(css);
        assert!(!out.contains("</style"), "{out}");
        assert!(out.contains("<script>"), "{out}");
        assert_eq!(
            sanitize_css("@import url(x.css);a{color:red}"),
            "@import url(x.css);a{color:red}"
        );
    }
}
