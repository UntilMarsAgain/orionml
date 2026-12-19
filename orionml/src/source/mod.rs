//! Source text handling: the first contact with the raw source.
//!
//! - [`preprocess`]: the first pipeline stage -- replace NUL characters
//!   and normalize line endings to LF;
//! - [`lines`]: an auxiliary line-oriented tool (numbered line splitting)
//!   for recognition and diagnostics; nodes carry their own content, so
//!   line-based views are not a mandatory pipeline stage.

pub mod lines;
pub mod preprocess;
