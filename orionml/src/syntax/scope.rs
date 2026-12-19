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
}

impl Value {
    /// Creates a literal text value.
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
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

/// Parses the inside of a `{{ ... }}` placeholder.
pub(crate) fn parse_placeholder_body(inner: &str) -> Result<Placeholder, String> {
    let raw = inner.trim();
    let (optional, rest) = match raw.strip_prefix('?') {
        Some(rest) => (true, rest.trim()),
        None => (false, raw),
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
mod tests {
    use super::*;

    fn text(value: &str) -> Value {
        Value::text(value)
    }

    #[test]
    fn root_scope_has_no_variables() {
        let root = Scope::root();
        assert!(root.lookup("x").is_none());
        assert_eq!(root.resolve_name("x", true).unwrap(), "");
        assert!(root.resolve_name("x", false).is_err());
    }

    #[test]
    fn nested_scopes_shadow_and_resolve_references_in_their_own_scope() {
        let root = Scope::root();
        let outer = Scope::new(
            "B",
            ExpansionShape::Block,
            vec![("key1".to_string(), text("a"))],
            text("b"),
            Some(root),
        )
        .expect("valid scope");
        let inner = Scope::new(
            "C",
            ExpansionShape::Block,
            vec![
                (
                    "key2".to_string(),
                    Value::Ref {
                        name: "key1".to_string(),
                        optional: false,
                        scope: Some(outer.clone()),
                    },
                ),
                ("key1".to_string(), text("z")),
            ],
            Value::Ref {
                name: "body".to_string(),
                optional: false,
                scope: Some(outer.clone()),
            },
            Some(outer.clone()),
        )
        .expect("valid scope");

        // Inner local key1 shadows outer for names written in C.
        assert_eq!(inner.resolve_name("key1", false).unwrap(), "z");
        // key2 is a reference captured in B, so it still resolves B's key1.
        assert_eq!(inner.resolve_name("key2", false).unwrap(), "a");
        // Inner body is a reference captured in B, so it resolves B's body.
        assert_eq!(inner.resolve_name("body", false).unwrap(), "b");
        assert_eq!(outer.resolve_name("body", false).unwrap(), "b");
        // Inner has its own reserved body.
        assert_eq!(inner.resolve_name("template", false).unwrap(), "C");
        assert_eq!(inner.resolve_name("type", false).unwrap(), "block");
    }

    #[test]
    fn optional_and_required_missing_values() {
        let root = Scope::root();
        let optional = Value::reference("missing", true);
        let required = Value::reference("missing", false);
        assert_eq!(optional.resolve(&root).unwrap(), "");
        assert!(required.resolve(&root).is_err());
    }

    #[test]
    fn reference_chains_resolve_without_cycles() {
        let root = Scope::root();
        let b = Scope::new(
            "B",
            ExpansionShape::Block,
            vec![("key1".to_string(), text("a"))],
            text("b"),
            Some(root.clone()),
        )
        .expect("valid scope");
        let c = Scope::new(
            "C",
            ExpansionShape::Block,
            vec![(
                "key2".to_string(),
                Value::Ref {
                    name: "key1".to_string(),
                    optional: false,
                    scope: Some(b.clone()),
                },
            )],
            text("c"),
            Some(b.clone()),
        )
        .expect("valid scope");
        let d = Scope::new(
            "D",
            ExpansionShape::Block,
            vec![(
                "key3".to_string(),
                Value::Ref {
                    name: "key2".to_string(),
                    optional: false,
                    scope: Some(c.clone()),
                },
            )],
            text("d"),
            Some(c.clone()),
        )
        .expect("valid scope");
        assert_eq!(d.resolve_name("key3", false).unwrap(), "a");
    }

    #[test]
    fn parse_value_handles_placeholders_and_escapes() {
        assert_eq!(parse_value("plain", true).unwrap(), text("plain"));
        assert_eq!(
            parse_value("x={{name}}", true).unwrap(),
            Value::Concat(vec![text("x="), Value::reference("name", false)])
        );
        assert_eq!(parse_value("\\{{name}}", true).unwrap(), text("{{name}}"));
        assert!(parse_value("{{unclosed", true).is_err());
        assert_eq!(
            parse_value("{{unclosed", false).unwrap(),
            text("{{unclosed")
        );
    }

    #[test]
    fn duplicate_and_reserved_parameter_names_are_rejected() {
        let duplicate = Scope::new(
            "T",
            ExpansionShape::Block,
            vec![
                ("key".to_string(), text("a")),
                ("key".to_string(), text("b")),
            ],
            text("body"),
            None,
        );
        assert!(duplicate.is_err());

        for reserved in RESERVED_NAMES {
            let scope = Scope::new(
                "T",
                ExpansionShape::Block,
                vec![(reserved.to_string(), text("x"))],
                text("body"),
                None,
            );
            assert!(scope.is_err(), "reserved name `{reserved}` must fail");
        }
    }

    #[test]
    fn inherited_values_resolve_in_their_defining_scope() {
        let root = Scope::root();
        let outer = Scope::new(
            "B",
            ExpansionShape::Block,
            vec![
                ("key1".to_string(), text("outer")),
                (
                    "alias".to_string(),
                    Value::Ref {
                        name: "key1".to_string(),
                        optional: false,
                        scope: None,
                    },
                ),
            ],
            text("body"),
            Some(root),
        )
        .expect("valid scope");
        let inner = Scope::new(
            "C",
            ExpansionShape::Block,
            vec![("key1".to_string(), text("inner"))],
            text("inner-body"),
            Some(outer),
        )
        .expect("valid scope");

        // `alias` is defined in B; its unbound reference to `key1` must
        // resolve in B, not in the shadowing C frame.
        assert_eq!(inner.resolve_name("alias", false).unwrap(), "outer");
        assert_eq!(inner.resolve_name("key1", false).unwrap(), "inner");
    }

    #[test]
    fn placeholder_names_reject_empty_and_braces() {
        assert!(parse_placeholder_body("").is_err());
        assert!(parse_placeholder_body("?").is_err());
        assert!(parse_placeholder_body("a{b").is_err());
        assert_eq!(parse_placeholder_body(" a b ").unwrap().name, "a b");
        assert!(parse_value("x={{a\nb}}", true).is_err());
    }

    #[test]
    fn root_scope_can_define_global_parameters() {
        let root = Scope::root_with_params(vec![
            ("version".to_string(), text("1.2.3")),
            ("empty".to_string(), text("")),
        ])
        .expect("valid root scope");
        assert_eq!(root.resolve_name("version", false).unwrap(), "1.2.3");
        assert_eq!(root.resolve_name("empty", false).unwrap(), "");
        assert!(root.resolve_name("missing", false).is_err());
        assert!(Scope::root_with_params(vec![("body".to_string(), text("x"))]).is_err());
        assert!(Scope::root_with_params(vec![
            ("version".to_string(), text("1")),
            ("version".to_string(), text("2")),
        ])
        .is_err());
    }
}
