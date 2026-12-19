//! Block-level expansion entry points: document segmentation result
//! dispatch, natural block expansion and call block expansion.

mod block;
mod document;
mod natural;

pub(super) use block::expand_block;
pub(super) use document::expand_document;
pub(super) use natural::expand_natural;
