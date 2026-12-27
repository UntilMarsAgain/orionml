//! Built-in content, media and resource blocks.

mod disclose;
mod footnotes;
mod include;
mod media;
mod media_common;
mod raw;
mod source;
mod svg;

use crate::expand::registry::ExpanderRegistry;

pub(super) fn register(registry: &mut ExpanderRegistry) {
    registry.register_fragments("footnotes", footnotes::expand_footnotes);
    registry.register_fragments("code", raw::expand_code);
    registry.register_fragments("mermaid", raw::expand_mermaid);
    registry.register_fragments("math", raw::expand_math);
    registry.register_fragments("demo", raw::expand_demo);
    registry.register_fragments("css", raw::expand_css);
    registry.register_fragments("js", raw::expand_js);
    registry.register_fragments("html", raw::expand_html);
    registry.register_fragments("image", media::expand_image);
    registry.register_fragments("video", media::expand_video);
    registry.register_fragments("audio", media::expand_audio);
    registry.register_fragments("svg", svg::expand_svg);
    registry.register_fragments("ignore-heading", raw::expand_ignore_heading);
    registry.register_fragments("disclose", disclose::expand_disclose);
    registry.register_fragments("includeonly", include::expand_includeonly);
    registry.register_fragments("noinclude", include::expand_noinclude);
}
