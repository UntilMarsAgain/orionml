//! The read-only context handed to every expander.

use indextree::{Arena, NodeId};

use crate::syntax::ast::Node;

use super::registry::ExpanderRegistry;

/// Read-only view handed to every expander.
///
/// Expanders may inspect the whole tree through `arena` and look up other
/// expanders through `registry`, but cannot mutate anything; all mutations
/// happen in the expansion loop via the returned payloads.
pub struct ExpandContext<'a> {
    /// Read-only access to the whole tree.
    pub arena: &'a Arena<Node>,
    /// The node being expanded.
    pub id: NodeId,
    /// The registered block expanders.
    pub registry: &'a ExpanderRegistry,
}
