use super::*;

use indextree::NodeId;

use crate::syntax::ast::BlockKind::Natural;
use crate::syntax::ast::{BlockKind, ExpansionShape, Fragment, Node};
use crate::syntax::scope::{ExpansionEnv, Scope, Value};
use crate::syntax::tree::Tree;

use super::engine::{align_result, expand_node, expand_node_with_env, replace};
use super::registry::ExpanderRegistry;

mod flow;
mod scopes;
mod shapes;
