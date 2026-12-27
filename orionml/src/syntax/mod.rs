//! The syntax tree: the data model shared by every pipeline stage.
//!
//! - [`ast`]: the payload stored on each tree node -- its semantic role
//!   (`Node`) and, for blocks, their kind (`BlockKind`);
//! - [`call`]: call syntax -- parsing of call block headers (`CallHeader`,
//!   `CallArg`), whose parsed form is carried by call blocks;
//! - [`inline`]: inline syntax -- parses a natural block's text content
//!   into inline syntax tree fragments;
//! - [`scope`]: lexical scopes, template values, placeholder syntax and
//!   expansion environments;
//! - [`tree`]: the arena container (`Tree`) that holds the nodes, plus its
//!   construction.
//!
//! The tree structure itself (parent-child and sibling relationships) is
//! provided by `indextree`; this module group defines what the nodes mean.

pub mod ast;
pub mod call;
pub(crate) mod footnote;
pub mod inline;
pub mod scope;
pub mod tree;
