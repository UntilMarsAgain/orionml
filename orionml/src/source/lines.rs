//! Line splitting and line numbering: an auxiliary tool.
//!
//! Nodes carry their own content, so this is no longer a mandatory pipeline
//! stage; line-based views remain useful where line structure matters
//! (line-oriented recognition, diagnostics that report line numbers).

/// A single source line with its line number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line<'a> {
    /// Line number, 0-based.
    pub number: usize,
    /// Line content, without the line terminator.
    pub text: &'a str,
}

/// Splits the source text into numbered lines.
///
/// The source is expected to be preprocessed (line endings already
/// normalized to LF), so splitting on `\n` is sufficient. A trailing line
/// terminator does not introduce a phantom empty line; an empty source
/// yields no lines at all.
pub fn split_lines(source: &str) -> Vec<Line<'_>> {
    if source.is_empty() {
        return Vec::new();
    }

    let mut lines: Vec<Line<'_>> = source
        .split('\n')
        .enumerate()
        .map(|(number, text)| Line { number, text })
        .collect();

    // A trailing newline terminates the last line; it does not start a new
    // (empty) one.
    if source.ends_with('\n') {
        lines.pop();
    }

    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_source_yields_no_lines() {
        assert_eq!(split_lines(""), Vec::new());
    }

    #[test]
    fn splits_on_newline_without_terminators() {
        assert_eq!(
            split_lines("a\nb"),
            vec![
                Line {
                    number: 0,
                    text: "a"
                },
                Line {
                    number: 1,
                    text: "b"
                },
            ]
        );
    }

    #[test]
    fn trailing_terminator_does_not_create_a_phantom_line() {
        assert_eq!(
            split_lines("a\nb\n"),
            vec![
                Line {
                    number: 0,
                    text: "a"
                },
                Line {
                    number: 1,
                    text: "b"
                },
            ]
        );
    }

    #[test]
    fn blank_lines_are_kept_as_empty_lines() {
        assert_eq!(
            split_lines("a\n\nb\n"),
            vec![
                Line {
                    number: 0,
                    text: "a"
                },
                Line {
                    number: 1,
                    text: ""
                },
                Line {
                    number: 2,
                    text: "b"
                },
            ]
        );
    }

    #[test]
    fn lone_terminator_is_one_empty_line() {
        assert_eq!(
            split_lines("\n"),
            vec![Line {
                number: 0,
                text: ""
            }]
        );
    }
}
