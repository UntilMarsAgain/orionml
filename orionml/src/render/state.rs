//! Shared per-render state and slug tracking.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};

use super::Features;
use super::Problems;
use super::asset::Asset;
use super::asset::AssetKind;
use super::asset::AssetMode;

/// Per-render state. Lexical nested renders (`<markdown>` slots) reuse the
/// outer state so their resources, features, problem counts and heading slugs
/// merge into the outer product. `::demo` renders use an isolated state.
pub(super) struct RenderState {
    pub(super) heading_slugs: HeadingSlugState,
    pub(super) variant_seq: usize,
    pub(super) svg_seq: usize,
    pub(super) footnote_namespace_seq: usize,
    pub(super) styles: Vec<String>,
    pub(super) scripts: Vec<String>,
    pub(super) assets: Vec<Asset>,
    pub(super) asset_hashes: HashSet<(AssetKind, String)>,
    pub(super) deferred_asset_keys: HashSet<String>,
    pub(super) asset_mode: AssetMode,
    pub(super) features: Features,
    pub(super) problems: Problems,
    pub(super) variant_scope: Option<VariantScope>,
}

impl RenderState {
    pub(super) fn new(asset_mode: AssetMode) -> Self {
        Self {
            heading_slugs: HeadingSlugState::default(),
            variant_seq: 0,
            svg_seq: 0,
            footnote_namespace_seq: 0,
            styles: Vec::new(),
            scripts: Vec::new(),
            assets: Vec::new(),
            asset_hashes: HashSet::new(),
            deferred_asset_keys: HashSet::new(),
            asset_mode,
            features: Features::default(),
            problems: Problems::default(),
            variant_scope: None,
        }
    }
}

/// Recursion budget shared across all nested renderers in one render pass,
/// including isolated `::demo` renders.
#[derive(Default)]
pub(super) struct RenderRecursion {
    depth: Cell<usize>,
    exceeded: Cell<usize>,
}

impl RenderRecursion {
    /// Enters one nested render level if the shared budget allows it.
    pub(super) fn enter(&self, limit: usize) -> bool {
        if self.depth.get() >= limit {
            self.exceeded.set(self.exceeded.get().saturating_add(1));
            false
        } else {
            self.depth.set(self.depth.get() + 1);
            true
        }
    }

    /// Leaves the nested render level entered by [`Self::enter`].
    pub(super) fn leave(&self) {
        self.depth.set(self.depth.get().saturating_sub(1));
    }

    /// Number of nested-render attempts stopped by the recursion budget.
    pub(super) fn exceeded(&self) -> usize {
        self.exceeded.get()
    }
}

#[derive(Clone)]
pub(super) struct VariantScope {
    pub(super) group: String,
    pub(super) value: String,
}

#[derive(Default)]
pub(super) struct HeadingSlugState {
    pub(super) counts: HashMap<String, usize>,
    pub(super) used: HashSet<String>,
}
