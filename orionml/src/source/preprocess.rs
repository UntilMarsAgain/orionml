//! Preprocessing: the first stage of the parsing pipeline.
//!
//! Performs two kinds of cleanup on the source text:
//!
//! 1. Replace every U+0000 (NUL) character with U+FFFD (replacement character)
//!    -- NUL carries no legal meaning in text;
//! 2. Normalize line endings to LF (`\n`): CRLF (`\r\n`) and lone CR (`\r`)
//!    are both normalized to `\n`, so that later line splitting and line
//!    numbering only have to deal with a single line ending.

/// Preprocesses the source text.
///
/// - U+0000 -> U+FFFD;
/// - `\r\n` -> `\n`, and a lone `\r` -> `\n`.
///
/// Everything else is preserved as-is.
pub fn preprocess(source: &str) -> String {
    // Fast path: no changes needed when the text contains neither NUL nor CR.
    if !source.contains('\0') && !source.contains('\r') {
        return source.to_string();
    }

    // Iterate over chars (not bytes) so that multi-byte UTF-8 sequences stay
    // intact.
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\0' => out.push('\u{FFFD}'),
            '\r' => {
                out.push('\n');
                // CRLF counts as a single line ending: swallow the `\n` that
                // follows a `\r`.
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
            }
            // Pass everything else through unchanged.
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_nul_with_replacement_char() {
        assert_eq!(preprocess("a\0b"), "a\u{FFFD}b");
    }

    #[test]
    fn normalizes_crlf_to_lf() {
        assert_eq!(preprocess("a\r\nb\r\n"), "a\nb\n");
    }

    #[test]
    fn normalizes_lone_cr_to_lf() {
        assert_eq!(preprocess("a\rb\r"), "a\nb\n");
    }

    #[test]
    fn handles_mixed_input() {
        assert_eq!(preprocess("\0\r\nx\ry\0\n"), "\u{FFFD}\nx\ny\u{FFFD}\n");
    }

    #[test]
    fn keeps_clean_text_unchanged() {
        let text = "hello\n世界\n";
        assert_eq!(preprocess(text), text);
    }

    #[test]
    fn preserves_multibyte_utf8() {
        assert_eq!(preprocess("中文\0中文\r\n中文"), "中文\u{FFFD}中文\n中文");
    }
}
