//! The pipeline driver: preprocess, build the tree, and expand it.
//!
//! [`Parser`] is the main entry point for downstream callers: create it
//! (built-in meta-blocks are registered and the depth limit is set to
//! [`DEFAULT_MAX_DEPTH`]), register custom block expanders or adjust
//! `max_depth`, then call [`Parser::parse`].

use crate::expand::registry::{BlockExpander, ExpanderRegistry, RegisteredExpander};
use crate::expand::DEFAULT_MAX_DEPTH;
use crate::syntax::scope::{ExpansionEnv, Scope, Value};
use crate::syntax::tree::Tree;
use crate::template::pages::TemplatePages;

/// A configured OrionML parser.
#[derive(Clone)]
pub struct Parser {
    /// The registered block expanders (built-in meta-blocks included).
    registry: ExpanderRegistry,
    /// Maximum expansion depth: the document node is at depth 0, and each
    /// expansion produces nodes one level deeper; nodes at depth
    /// `>= max_depth` are left unexpanded. Defaults to
    /// [`DEFAULT_MAX_DEPTH`] (64).
    pub max_depth: usize,
    /// Global variables mounted in the root lexical scope.
    globals: Vec<(String, Value)>,
}

impl Parser {
    /// Creates a parser with the built-in meta-blocks registered and the
    /// default depth limit ([`DEFAULT_MAX_DEPTH`]).
    pub fn new() -> Self {
        Self {
            registry: ExpanderRegistry::new(),
            max_depth: DEFAULT_MAX_DEPTH,
            globals: Vec::new(),
        }
    }

    /// Defines a global variable in the root lexical scope.
    ///
    /// The value is literal text available to every placeholder resolved
    /// under this parser's root scope. Defining the same name twice, using
    /// an empty name, or using a reserved name (`body`, `template`, `type`)
    /// returns an error.
    pub fn define_variable(
        &mut self,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<(), String> {
        let mut globals = self.globals.clone();
        globals.push((name.into(), Value::text(value)));
        Scope::root_with_params(globals.clone())?;
        self.globals = globals;
        Ok(())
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
    ) -> Option<RegisteredExpander> {
        self.registry.register(name, expander)
    }

    /// Registers a fragment expander for the template `name`.
    ///
    /// Returns the expander previously registered under `name`, if any.
    pub fn register_fragments(
        &mut self,
        name: impl Into<String>,
        expander: crate::expand::registry::FragmentExpander,
    ) -> Option<RegisteredExpander> {
        self.registry.register_fragments(name, expander)
    }

    /// Replaces the template page source with `templates`.
    pub fn set_templates(&mut self, templates: TemplatePages) {
        self.registry.set_template_source(templates);
    }

    /// Layers `templates` in front of the current template page source.
    pub fn layer_templates(&mut self, templates: TemplatePages) {
        self.registry.layer_template_source(templates);
    }

    /// Builder-style variant of [`Parser::layer_templates`].
    pub fn with_templates(mut self, templates: TemplatePages) -> Self {
        self.layer_templates(templates);
        self
    }

    /// Looks up a template page by name (normalizing the key).
    pub fn template_page(&self, name: &str) -> Option<crate::template::pages::TemplatePage> {
        self.registry.template_page(name)
    }

    /// Runs the pipeline from source text up to (but not including) HTML
    /// rendering:
    ///
    /// 1. Preprocess the source (replace NUL, normalize line endings);
    /// 2. Build the syntax tree: a root node, with the whole cleaned text
    ///    carried underneath it as a single unsegmented document node;
    /// 3. Expand the tree breadth-first until the queue is empty or the
    ///    depth limit is reached, starting from the root scope containing
    ///    any global variables defined with [`Parser::define_variable`].
    ///
    /// Returns the expanded syntax tree.
    pub fn parse(&self, source: &str) -> Tree {
        // 1. Preprocessing.
        let cleaned = crate::source::preprocess::preprocess(source);

        // 2. Build the syntax tree: the document node takes ownership of
        //    the whole cleaned text.
        let mut tree = Tree::build(cleaned);

        // 3. BFS expansion under the configured root scope.
        let root = Scope::root_with_params(self.globals.clone())
            .expect("parser global variables are validated when defined");
        let env = ExpansionEnv::new(root, true);
        crate::expand::expand_tree_with_env(&mut tree, &self.registry, self.max_depth, &env);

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
