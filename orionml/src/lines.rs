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
