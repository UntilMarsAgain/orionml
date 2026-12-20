//! Output sanitization helpers for raw CSS, JavaScript and HTML.
//!
//! - CSS only needs to prevent `</style` from closing its element early.
//! - JavaScript only needs `</script` neutralized before embedding.
//! - HTML is parsed by html5ever and rebuilt through an ammonia whitelist.

mod css;
pub mod html;
mod script;
mod svg;

pub use css::sanitize_css;
pub(crate) use html::{expand_marker_slots, lift_markdown, sanitize_with_rendered_slots};
pub use html::{sanitize, sanitize_without_markdown};
pub use script::{escape_script_end, take_scripts};
pub use svg::sanitize_svg;
