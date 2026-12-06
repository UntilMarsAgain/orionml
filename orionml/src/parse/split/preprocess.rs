//! Stage 1: preprocessing.
//!
//! Normalizes the raw source text before anything else touches it:
//!
//! - A leading byte-order mark (U+FEFF) is stripped.
//! - NUL characters (U+0000) are replaced with the Unicode replacement
//!   character (U+FFFD).
//! - All line endings are unified to LF: CRLF (`\r\n`) and lone CR (`\r`)
//!   both become `\n`; existing LF is left untouched.

/// Normalize raw source text.
///
/// See the [module documentation](self) for the exact rules.
pub fn preprocess(input: &str) -> String {
    // Strip a single leading BOM, if present.
    let input = input.strip_prefix('\u{FEFF}').unwrap_or(input);

    // Fast path: nothing left to normalize.
    if !input.contains('\0') && !input.contains('\r') {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            // NUL is not representable in most markup consumers; replace it.
            '\0' => out.push('\u{FFFD}'),
            // CR becomes LF; if it was part of a CRLF pair, swallow the LF.
            '\r' => {
                out.push('\n');
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_is_unchanged() {
        assert_eq!(preprocess(""), "");
    }

    #[test]
    fn plain_text_is_unchanged() {
        assert_eq!(preprocess("hello\nworld"), "hello\nworld");
    }

    #[test]
    fn strips_leading_bom() {
        assert_eq!(preprocess("\u{FEFF}hello"), "hello");
    }

    #[test]
    fn keeps_bom_char_when_not_leading() {
        // Only a *leading* BOM is a signature; elsewhere U+FEFF is kept.
        assert_eq!(preprocess("a\u{FEFF}b"), "a\u{FEFF}b");
    }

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
        assert_eq!(preprocess("a\rb\rc"), "a\nb\nc");
    }

    #[test]
    fn handles_mixed_line_endings() {
        assert_eq!(preprocess("a\r\nb\rc\nd"), "a\nb\nc\nd");
    }

    #[test]
    fn handles_combined_case() {
        assert_eq!(preprocess("\u{FEFF}a\0\r\nb"), "a\u{FFFD}\nb");
    }
}
