//! Block expander registry: maps template names to Rust-written expanders.
//!
//! A call block carries its parsed header, whose `name` selects the
//! expander to run. The block expander looks the name up in an
//! [`ExpanderRegistry`] and invokes the registered expander.
//!
//! Built-in template implementations -- meta-blocks -- are registered when
//! a registry is created ([`ExpanderRegistry::new`]), so external
//! registrations made afterwards override them by name.

use std::collections::HashMap;

use crate::syntax::ast::Node;

use super::ExpandContext;

/// A Rust-written block expander.
///
/// Its signature is the same as the block expander's own: it receives the
/// read-only expansion context and returns the payloads of the nodes that
/// replace the expanded block.
pub type BlockExpander = fn(&ExpandContext) -> Vec<Node>;

/// A registry mapping template names to block expanders.
#[derive(Clone)]
pub struct ExpanderRegistry {
    expanders: HashMap<String, BlockExpander>,
}

impl ExpanderRegistry {
    /// Creates a registry with the built-in meta-blocks registered.
    pub fn new() -> Self {
        let mut registry = Self {
            expanders: HashMap::new(),
        };
        crate::template::register_meta_blocks(&mut registry);
        registry
    }

    /// Registers `expander` for the template `name`.
    ///
    /// Returns the expander previously registered under `name`, if any:
    /// registering an existing name (a meta-block or an earlier external
    /// registration) overrides it.
    pub fn register(
        &mut self,
        name: impl Into<String>,
        expander: BlockExpander,
    ) -> Option<BlockExpander> {
        self.expanders.insert(name.into(), expander)
    }

    /// Looks up the expander registered for the template `name`.
    pub fn lookup(&self, name: &str) -> Option<BlockExpander> {
        self.expanders.get(name).copied()
    }
}

impl Default for ExpanderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noop_expander(_ctx: &ExpandContext) -> Vec<Node> {
        Vec::new()
    }

    #[test]
    fn lookup_of_an_unregistered_name_returns_none() {
        let registry = ExpanderRegistry::new();
        assert!(registry.lookup("missing").is_none());
    }

    #[test]
    fn register_makes_the_expander_available_under_its_name() {
        let mut registry = ExpanderRegistry::new();
        assert!(registry.register("custom", noop_expander).is_none());
        assert!(registry.lookup("custom").is_some());
    }

    #[test]
    fn registering_an_existing_name_reports_the_previous_expander() {
        let mut registry = ExpanderRegistry::new();
        registry.register("custom", noop_expander);
        assert!(registry.register("custom", noop_expander).is_some());
    }
}
