//! Lexical scopes, template values and placeholder parsing.
//!
//! A [`Scope`] is one frame of the immutable lexical environment captured by
//! expansion tasks. A [`Value`] is either literal text, a reference to a
//! variable in a captured scope, or a concatenation of values (a template
//! string such as `"prefix {{name}} suffix"`).
//!
//! Placeholder syntax:
//!
//! - `{{name}}` is a required variable reference;
//! - `{{?name}}` is optional (missing resolves to the empty string);
//! - `\{{` is an escaped literal `{{`.

use std::sync::Arc;

use crate::syntax::ast::ExpansionShape;

mod placeholder;
#[cfg(test)]
mod test;
mod value;

pub(crate) use placeholder::{parse_placeholder_body, parse_value, resolve_placeholders_literal};
pub use value::Value;

/// Names provided by every template scope itself; parameter keys may not
/// reuse them.
const RESERVED_NAMES: [&str; 3] = ["body", "template", "layout"];

/// A lexical scope frame, linked to its parent scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    template: Option<String>,
    kind: Option<ExpansionShape>,
    body: Option<Value>,
    params: Vec<(String, Value)>,
    parent: Option<Arc<Scope>>,
}

impl Scope {
    /// Creates an empty root scope (no variables defined).
    pub fn root() -> Arc<Self> {
        Self::root_with_params(Vec::new()).expect("an empty root scope is valid")
    }

    /// Creates a root scope with global variables.
    ///
    /// Parameter names must be unique and may not use the reserved names
    /// `body`, `template`, or `layout`. Globals are visible to every child
    /// scope through the parent chain.
    pub fn root_with_params(params: Vec<(String, Value)>) -> Result<Arc<Self>, String> {
        validate_params(&params)?;
        Ok(Arc::new(Self {
            template: None,
            kind: None,
            body: None,
            params,
            parent: None,
        }))
    }

    /// Creates a template-call scope with a parent link.
    ///
    /// Parameter names must be unique within the frame and may not use the
    /// reserved names `body`, `template`, or `layout` (which are always
    /// provided by the frame itself).
    pub fn new(
        template: impl Into<String>,
        kind: ExpansionShape,
        params: Vec<(String, Value)>,
        body: Value,
        parent: Option<Arc<Scope>>,
    ) -> Result<Arc<Self>, String> {
        validate_params(&params)?;
        Ok(Arc::new(Self {
            template: Some(template.into()),
            kind: Some(kind),
            body: Some(body),
            params,
            parent,
        }))
    }

    /// Creates a child data scope (used by meta-template loops) that adds
    /// parameters on top of `parent` without shadowing the reserved template
    /// metadata names `body`, `template` or `layout` when they are absent here.
    pub fn child(params: Vec<(String, Value)>, parent: Arc<Scope>) -> Result<Arc<Self>, String> {
        validate_params(&params)?;
        Ok(Arc::new(Self {
            template: None,
            kind: None,
            body: None,
            params,
            parent: Some(parent),
        }))
    }

    fn lookup_scoped(&self, name: &str) -> Option<(&Scope, Value)> {
        if let Some(value) = self.lookup_local(name) {
            return Some((self, value));
        }
        self.parent.as_deref()?.lookup_scoped(name)
    }

    /// Looks a variable up in this scope only (reserved names first).
    pub fn lookup_local(&self, name: &str) -> Option<Value> {
        match name {
            "body" => self.body.clone(),
            "template" => self.template.as_ref().map(|name| Value::text(name.clone())),
            "layout" => self.kind.map(|kind| {
                Value::text(match kind {
                    ExpansionShape::Block => "block",
                    ExpansionShape::Inline => "inline",
                })
            }),
            _ => self
                .params
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone()),
        }
    }

    /// Looks a variable up along the lexical scope chain.
    pub fn lookup(&self, name: &str) -> Option<Value> {
        self.lookup_scoped(name).map(|(_, value)| value)
    }

    /// Whether this scope is inside a template-page invocation.
    ///
    /// Loop child scopes created by `::each`/`::rows` are variable scopes,
    /// not template-page frames, so the lookup walks the parent chain to find
    /// the nearest enclosing template-page frame.
    pub(crate) fn in_template(&self) -> bool {
        self.template.is_some()
            || self
                .parent
                .as_ref()
                .is_some_and(|parent| parent.in_template())
    }

    /// The name of the nearest enclosing template-page invocation, if any.
    pub(crate) fn template_name(&self) -> Option<&str> {
        if let Some(template) = self.template.as_deref() {
            Some(template)
        } else {
            self.parent
                .as_ref()
                .and_then(|parent| parent.template_name())
        }
    }

    /// Resolves variable `name` at this scope, applying optional semantics.
    pub fn resolve_name(&self, name: &str, optional: bool) -> Result<String, String> {
        self.resolve_name_with_depth(name, optional, 0)
    }

    fn resolve_name_with_depth(
        &self,
        name: &str,
        optional: bool,
        depth: usize,
    ) -> Result<String, String> {
        if depth > 128 {
            return Err("template variable reference chain is too deep".to_string());
        }
        match self.lookup_scoped(name) {
            // Resolve in the frame that defined the value, so an inner
            // shadowing variable cannot capture an outer definition.
            Some((frame, value)) => value.resolve_with(frame, depth + 1),
            None if optional => Ok(String::new()),
            None => Err(format!("undefined template variable `{name}`")),
        }
    }

    /// Resolves a value in this scope (unbound references use this scope).
    pub fn resolve_value(&self, value: &Value) -> Result<String, String> {
        value.resolve_with(self, 0)
    }
}

/// Validates parameter names for a scope frame.
fn validate_params(params: &[(String, Value)]) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for (name, _) in params {
        if name.is_empty() {
            return Err("template variable name cannot be empty".to_string());
        }
        if RESERVED_NAMES.contains(&name.as_str()) {
            return Err(format!("template variable `{name}` is reserved"));
        }
        if !seen.insert(name.as_str()) {
            return Err(format!("duplicate template variable `{name}`"));
        }
    }
    Ok(())
}

/// The expansion environment attached to a queued task/node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpansionEnv {
    /// Lexical scope captured by the node.
    pub scope: Arc<Scope>,
    /// Whether natural blocks in this source recognize `{{...}}` placeholders.
    /// Resolved value text is inserted with this disabled (single-pass).
    pub recognize_placeholders: bool,
}

impl ExpansionEnv {
    /// Creates the root environment for a document (empty scope, placeholders
    /// enabled).
    pub fn root() -> Arc<Self> {
        Arc::new(Self {
            scope: Scope::root(),
            recognize_placeholders: true,
        })
    }

    /// Creates an environment with an explicit scope and placeholder mode.
    pub fn new(scope: Arc<Scope>, recognize_placeholders: bool) -> Arc<Self> {
        Arc::new(Self {
            scope,
            recognize_placeholders,
        })
    }
}
