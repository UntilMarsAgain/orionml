//! The `orionml` CLI: a small `cmark`-like front end for the library.
//!
//! Reads UTF-8 source from standard input or from the given files, parses it
//! with the default parser, renders HTML, and writes it to standard output
//! (or to a file with `-o`). By default the output is an HTML fragment; with
//! `--full` it is a complete HTML document with the default stylesheet.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, ValueEnum};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum ExternalScript {
    /// Mount KaTeX/Mermaid/highlight.js from jsDelivr when needed.
    Cdn,
    /// Do not mount external runtime assets.
    None,
}

/// Render OrionML markup as HTML.
#[derive(Debug, Parser)]
#[command(
    name = "orionml",
    version,
    about = "Render OrionML markup as HTML.",
    after_help = "If no FILE is given (or FILE is `-`), read from standard input.\nMultiple files are concatenated before parsing."
)]
struct Cli {
    /// Output a complete HTML document with the default CSS
    #[arg(short = 'f', long = "full")]
    full: bool,

    /// Control external runtime scripts in `--full` output
    #[arg(
        long = "external-script",
        value_enum,
        default_value_t = ExternalScript::Cdn,
        value_name = "MODE"
    )]
    external_script: ExternalScript,

    /// Write HTML to FILE instead of standard output
    #[arg(
        short = 'o',
        long = "output",
        value_name = "FILE",
        value_parser = parse_output
    )]
    output: Option<PathBuf>,

    /// Resolve `[[target]]` links to PATH + target
    #[arg(
        long = "link-prefix",
        value_name = "PATH",
        value_parser = parse_non_empty
    )]
    link_prefix: Option<String>,

    /// Define a global variable available as {{NAME}}
    #[arg(
        short = 'D',
        long = "define",
        value_name = "NAME=VALUE",
        value_parser = parse_define
    )]
    defines: Vec<(String, String)>,

    /// Load custom template pages (*.orionml) from DIR; may be repeated
    #[arg(
        long = "template-dir",
        value_name = "DIR",
        value_parser = parse_non_empty
    )]
    template_dirs: Vec<String>,

    /// Files to read; standard input is used when omitted or when FILE is `-`
    #[arg(value_name = "FILE")]
    files: Vec<OsString>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("orionml: {message}");
            ExitCode::from(1)
        }
    }
}

fn parse_non_empty(input: &str) -> Result<String, String> {
    if input.is_empty() {
        Err("value cannot be empty".to_string())
    } else {
        Ok(input.to_string())
    }
}

fn parse_output(input: &str) -> Result<PathBuf, String> {
    if input.is_empty() {
        Err("option `--output=` requires a file name".to_string())
    } else {
        Ok(PathBuf::from(input))
    }
}

/// Parses a CLI variable definition `NAME=VALUE`; the value may be empty.
fn parse_define(input: &str) -> Result<(String, String), String> {
    let Some((name, value)) = input.split_once('=') else {
        return Err(format!("invalid definition `{input}`: expected NAME=VALUE"));
    };
    if name.is_empty() {
        return Err(format!(
            "invalid definition `{input}`: variable name cannot be empty"
        ));
    }
    Ok((name.to_string(), value.to_string()))
}

/// Resolves every `[[target]]` to `prefix + target` and records the target.
struct PrefixResolver {
    prefix: String,
}

impl orionml::render::LinkResolver for PrefixResolver {
    fn resolve(&self, target: &str) -> Option<orionml::render::ResolvedLink> {
        Some(
            orionml::render::ResolvedLink::link(format!("{}{}", self.prefix, target))
                .attribute("data-mdpp-doc-target", target),
        )
    }
}

