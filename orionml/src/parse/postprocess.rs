//! Step 3 of parsing: post-processing (stage 6).
//!
//! Runs after recursive expansion and before HTML translation: a place to
//! attach structural information, normalize the tree, and deal with the
//! errors collected during expansion.

use crate::ast::{ParseError, Tree};

/// Post-process the expanded tree.
///
/// TODO(stage-6): implement post-processing.
pub fn postprocess(_tree: &mut Tree, _errors: Vec<ParseError>) {
    todo!("stage 6: post-processing");
}
