//! Breadth-first expansion of the syntax tree.
//!
//! Design: the expansion loop owns *all* tree mutations. Expanders are pure
//! functions -- they receive a read-only context (the arena, the node being
//! expanded, the expander registry, and the lexical expansion environment)
//! and return the payloads of the nodes that replace it. The loop then
//! materializes those payloads as new nodes, splices them into the tree in
//! order, and pushes the new ids back onto the queue.
//!
//! Each queued task carries its expansion depth and captured lexical
//! environment (`Arc<ExpansionEnv>`, holding an immutable parent-linked
//! [`crate::syntax::scope::Scope`]). Produced fragments inherit that
//! environment unless an expander attaches an explicit one (a child scope).
//! Call argument values keep placeholder references and are bound to the
//! effective scope when the call node is materialized.
//!
//! This keeps tree manipulation confined to [`expand`] (the `engine`
//! submodule), while expanders still see the whole tree read-only, so they
//! can consult ancestors, siblings, or other documents' results if they
//! ever need to.
//!
//! Expansion is content-driven: nodes carry their own text, so expanders
//! work off the node's content and never need an external line table.
//!
//! Expansion loop (per the pipeline design):
//!
//! 1. Seed the queue with the unsegmented document node that represents the
//!    whole source (created by `Tree::build`);
//! 2. Pop a node id, look up its kind, and dispatch it to the expander for
//!    that kind;
//! 3. The expander returns the payloads of the replacement nodes;
//! 4. The loop replaces the popped node with them, in order, and pushes the
//!    new ids back onto the queue (FIFO, breadth-first);
//! 5. Repeat until the queue is empty or the depth limit is reached.
//!
//! Submodules:
//!
//! - `engine`: the expansion loop, node dispatch and tree splicing (depth
//!   limit included);
//! - `context`: [`ExpandContext`], the read-only view handed to expanders;
//! - `document`: the document expander (invokes the block parser);
//! - `block`: the call block expander (registry dispatch);
//! - `natural`: the natural block expander (parses inline syntax into a
//!   paragraph);
//! - `segment`: the recursive Markdown/call block parser;
//! - [`registry`]: the block expander registry (call blocks dispatch by
//!   template name; unregistered names are routed through the built-in
//!   `::error` meta-block).

mod block;
mod context;
mod document;
mod engine;
mod natural;
pub mod registry;
mod segment;
mod shape;

pub use context::ExpandContext;
#[cfg(test)]
pub(crate) use engine::expand_tree;
pub(crate) use engine::expand_tree_with_env;
pub use engine::{expand, DEFAULT_MAX_DEPTH};

#[cfg(test)]
mod test;
