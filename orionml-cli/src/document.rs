//! Complete HTML document assembly for `--full` output.

use crate::cli::ExternalScript;
const DEFAULT_CSS: &str = include_str!("../assets/orionml.css");
const DEFAULT_JS: &str = include_str!("../assets/orionml.js");

const KATEX_CSS: &str = "https://cdn.jsdelivr.net/npm/katex@0.16.9/dist/katex.min.css";
const KATEX_JS: &str = "https://cdn.jsdelivr.net/npm/katex@0.16.9/dist/katex.min.js";
const MERMAID_JS: &str = "https://cdn.jsdelivr.net/npm/mermaid@10/dist/mermaid.min.js";
const HLJS_JS: &str =
    "https://cdn.jsdelivr.net/gh/highlightjs/cdn-release@11.7.0/build/highlight.min.js";
const HLJS_LIGHT_CSS: &str =
    "https://cdn.jsdelivr.net/gh/highlightjs/cdn-release@11.7.0/build/styles/github.min.css";
const HLJS_DARK_CSS: &str =
    "https://cdn.jsdelivr.net/gh/highlightjs/cdn-release@11.7.0/build/styles/github-dark.min.css";
const LUCIDE_JS: &str = "https://cdn.jsdelivr.net/npm/lucide@1.96.0/dist/umd/lucide.min.js";

pub(crate) fn escape_title(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(crate) fn full_document(
    rendered: &orionml::render::Rendered,
    external: ExternalScript,
    env: &orionml::EnvSnapshot,
) -> String {
    let mount_external = external == ExternalScript::Cdn;
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html>\n<head>\n");
    out.push_str("<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str("<title>");
    out.push_str(&escape_title(rendered.title().unwrap_or("OrionML")));
    out.push_str("</title>\n");
    out.push_str("<noscript>\n<style>\n");
    out.push_str(".orionml-tabs__bar { display: none; }\n");
    out.push_str(".orionml-tabs__panel[hidden] { display: block !important; }\n");
    out.push_str(".orionml-tabs__panel::before { content: attr(data-orionml-label); display: block; margin: 0.8em 0 0.3em; font-weight: 600; }\n");
    out.push_str(".orionml-navbox__body[hidden], .orionml-navbox[data-orionml-state='collapsed'] > .orionml-navbox__body { display: block !important; }\n");
    out.push_str(".orionml-navbox__toggle { display: none; }\n");
    out.push_str("</style>\n</noscript>\n");
    out.push_str("<script id=\"orionml-env\" type=\"application/json\">");
    out.push_str(&env.to_js_json());
    out.push_str("</script>\n");
    out.push_str("<style>\n");
    out.push_str(DEFAULT_CSS);
    if !DEFAULT_CSS.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("</style>\n");
    if mount_external && rendered.features.math {
        out.push_str(&format!("<link rel=\"stylesheet\" href=\"{KATEX_CSS}\">\n"));
    }
    if mount_external && rendered.features.highlight {
        out.push_str(&format!(
            "<link rel=\"stylesheet\" href=\"{HLJS_LIGHT_CSS}\" media=\"(prefers-color-scheme: light)\">\n"
        ));
        out.push_str(&format!(
            "<link rel=\"stylesheet\" href=\"{HLJS_DARK_CSS}\" media=\"(prefers-color-scheme: dark)\">\n"
        ));
    }
    for css in &rendered.styles {
        out.push_str("<style>\n");
        out.push_str(css);
        out.push_str("\n</style>\n");
    }
    out.push_str("</head>\n<body>\n");
    out.push_str(&rendered.html);
    if !rendered.html.is_empty() && !rendered.html.ends_with('\n') {
        out.push('\n');
    }
    if mount_external && rendered.features.mermaid {
        out.push_str(&format!(
            "<script src=\"{MERMAID_JS}\" data-orionml-version=\"{}\" data-orionml-mode=\"cdn\" data-orionml-runtime-kind=\"mermaid\"></script>\n",
            orionml::VERSION
        ));
    }
    if mount_external && rendered.features.icons {
        out.push_str(&format!(
            "<script src=\"{LUCIDE_JS}\" data-orionml-version=\"{}\" data-orionml-mode=\"cdn\" data-orionml-runtime-kind=\"lucide\"></script>\n",
            orionml::VERSION
        ));
    }
    if mount_external && rendered.features.math {
        out.push_str(&format!(
            "<script src=\"{KATEX_JS}\" data-orionml-version=\"{}\" data-orionml-mode=\"cdn\" data-orionml-runtime-kind=\"katex\"></script>\n",
            orionml::VERSION
        ));
    }
    if mount_external && rendered.features.highlight {
        out.push_str(&format!(
            "<script src=\"{HLJS_JS}\" data-orionml-version=\"{}\" data-orionml-mode=\"cdn\" data-orionml-runtime-kind=\"highlight\"></script>\n",
            orionml::VERSION
        ));
    }
    for script in &rendered.scripts {
        out.push_str(script);
    }
    out.push_str("<script>\n");
    out.push_str(DEFAULT_JS);
    if !DEFAULT_JS.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("</script>\n</body>\n</html>\n");
    out
}
