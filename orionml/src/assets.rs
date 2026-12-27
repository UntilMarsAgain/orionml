//! Default stylesheet and browser script.
//!
//! These files are embedded by the CLI for `--full` output and are also
//! exposed by the WebAssembly/npm bindings.

/// Default stylesheet embedded into complete documents.
pub const DEFAULT_CSS: &str = include_str!("../assets/orionml.css");

/// Default browser behavior script embedded into complete documents.
pub const DEFAULT_JS: &str = include_str!("../assets/orionml.js");

#[cfg(test)]
mod tests {
    use super::{DEFAULT_CSS, DEFAULT_JS};

    #[test]
    fn default_assets_are_embedded() {
        assert!(DEFAULT_CSS.contains(".orionml"));
        assert!(DEFAULT_JS.contains("OrionML"));
    }
}
