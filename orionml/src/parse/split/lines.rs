//! Stage 2: line splitting.
//!
//! Splits the preprocessed text into individual lines, each annotated with
//! a 1-based line number.

/// A single source line with its 1-based line number.
#[derive(Debug, Clone)]
pub struct Line<'a> {
    /// 1-based line number.
    pub number: usize,
    /// The line's text, without the trailing newline.
    pub text: &'a str,
}

/// Split preprocessed text into numbered lines.
///
/// Preprocessing guarantees plain LF endings, so splitting on `'\n'` is all
/// that is needed. Note that a trailing newline yields a final empty line:
/// `"a\n"` splits into `["a", ""]`.
pub fn split_lines(text: &str) -> Vec<Line<'_>> {
    text.split('\n')
        .enumerate()
        .map(|(index, text)| Line {
            number: index + 1,
            text,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::split_lines;

    #[test]
    fn empty_input_yields_one_empty_line() {
        let lines = split_lines("");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].number, 1);
        assert_eq!(lines[0].text, "");
    }

    #[test]
    fn single_line_without_newline() {
        let lines = split_lines("hello");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].number, 1);
        assert_eq!(lines[0].text, "hello");
    }

    #[test]
    fn multiple_lines_are_numbered_from_one() {
        let lines = split_lines("one\ntwo\nthree");
        let texts: Vec<_> = lines.iter().map(|l| (l.number, l.text)).collect();
        assert_eq!(texts, vec![(1, "one"), (2, "two"), (3, "three")]);
    }

    #[test]
    fn trailing_newline_yields_final_empty_line() {
        let lines = split_lines("a\nb\n");
        let texts: Vec<_> = lines.iter().map(|l| (l.number, l.text)).collect();
        assert_eq!(texts, vec![(1, "a"), (2, "b"), (3, "")]);
    }

    #[test]
    fn blank_lines_are_preserved() {
        let lines = split_lines("a\n\nb");
        let texts: Vec<_> = lines.iter().map(|l| l.text).collect();
        assert_eq!(texts, vec!["a", "", "b"]);
    }
}
