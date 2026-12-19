//! Built-in standard templates (the documentation/wiki component library).

mod boxes;
mod callout;
mod collections;
mod support;

use crate::expand::registry::ExpanderRegistry;

pub(super) fn register(registry: &mut ExpanderRegistry) {
    registry.register_fragments("callout", callout::expand_callout);
    registry.register_fragments("note", callout::expand_note);
    registry.register_fragments("tip", callout::expand_tip);
    registry.register_fragments("warning", callout::expand_warning);
    registry.register_fragments("danger", callout::expand_danger);
    registry.register_fragments("error", callout::expand_error);
    registry.register_fragments("aside", boxes::expand_aside);
    registry.register_fragments("banner", boxes::expand_banner);
    registry.register_fragments("hatnote", boxes::expand_hatnote);
    registry.register_fragments("quote", boxes::expand_quote);
    registry.register_fragments("title", boxes::expand_title);
    registry.register_fragments("small", boxes::expand_small);
    registry.register_fragments("signature", boxes::expand_signature);
    registry.register_fragments("indent", boxes::expand_indent);
    registry.register_fragments("flatlist", boxes::expand_flatlist);
    registry.register_fragments("fold", boxes::expand_fold);
    registry.register_fragments("columns", collections::expand_columns);
    registry.register_fragments("fields", collections::expand_fields);
    registry.register_fragments("tabs", collections::expand_tabs);
    registry.register_fragments("theme", collections::expand_theme);
    registry.register_fragments("navbox", collections::expand_navbox);
}
