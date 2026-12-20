//! Template values and their lazy scope-bound resolution.

use std::sync::Arc;

use super::{ExpansionEnv, Scope};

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

    pub(super) fn resolve_with(&self, fallback: &Scope, depth: usize) -> Result<String, String> {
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
