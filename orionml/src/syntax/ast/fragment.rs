//! Detached syntax-tree fragments used by expanders and inline parsing.

use std::sync::Arc;

use crate::syntax::scope::ExpansionEnv;

use super::Node;

/// A detached syntax tree fragment: a node payload plus its child fragments.
///
/// Expanders that build subtrees (notably the natural block expander, which
/// runs the inline parser) return fragments; the expansion engine materializes
/// them into the arena, attaching children in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment {
    /// The payload of this fragment's root node.
    pub node: Node,
    /// Child fragments, attached as children of this fragment's node.
    pub children: Vec<Fragment>,
    /// An explicit expansion environment for this fragment and its
    /// descendants; `None` inherits the current task's environment.
    pub env: Option<Arc<ExpansionEnv>>,
}

impl Fragment {
    /// Creates a fragment with no children.
    pub fn leaf(node: Node) -> Self {
        Self {
            node,
            children: Vec::new(),
            env: None,
        }
    }

    /// Creates a fragment with children.
    pub fn new(node: Node, children: Vec<Fragment>) -> Self {
        Self {
            node,
            children,
            env: None,
        }
    }

    /// Attaches an explicit expansion environment to this fragment.
    pub fn with_env(mut self, env: Arc<ExpansionEnv>) -> Self {
        self.env = Some(env);
        self
    }
}
