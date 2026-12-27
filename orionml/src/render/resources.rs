//! Resource collection, HTML block rendering and nested rendering.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use crate::sanitize::{
    escape_script_end, expand_marker_slots, sanitize_with_rendered_slots, take_scripts,
};
use crate::syntax::ast::HtmlSlot;
use crate::syntax::scope::ExpansionEnv;

use super::Renderer;
use super::asset::{
    Asset, AssetKind, AssetMode, AssetPolicy, AssetUse, DeferredAsset, asset_link, content_hash,
    inline_script_tag, linked_script_tag,
};
use super::format::render_named_problem;
use super::state::RenderState;

impl Renderer<'_, '_> {
    fn register_asset(&self, kind: AssetKind, content: &str) -> (String, Option<String>, bool) {
        let hash = content_hash(content);
        let mut state = self.state.borrow_mut();
        let inserted = state.asset_hashes.insert((kind, hash.clone()));
        let href = match &state.asset_mode {
            AssetMode::Inline => None,
            AssetMode::Linked { prefix } => Some(asset_link(prefix, kind, &hash)),
        };
        if inserted {
            state.assets.push(Asset {
                kind,
                hash: hash.clone(),
                content: content.to_string(),
            });
        }
        (hash, href, inserted)
    }

    fn emit_asset(&self, kind: AssetKind, content: String, policy: AssetPolicy) -> AssetUse {
        let scope = self.state.borrow().variant_scope.clone();
        if let Some(scope) = scope {
            let (hash, href, _) = self.register_asset(kind, &content);
            let key = format!(
                "{}:{}:{}:{}",
                scope.group,
                scope.value,
                kind.extension(),
                hash
            );
            if !self
                .state
                .borrow_mut()
                .deferred_asset_keys
                .insert(key.clone())
            {
                return AssetUse::Duplicate;
            }
            return AssetUse::Deferred(DeferredAsset::new(
                scope.group,
                scope.value,
                kind,
                key,
                href,
                content,
                policy,
            ));
        }
        let (_, href, inserted) = self.register_asset(kind, &content);
        if !inserted {
            return AssetUse::Duplicate;
        }
        match href {
            Some(url) => AssetUse::Linked(url),
            None => AssetUse::Inline(content),
        }
    }

    fn register_style(&self, content: String) {
        if content.trim().is_empty() {
            return;
        }
        let mut state = self.state.borrow_mut();
        if !state.styles.contains(&content) {
            state.styles.push(content);
        }
    }

    fn register_script_tag(&self, tag: String) {
        if tag.trim().is_empty() {
            return;
        }
        let mut state = self.state.borrow_mut();
        if !state.scripts.contains(&tag) {
            state.scripts.push(tag);
        }
    }

    pub(super) fn render_css_resource(&self, content: &str) -> String {
        if content.trim().is_empty() {
            return String::new();
        }
        if self.state.borrow().variant_scope.is_some() {
            match self.emit_asset(
                AssetKind::Css,
                content.to_string(),
                AssetPolicy::EveryActivation,
            ) {
                AssetUse::Deferred(asset) => format!("{}\n", asset.html()),
                _ => String::new(),
            }
        } else {
            self.register_style(content.to_string());
            String::new()
        }
    }

    pub(super) fn render_js_resource(&self, content: &str, once: bool) -> String {
        if content.trim().is_empty() {
            return String::new();
        }
        let escaped = escape_script_end(content);
        let policy = if once {
            AssetPolicy::Once
        } else {
            AssetPolicy::EveryActivation
        };
        match self.emit_asset(AssetKind::Js, escaped, policy) {
            AssetUse::Inline(content) => {
                self.register_script_tag(inline_script_tag(&content));
                String::new()
            }
            AssetUse::Linked(url) => {
                self.register_script_tag(linked_script_tag(&url));
                String::new()
            }
            AssetUse::Deferred(asset) => format!("{}\n", asset.html()),
            AssetUse::Duplicate => String::new(),
        }
    }

    pub(super) fn render_html_block_node(
        &self,
        content: &str,
        slots: &[HtmlSlot],
        js: bool,
        once: bool,
    ) -> String {
        let rendered_slots: Vec<String> = slots
            .iter()
            .map(|slot| self.render_markdown_slot(&slot.source, &slot.env))
            .collect();
        if js {
            let expanded = expand_marker_slots(content, &rendered_slots);
            let (remaining, scripts) = take_scripts(&expanded);
            let mut out = String::new();
            if !scripts.is_empty() {
                out.push_str(&self.render_js_resource(&scripts, once));
            }
            if !remaining.is_empty() {
                out.push_str(&remaining);
                if !remaining.ends_with('\n') {
                    out.push('\n');
                }
            }
            return out;
        }
        let html = sanitize_with_rendered_slots(content, &rendered_slots);
        if html.is_empty() {
            String::new()
        } else if html.ends_with('\n') {
            html
        } else {
            format!("{html}\n")
        }
    }

    pub(super) fn render_markdown_slot(&self, body: &str, env: &Arc<ExpansionEnv>) -> String {
        self.render_nested(body, "markdown", Some(env))
    }

    pub(super) fn render_nested(
        &self,
        source: &str,
        name: &str,
        env: Option<&Arc<ExpansionEnv>>,
    ) -> String {
        self.render_nested_with_state(source, name, env, Rc::clone(&self.state))
    }

    pub(super) fn render_nested_with_state(
        &self,
        source: &str,
        name: &str,
        env: Option<&Arc<ExpansionEnv>>,
        state: Rc<RefCell<RenderState>>,
    ) -> String {
        let limit = self.max_render_depth;
        if !self.recursion.enter(limit) {
            return render_named_problem(
                name,
                &format!(
                    "nested rendering exceeds {limit} levels; stopping here (is something embedding itself?)"
                ),
            );
        }
        let parser = self.parser.cloned().unwrap_or_default();
        let tree = match env {
            Some(env) => parser.parse_with_env(source, Arc::clone(env)),
            None => parser.parse(source),
        };
        let footnote_namespace = {
            let mut shared = state.borrow_mut();
            shared.footnote_namespace_seq += 1;
            format!("e{}-", shared.footnote_namespace_seq)
        };
        let html = {
            let renderer = Renderer::new(
                &tree,
                self.links,
                self.parser,
                state,
                Rc::clone(&self.recursion),
                self.max_render_depth,
                footnote_namespace,
            );
            let mut html = renderer.render_children(tree.root, false);
            html.push_str(&renderer.render_footnotes_section());
            html
        };
        self.recursion.leave();
        html
    }
}
