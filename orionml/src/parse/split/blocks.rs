//! Stage 3: block splitting and classification.
//!
//! Groups consecutive lines into blocks and assigns each block a kind.
//! The classification rules are not defined yet.

use crate::ast::BlockKind;
use crate::parse::split::lines::Line;

/// A block of consecutive source lines, with its classification.
#[derive(Debug, Clone)]
pub struct Block {
    /// The block's classification.
    pub kind: BlockKind,
    /// 1-based inclusive range of source lines covered by this block.
    pub first_line: usize,
    pub last_line: usize,
    /// The block's raw text (its lines joined with LF).
    pub text: String,
}

/// Split numbered lines into classified blocks.
///
/// TODO(stage-3): implement block splitting and classification.
pub fn split_blocks(_lines: &[Line<'_>]) -> Vec<Block> {
    todo!("stage 3: block splitting and classification")
}
