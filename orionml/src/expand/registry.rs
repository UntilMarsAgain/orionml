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
use std::sync::Arc;

use crate::syntax::ast::{Fragment, Node};
use crate::template::pages::{self, TemplatePage, TemplatePages};

use super::ExpandContext;

/// A Rust-written block expander returning node payloads.
///
/// Its signature is the same as the block expander's own: it receives the
/// read-only expansion context and returns the payloads of the nodes that
/// replace the expanded block.
pub type BlockExpander = fn(&ExpandContext) -> Vec<Node>;

/// A Rust-written block expander that returns fragments. Fragments may carry
/// child subtrees and explicit child expansion environments.
pub type FragmentExpander = fn(&ExpandContext) -> Vec<Fragment>;

/// Resolved call information passed to a host-defined ([`HostExpander`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostCall {
    /// Template name after `::`.
    pub name: String,
    /// Arguments in source order, with placeholders resolved to text.
    /// Valueless flags resolve to `"on"`.
    pub args: Vec<(String, String)>,
    /// Dedented body source (or inline call body).
    pub body: String,
    /// Whether the call appeared in an inline position.
    pub inline: bool,
}

/// A host-provided block expander.
///
/// The expander receives a resolved call and returns OrionML source, which is
/// expanded through the normal pipeline (as block source or inline content
/// depending on the call position). Errors become structured diagnostics.
pub trait HostExpander: Send + Sync {
    /// Expands one call to OrionML source, or returns an error message.
    fn expand(&self, call: &HostCall) -> Result<String, String>;
}

/// A registered expander of any flavor.
#[derive(Clone)]
pub enum RegisteredExpander {
    /// Returns plain node payloads.
    Node(BlockExpander),
    /// Returns full fragments with children and environments.
    Fragment(FragmentExpander),
    /// A host-provided expander returning OrionML source.
    Host(Arc<dyn HostExpander>),
}

impl RegisteredExpander {
    /// Runs the expander and returns fragments.
    pub(crate) fn expand(&self, ctx: &ExpandContext) -> Vec<Fragment> {
        match self {
            Self::Node(expander) => expander(ctx).into_iter().map(Fragment::leaf).collect(),
            Self::Fragment(expander) => expander(ctx),
            Self::Host(expander) => crate::template::expand_host_block(ctx, expander.as_ref()),
        }
    }
}

/// A registry mapping template names to block expanders.
#[derive(Clone)]
pub struct ExpanderRegistry {
    expanders: HashMap<String, RegisteredExpander>,
    templates: TemplatePages,
}

impl ExpanderRegistry {
    /// Creates a registry with the built-in meta-blocks registered.
    pub fn new() -> Self {
        let mut registry = Self {
            expanders: HashMap::new(),
            templates: pages::stdlib_pages(),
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
    ) -> Option<RegisteredExpander> {
        self.expanders
            .insert(name.into(), RegisteredExpander::Node(expander))
    }

    /// Registers a fragment expander for the template `name`.
    ///
    /// Returns the previously registered expander, if any.
    pub fn register_fragments(
        &mut self,
        name: impl Into<String>,
        expander: FragmentExpander,
    ) -> Option<RegisteredExpander> {
        self.expanders
            .insert(name.into(), RegisteredExpander::Fragment(expander))
    }

    /// Registers a host-defined expander for the template `name`.
    ///
    /// Returns the previously registered expander, if any.
    pub fn register_host(
        &mut self,
        name: impl Into<String>,
        expander: Arc<dyn HostExpander>,
    ) -> Option<RegisteredExpander> {
        self.expanders
            .insert(name.into(), RegisteredExpander::Host(expander))
    }

    /// Replaces the template page source used after registry lookup.
    pub fn set_template_source(&mut self, templates: TemplatePages) {
        self.templates = templates;
    }

    /// Layers a template page source in front of the current one.
    pub fn layer_template_source(&mut self, templates: TemplatePages) {
        self.templates = pages::layer(templates, self.templates.clone());
    }

    /// Looks up a normalized template page by raw call name.
    pub fn template_page(&self, name: &str) -> Option<TemplatePage> {
        let key = pages::page_key(name)?;
        self.templates.page(&key)
    }

    /// Looks up an already normalized page key directly.
    pub(crate) fn template_page_by_key(&self, key: &str) -> Option<TemplatePage> {
        self.templates.page(key)
    }

    /// Looks up the expander registered for the template `name`.
    pub fn lookup(&self, name: &str) -> Option<RegisteredExpander> {
        self.expanders.get(name).cloned()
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
