//! Shared per-render state and slug tracking.

use std::collections::{HashMap, HashSet};

use super::Features;
use super::Problems;
use super::asset::Asset;
use super::asset::AssetKind;
use super::asset::AssetMode;

/// Shared per-render state. Nested renders reuse the same state so their
/// resources, features, problem counts and heading slugs merge into the
/// outer product.
pub(super) struct RenderState {
    pub(super) heading_slugs: HeadingSlugState,
    pub(super) variant_seq: usize,
    pub(super) svg_seq: usize,
    pub(super) styles: Vec<String>,
    pub(super) scripts: Vec<String>,
    pub(super) assets: Vec<Asset>,
    pub(super) asset_hashes: HashSet<(AssetKind, String)>,
    pub(super) deferred_asset_keys: HashSet<String>,
    pub(super) asset_mode: AssetMode,
    pub(super) features: Features,
    pub(super) problems: Problems,
    pub(super) variant_scope: Option<VariantScope>,
    pub(super) nested_depth: usize,
}

impl RenderState {
    pub(super) fn new(asset_mode: AssetMode) -> Self {
        Self {
            heading_slugs: HeadingSlugState::default(),
            variant_seq: 0,
            svg_seq: 0,
            styles: Vec::new(),
            scripts: Vec::new(),
            assets: Vec::new(),
            asset_hashes: HashSet::new(),
            deferred_asset_keys: HashSet::new(),
            asset_mode,
            features: Features::default(),
            problems: Problems::default(),
            variant_scope: None,
            nested_depth: 0,
        }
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
