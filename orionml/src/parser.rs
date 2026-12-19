//! The pipeline driver: preprocess, build the tree, and expand it.
//!
//! [`Parser`] is the main entry point for downstream callers: create it
//! (built-in meta-blocks are registered and the depth limit is set to
//! [`DEFAULT_MAX_DEPTH`]), register custom block expanders or adjust
//! `max_depth`, then call [`Parser::parse`].

use crate::expand::registry::{BlockExpander, ExpanderRegistry};
use crate::expand::DEFAULT_MAX_DEPTH;
use crate::syntax::tree::Tree;

/// A configured OrionML parser.
pub struct Parser {
    /// The registered block expanders (built-in meta-blocks included).
    registry: ExpanderRegistry,
    /// Maximum expansion depth: the document node is at depth 0, and each
    /// expansion produces nodes one level deeper; nodes at depth
    /// `>= max_depth` are left unexpanded. Defaults to
    /// [`DEFAULT_MAX_DEPTH`] (64).
    pub max_depth: usize,
}

impl Parser {
    /// Creates a parser with the built-in meta-blocks registered and the
    /// default depth limit ([`DEFAULT_MAX_DEPTH`]).
    pub fn new() -> Self {
        Self {
            registry: ExpanderRegistry::new(),
            max_depth: DEFAULT_MAX_DEPTH,
        }
    }

    /// Registers `expander` for the template `name`.
    ///
    /// Returns the expander previously registered under `name`, if any:
    /// built-in meta-blocks and earlier registrations can be overridden by
    /// registering the same name.
    pub fn register(
        &mut self,
        name: impl Into<String>,
        expander: BlockExpander,
    ) -> Option<BlockExpander> {
        self.registry.register(name, expander)
    }

    /// Runs the pipeline from source text up to (but not including) HTML
    /// rendering:
    ///
    /// 1. Preprocess the source (replace NUL, normalize line endings);
    /// 2. Build the syntax tree: a root node, with the whole cleaned text
    ///    carried underneath it as a single unsegmented document node;
    /// 3. Expand the tree breadth-first until the queue is empty or the
    ///    depth limit is reached.
    ///
    /// Returns the expanded syntax tree.
    pub fn parse(&self, source: &str) -> Tree {
        // 1. Preprocessing.
        let cleaned = crate::source::preprocess::preprocess(source);

        // 2. Build the syntax tree: the document node takes ownership of
        //    the whole cleaned text.
        let mut tree = Tree::build(cleaned);

        // 3. BFS expansion.
        crate::expand::expand_tree(&mut tree, &self.registry, self.max_depth);

        tree
    }
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod test;