fn run(cli: &Cli) -> Result<(), String> {
    let build_mode = if cli.full {
        orionml::BuildMode::Full
    } else {
        orionml::BuildMode::Fragment
    };
    let env = orionml::EnvSnapshot::capture().with_build_mode(build_mode);
    let mut parser = orionml::Parser::new().with_env(env.clone());
    for (name, value) in &cli.defines {
        parser
            .define_variable(name.clone(), value.clone())
            .map_err(|message| format!("definition `{name}={value}`: {message}"))?;
    }

    for dir in &cli.template_dirs {
        let pages = load_template_dir(Path::new(dir))?;
        parser.layer_templates(pages);
    }

    let input = read_input(&cli.files)?;
    let tree = parser.parse(&input);
    let rendered = render_tree(cli, parser, &tree);
    let html = if cli.full {
        full_document(&rendered, cli.external_script, &env)
    } else {
        rendered.html_with_styles()
    };

    match &cli.output {
        Some(path) if path.to_str() != Some("-") => {
            fs::write(path, html.as_bytes())
                .map_err(|error| format!("{}: {error}", path.display()))?;
        }
        _ => {
            let stdout = io::stdout();
            let mut handle = stdout.lock();
            handle
                .write_all(html.as_bytes())
                .map_err(|error| format!("standard output: {error}"))?;
        }
    }

    Ok(())
}

fn load_template_dir(dir: &Path) -> Result<orionml::TemplatePages, String> {
    let entries = fs::read_dir(dir)
        .map_err(|error| format!("template directory {}: {error}", dir.display()))?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension == "orionml")
        })
        .collect();
    paths.sort();

    let mut pages = orionml::template::pages::MemoryTemplates::new();
    for path in paths {
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| format!("template page {}: {error}", path.display()))?;
        if !metadata.file_type().is_file() {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let Some(key) = orionml::template::pages::page_key(stem) else {
            return Err(format!("invalid template page name: {}", path.display()));
        };
        let text = fs::read_to_string(&path)
            .map_err(|error| format!("template page {}: {error}", path.display()))?;
        if pages.insert(key.clone(), text).is_some() {
            return Err(format!(
                "duplicate template page name `{key}` (case-insensitive) in {}",
                dir.display()
            ));
        }
    }
    Ok(pages.into_pages())
}

fn render_tree(
    cli: &Cli,
    parser: orionml::Parser,
    tree: &orionml::syntax::tree::Tree,
) -> orionml::render::Rendered {
    let context = orionml::render::RenderContext::new().with_parser(parser);
    if let Some(prefix) = &cli.link_prefix {
        let resolver = PrefixResolver {
            prefix: prefix.clone(),
        };
        let context = context.with_links(&resolver);
        orionml::render::render_with(tree, &context)
    } else {
        orionml::render::render_with(tree, &context)
    }
}

