//! Per-document link reference definition collection.

use std::collections::HashMap;

use indextree::NodeId;

use crate::syntax::ast::Node;
use crate::syntax::footnote::normalize_label;
use crate::syntax::tree::Tree;

#[derive(Debug, Clone)]
pub(super) struct LinkDefinition {
    pub(super) target: String,
    pub(super) title: Option<String>,
}

#[derive(Debug, Default)]
pub(super) struct LinkDefinitions {
    definitions: HashMap<String, LinkDefinition>,
}

impl LinkDefinitions {
    pub(super) fn new(tree: &Tree) -> Self {
        let mut definitions = HashMap::new();
        collect(tree, tree.root, &mut definitions);
        Self { definitions }
    }

    pub(super) fn get(&self, label: &str) -> Option<&LinkDefinition> {
        self.definitions.get(label)
    }
}

fn collect(tree: &Tree, parent: NodeId, definitions: &mut HashMap<String, LinkDefinition>) {
    for child in parent.children(&tree.arena) {
        let Some(node) = tree.arena.get(child).map(|node| node.get()) else {
            continue;
        };
        if let Node::LinkDefinition {
            label,
            target,
            title,
        } = node
        {
            if let Some(label) = normalize_label(label) {
                definitions.entry(label).or_insert_with(|| LinkDefinition {
                    target: target.clone(),
                    title: title.clone(),
                });
            }
            continue;
        }
        collect(tree, child, definitions);
    }
}
