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

/// Names provided by every template scope itself; parameter keys may not
/// reuse them.
const RESERVED_NAMES: [&str; 3] = ["body", "template", "type"];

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
    /// `body`, `template`, or `type`. Globals are visible to every child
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
    /// reserved names `body`, `template`, or `type` (which are always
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
    /// metadata names `body`, `template` or `type` when they are absent here.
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
            "type" => self.kind.map(|kind| {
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

    /// Whether this scope frame is a template-page invocation frame.
    ///
    /// Loop child scopes created by `::each`/`::rows` are variable scopes,
    /// not template-page frames, so inclusion blocks placed inside a loop
    /// template follow the directly enclosing frame.
    pub(crate) fn in_template(&self) -> bool {
        self.template.is_some()
    }

    /// The template name when this frame is a template-page invocation.
    pub(crate) fn template_name(&self) -> Option<&str> {
        self.template.as_deref()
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

/// A template value: literal text, a captured variable reference, or a
/// concatenation of parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// Literal text.
    Text(String),
    /// A reference to variable `name` in `scope` (or in the fallback scope
    /// when unbound, before the engine attaches the lexical environment).
    Ref {
        /// Variable name.
        name: String,
        /// Whether a missing variable resolves to the empty string.
        optional: bool,
        /// Captured lexical scope.
        scope: Option<Arc<Scope>>,
    },
    /// A concatenation of values (a template string with placeholders).
    Concat(Vec<Value>),
    /// Source text captured from a caller environment. Resolves to its text
    /// for interpolation, while block/source insertion uses the captured
    /// environment instead of the current template scope.
    Source {
        /// Captured source text.
        content: String,
        /// Caller environment used to expand inserted block source.
        env: Arc<ExpansionEnv>,
    },
}

impl Value {
    /// Creates a literal text value.
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    /// Creates a source value tied to its defining expansion environment.
    pub(crate) fn source(content: impl Into<String>, env: Arc<ExpansionEnv>) -> Self {
        Self::Source {
            content: content.into(),
            env,
        }
    }

    /// Creates an unbound variable reference.
    pub fn reference(name: impl Into<String>, optional: bool) -> Self {
        Self::Ref {
            name: name.into(),
            optional,
            scope: None,
        }
    }

    /// Captures `scope` for all unbound references inside this value.
    pub fn bind_scope(&mut self, scope: &Arc<Scope>) {
        match self {
            Self::Text(_) => {}
            Self::Ref { scope: bound, .. } => {
                if bound.is_none() {
                    *bound = Some(scope.clone());
                }
            }
            Self::Concat(parts) => {
                for part in parts {
                    part.bind_scope(scope);
                }
            }
            Self::Source { .. } => {}
        }
    }

    /// Resolves this value to text; unbound references fall back to `scope`.
    pub fn resolve(&self, scope: &Scope) -> Result<String, String> {
        self.resolve_with(scope, 0)
    }

    fn resolve_with(&self, fallback: &Scope, depth: usize) -> Result<String, String> {
        if depth > 128 {
            return Err("template variable reference chain is too deep".to_string());
        }
        match self {
            Self::Text(text) => Ok(text.clone()),
            Self::Ref {
                name,
                optional,
                scope,
            } => {
                let scope = scope.as_deref().unwrap_or(fallback);
                scope.resolve_name_with_depth(name, *optional, depth + 1)
            }
            Self::Concat(parts) => {
                let mut out = String::new();
                for part in parts {
                    out.push_str(&part.resolve_with(fallback, depth)?);
                }
                Ok(out)
            }
            Self::Source { content, .. } => Ok(content.clone()),
        }
    }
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

/// A parsed placeholder inside `{{...}}`.
pub(crate) struct Placeholder {
    pub(crate) name: String,
    pub(crate) optional: bool,
}

/// Resolves placeholders present in `scope` inside literal/template text,
/// keeping unknown placeholders and `{{@...}}` forms literal. `\\{{` becomes
/// a literal `{{`.
pub(crate) fn resolve_placeholders_literal(text: &str, scope: &Scope) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("\\{{") {
            out.push_str("{{");
            rest = after;
            continue;
        }
        if let Some(after) = rest.strip_prefix("{{") {
            let Some(end) = after.find("}}") else {
                out.push_str("{{");
                rest = after;
                continue;
            };
            let used = 2 + end + 2;
            match parse_placeholder_body(&after[..end]) {
                Ok(placeholder) if !placeholder.name.starts_with('@') => {
                    match scope.resolve_name(&placeholder.name, placeholder.optional) {
                        Ok(value) => out.push_str(&value),
                        Err(_) => out.push_str(&rest[..used]),
                    }
                }
                _ => out.push_str(&rest[..used]),
            }
            rest = &after[end + 2..];
            continue;
        }
        let ch = rest.chars().next().expect("non-empty rest");
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    out
}

/// Parses the inside of a `{{ ... }}` placeholder.
pub(crate) fn parse_placeholder_body(inner: &str) -> Result<Placeholder, String> {
    let raw = inner.trim();
    let (optional, rest) = match raw.strip_prefix('?') {
        Some(rest) => (true, rest.trim()),
        None => (false, raw),
    };
    let rest = match rest.strip_prefix('@') {
        Some(rest) => rest.trim(),
        None => rest,
    };
    if rest.is_empty() {
        return Err("placeholder name cannot be empty".to_string());
    }
    if rest.contains(['{', '}']) {
        return Err("placeholder name cannot contain braces".to_string());
    }
    Ok(Placeholder {
        name: rest.to_string(),
        optional,
    })
}

/// Parses a raw argument value into a [`Value`], recognizing `{{...}}`
/// placeholders unless `placeholders` is false.
pub(crate) fn parse_value(input: &str, placeholders: bool) -> Result<Value, String> {
    if !placeholders {
        return Ok(Value::text(input.to_string()));
    }

    let mut parts: Vec<Value> = Vec::new();
    let mut text = String::new();
    let mut i = 0usize;
    while i < input.len() {
        let rest = &input[i..];
        if rest.starts_with("\\{{") {
            text.push_str("{{");
            i += 3;
            continue;
        }
        if let Some(after) = rest.strip_prefix("{{") {
            let close = after.find("}}").filter(|&end| !after[..end].contains('\n'));
            let Some(end) = close else {
                return Err("placeholder is not closed".to_string());
            };
            if !text.is_empty() {
                parts.push(Value::Text(std::mem::take(&mut text)));
            }
            let placeholder = parse_placeholder_body(&after[..end])?;
            parts.push(Value::Ref {
                name: placeholder.name,
                optional: placeholder.optional,
                scope: None,
            });
            i += 2 + end + 2;
            continue;
        }
        let ch = rest.chars().next().expect("non-empty rest");
        text.push(ch);
        i += ch.len_utf8();
    }
    if !text.is_empty() {
        parts.push(Value::Text(text));
    }
    Ok(match parts.len() {
        0 => Value::text(String::new()),
        1 => parts.pop().expect("one part"),
        _ => Value::Concat(parts),
    })
}

#[cfg(test)]
mod test;