/// Wraps a rendered product in a complete document with the default
/// stylesheet and script.
fn escape_title(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn full_document(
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
    out.push_str(".mdpp-tabs__bar { display: none; }\n");
    out.push_str(".mdpp-tabs__panel[hidden] { display: block !important; }\n");
    out.push_str(".mdpp-tabs__panel::before { content: attr(data-mdpp-label); display: block; margin: 0.8em 0 0.3em; font-weight: 600; }\n");
    out.push_str(".mdpp-navbox__body[hidden], .mdpp-navbox[data-mdpp-state='collapsed'] > .mdpp-navbox__body { display: block !important; }\n");
    out.push_str(".mdpp-navbox__toggle { display: none; }\n");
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
            "<script src=\"{MERMAID_JS}\" data-mdpp-version=\"{}\" data-mdpp-mode=\"cdn\" data-mdpp-runtime=\"mermaid\"></script>\n",
            orionml::VERSION
        ));
    }
    if mount_external && rendered.features.math {
        out.push_str(&format!(
            "<script src=\"{KATEX_JS}\" data-mdpp-version=\"{}\" data-mdpp-mode=\"cdn\" data-mdpp-runtime=\"katex\"></script>\n",
            orionml::VERSION
        ));
    }
    if mount_external && rendered.features.highlight {
        out.push_str(&format!(
            "<script src=\"{HLJS_JS}\" data-mdpp-version=\"{}\" data-mdpp-mode=\"cdn\" data-mdpp-runtime=\"highlight\"></script>\n",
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

fn read_input(files: &[OsString]) -> Result<String, String> {
    if files.is_empty() {
        return read_stdin();
    }

    let mut input = String::new();
    for file in files {
        if file.to_str() == Some("-") {
            input.push_str(&read_stdin()?);
        } else {
            let path = PathBuf::from(file);
            let chunk = fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            input.push_str(&chunk);
        }
    }
    Ok(input)
}

fn read_stdin() -> Result<String, String> {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|error| format!("standard input: {error}"))?;
    Ok(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    fn parse_args(values: &[&str]) -> Result<Cli, clap::Error> {
        let mut argv = vec![OsString::from("orionml")];
        argv.extend(args(values));
        Cli::try_parse_from(argv)
    }

    #[test]
    fn parses_output_and_files() {
        let cli = parse_args(&["-o", "out.html", "a.mdpp", "b.mdpp"]).unwrap();
        assert_eq!(cli.output, Some(PathBuf::from("out.html")));
        assert_eq!(cli.files, args(&["a.mdpp", "b.mdpp"]));
    }

    #[test]
    fn parses_output_equals_and_double_dash() {
        let cli = parse_args(&["--output=out.html", "--", "-weird"]).unwrap();
        assert_eq!(cli.output, Some(PathBuf::from("out.html")));
        assert_eq!(cli.files, args(&["-weird"]));
    }

    #[test]
    fn parses_full_flag() {
        assert!(parse_args(&["--full"]).unwrap().full);
        assert!(parse_args(&["-f"]).unwrap().full);
        assert!(!parse_args(&["x.mdpp"]).unwrap().full);
    }

    #[test]
    fn full_document_embeds_css_and_wraps_fragment() {
        let rendered = orionml::render::Rendered {
            html: "<p>hi</p>\n".to_string(),
            assets: Vec::new(),
            styles: vec![".x { color: red; }".to_string()],
            scripts: vec!["<script>window.x = 1;</script>\n".to_string()],
            outline: Vec::new(),
            features: Default::default(),
            problems: Default::default(),
        };
        let env = orionml::EnvSnapshot::capture().with_build_mode(orionml::BuildMode::Full);
        let html = full_document(&rendered, ExternalScript::Cdn, &env);
        assert!(html.starts_with("<!DOCTYPE html>\n<html>\n<head>\n"));
        assert!(html.contains("<meta charset=\"utf-8\">"));
        assert!(html.contains("<style>\n"));
        assert!(html.contains("--orionml-bg:"));
        assert!(html.contains("<style>\n.x { color: red; }\n</style>\n</head>\n<body>\n<p>hi</p>\n<script>window.x = 1;</script>\n<script>\n"));
        assert!(html.contains("window.OrionML"));
        assert!(html.contains("<script id=\"orionml-env\" type=\"application/json\">"));
        assert!(html.contains("\"build\":"));
        assert!(!html.contains("name=\"language\""));
        assert!(!html.contains("content-language"));
        assert!(!html.contains("<html lang"));
        assert!(html.contains("</script>\n</body>\n</html>\n"));
    }

    #[test]
    fn full_document_mounts_external_runtime_assets_by_feature() {
        let rendered = orionml::render::Rendered {
            html: "<div class=\"mdpp-math\" data-mdpp-tex=\"x\">x</div>\n".to_string(),
            assets: Vec::new(),
            styles: Vec::new(),
            scripts: Vec::new(),
            outline: Vec::new(),
            features: orionml::render::Features {
                highlight: true,
                math: true,
                mermaid: true,
            },
            problems: Default::default(),
        };
        let env = orionml::EnvSnapshot::capture().with_build_mode(orionml::BuildMode::Full);
        let html = full_document(&rendered, ExternalScript::Cdn, &env);
        assert!(html.contains("katex.min.css"), "{html}");
        assert!(html.contains("katex.min.js"), "{html}");
        assert!(html.contains("mermaid.min.js"), "{html}");
        assert!(html.contains("highlight.min.js"), "{html}");
        assert!(html.contains("github.min.css"), "{html}");
        assert!(html.contains("github-dark.min.css"), "{html}");
        assert!(html.contains("data-mdpp-runtime=\"katex\""), "{html}");
        assert!(html.contains("data-mdpp-runtime=\"mermaid\""), "{html}");
        assert!(html.contains("data-mdpp-runtime=\"highlight\""), "{html}");
        assert!(html.contains("window.OrionML"), "{html}");
    }

    #[test]
    fn full_document_uses_document_title_and_can_disable_external_scripts() {
        let rendered = orionml::render::Rendered {
            html: "<h1>Hello &amp; 世界</h1>\n".to_string(),
            assets: Vec::new(),
            styles: Vec::new(),
            scripts: Vec::new(),
            outline: vec![orionml::render::Heading {
                level: 1,
                text: "Hello & 世界".to_string(),
                id: Some("hello".to_string()),
            }],
            features: orionml::render::Features {
                highlight: true,
                math: true,
                mermaid: true,
            },
            problems: Default::default(),
        };
        let env = orionml::EnvSnapshot::capture().with_build_mode(orionml::BuildMode::Full);
        let html = full_document(&rendered, ExternalScript::None, &env);
        assert!(html.contains("<title>Hello &amp; 世界</title>"), "{html}");
        assert!(html.contains("<noscript>"), "{html}");
        assert!(!html.contains("cdn.jsdelivr.net"), "{html}");
    }

    #[test]
    fn parses_external_script_mode() {
        assert_eq!(
            parse_args(&["--full"]).unwrap().external_script,
            ExternalScript::Cdn
        );
        assert_eq!(
            parse_args(&["--external-script", "none"])
                .unwrap()
                .external_script,
            ExternalScript::None
        );
        assert!(parse_args(&["--external-script", "wat"]).is_err());
    }

    #[test]
    fn parses_link_prefix() {
        assert_eq!(
            parse_args(&["--link-prefix", "/notes/"])
                .unwrap()
                .link_prefix,
            Some("/notes/".to_string())
        );
        assert_eq!(
            parse_args(&["--link-prefix=/wiki/"]).unwrap().link_prefix,
            Some("/wiki/".to_string())
        );
        assert!(parse_args(&["--link-prefix"]).is_err());
        assert!(parse_args(&["--link-prefix="]).is_err());
    }

    #[test]
    fn parses_define_options() {
        let cli = parse_args(&[
            "-D",
            "version=1.2.3",
            "--define",
            "name=with=equals",
            "--define=empty=",
            "-Dcompact=ok",
        ])
        .unwrap();
        assert_eq!(
            cli.defines,
            vec![
                ("version".to_string(), "1.2.3".to_string()),
                ("name".to_string(), "with=equals".to_string()),
                ("empty".to_string(), String::new()),
                ("compact".to_string(), "ok".to_string()),
            ]
        );
    }

    #[test]
    fn rejects_malformed_definitions() {
        assert!(parse_args(&["-D"]).is_err());
        assert!(parse_args(&["--define"]).is_err());
        assert!(parse_args(&["--define="]).is_err());
        assert!(parse_args(&["-D", "version"]).is_err());
        assert!(parse_args(&["-D", "=1.2.3"]).is_err());
        assert!(parse_args(&["--define=version"]).is_err());
    }

    #[test]
    fn parses_template_dirs_repeatably() {
        let cli = parse_args(&[
            "--template-dir",
            "examples/templates",
            "--template-dir=more-templates",
        ])
        .unwrap();
        assert_eq!(
            cli.template_dirs,
            vec![
                "examples/templates".to_string(),
                "more-templates".to_string()
            ]
        );
        assert!(parse_args(&["--template-dir"]).is_err());
        assert!(parse_args(&["--template-dir="]).is_err());
    }

    #[test]
    fn rejects_unknown_options_and_missing_output_value() {
        assert!(parse_args(&["--nope"]).is_err());
        assert!(parse_args(&["-o"]).is_err());
        assert!(parse_args(&["--output="]).is_err());
    }
}
