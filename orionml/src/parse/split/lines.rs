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
/// TODO(stage-2): implement line splitting.
pub fn split_lines(_text: &str) -> Vec<Line<'_>> {
    todo!("stage 2: line splitting")
}
