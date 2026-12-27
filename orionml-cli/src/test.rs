use std::ffi::OsString;
use std::path::PathBuf;

use clap::Parser;

use crate::cli::{Cli, ExternalScript};
use crate::document::full_document;
use crate::external::{CdnConfig, ExternalConfig};

fn args(values: &[&str]) -> Vec<OsString> {
    values.iter().map(OsString::from).collect()
}

fn parse_args(values: &[&str]) -> Result<Cli, clap::Error> {
    let mut argv = vec![OsString::from("orionml")];
    argv.extend(args(values));
    Cli::try_parse_from(argv)
}

#[test]
fn parses_output_and_file() {
    let cli = parse_args(&["-o", "out.html", "a.orionml"]).unwrap();
    assert_eq!(cli.output, Some(PathBuf::from("out.html")));
    assert_eq!(cli.file, Some(OsString::from("a.orionml")));
}

#[test]
fn rejects_multiple_input_files() {
    assert!(parse_args(&["a.orionml", "b.orionml"]).is_err());
}

#[test]
fn parses_output_equals_and_double_dash() {
    let cli = parse_args(&["--output=out.html", "--", "-weird"]).unwrap();
    assert_eq!(cli.output, Some(PathBuf::from("out.html")));
    assert_eq!(cli.file, Some(OsString::from("-weird")));
}

#[test]
fn parses_full_flag() {
    assert!(parse_args(&["--full"]).unwrap().full);
    assert!(parse_args(&["-f"]).unwrap().full);
    assert!(!parse_args(&["x.orionml"]).unwrap().full);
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
    let html = full_document(&rendered, &ExternalConfig::cdn(), &env);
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
        html: "<div class=\"orionml-math\" data-orionml-tex=\"x\">x</div>\n".to_string(),
        assets: Vec::new(),
        styles: Vec::new(),
        scripts: Vec::new(),
        outline: Vec::new(),
        features: orionml::render::Features {
            highlight: true,
            math: true,
            mermaid: true,
            icons: true,
        },
        problems: Default::default(),
    };
    let env = orionml::EnvSnapshot::capture().with_build_mode(orionml::BuildMode::Full);
    let html = full_document(&rendered, &ExternalConfig::cdn(), &env);
    assert!(html.contains("lucide.min.js"), "{html}");
    assert!(
        html.contains("data-orionml-runtime-kind=\"lucide\""),
        "{html}"
    );
    assert!(html.contains("katex.min.css"), "{html}");
    assert!(html.contains("katex.min.js"), "{html}");
    assert!(html.contains("mermaid.min.js"), "{html}");
    assert!(html.contains("highlight.min.js"), "{html}");
    assert!(html.contains("github.min.css"), "{html}");
    assert!(html.contains("github-dark.min.css"), "{html}");
    assert!(
        html.contains("data-orionml-runtime-kind=\"katex\""),
        "{html}"
    );
    assert!(
        html.contains("data-orionml-runtime-kind=\"mermaid\""),
        "{html}"
    );
    assert!(
        html.contains("data-orionml-runtime-kind=\"highlight\""),
        "{html}"
    );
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
            icons: true,
        },
        problems: Default::default(),
    };
    let env = orionml::EnvSnapshot::capture().with_build_mode(orionml::BuildMode::Full);
    let html = full_document(&rendered, &ExternalConfig::none(), &env);
    assert!(html.contains("<title>Hello &amp; 世界</title>"), "{html}");
    assert!(html.contains("<noscript>"), "{html}");
    assert!(!html.contains("cdn.jsdelivr.net"), "{html}");
}

#[test]
fn full_document_uses_configured_cdn_base_and_versions() {
    let rendered = orionml::render::Rendered {
        html: String::new(),
        assets: Vec::new(),
        styles: Vec::new(),
        scripts: Vec::new(),
        outline: Vec::new(),
        features: orionml::render::Features {
            highlight: true,
            math: true,
            mermaid: true,
            icons: true,
        },
        problems: Default::default(),
    };
    let cdn = CdnConfig::default()
        .with_base("https://unpkg.example/npm/")
        .unwrap()
        .with_version("katex", "0.16.11")
        .unwrap()
        .with_version("mermaid", "latest")
        .unwrap()
        .with_version("highlight", "11.11.1")
        .unwrap()
        .with_version("lucide", "1.2.3")
        .unwrap();
    let external = ExternalConfig {
        mode: ExternalScript::Cdn,
        cdn,
    };
    let env = orionml::EnvSnapshot::capture().with_build_mode(orionml::BuildMode::Full);
    let html = full_document(&rendered, &external, &env);
    assert!(
        html.contains("https://unpkg.example/npm/katex@0.16.11/dist/katex.min.css"),
        "{html}"
    );
    assert!(
        html.contains("https://unpkg.example/npm/katex@0.16.11/dist/katex.min.js"),
        "{html}"
    );
    assert!(
        html.contains("https://unpkg.example/npm/mermaid@latest/dist/mermaid.min.js"),
        "{html}"
    );
    assert!(
        html.contains("https://unpkg.example/npm/@highlightjs/cdn-assets@11.11.1/highlight.min.js"),
        "{html}"
    );
    assert!(
        html.contains(
            "https://unpkg.example/npm/@highlightjs/cdn-assets@11.11.1/styles/github.min.css"
        ),
        "{html}"
    );
    assert!(
        html.contains("https://unpkg.example/npm/lucide@1.2.3/dist/umd/lucide.min.js"),
        "{html}"
    );
}

#[test]
fn parses_cdn_version_and_base_options() {
    let cli = parse_args(&[
        "--cdn-version",
        "KATEX=0.16.11",
        "--cdn-version=lucide=latest",
        "--cdn-base",
        "https://unpkg.com/",
    ])
    .unwrap();
    assert_eq!(
        cli.cdn_versions,
        vec![
            ("katex".to_string(), "0.16.11".to_string()),
            ("lucide".to_string(), "latest".to_string()),
        ]
    );
    assert_eq!(cli.cdn_base.as_deref(), Some("https://unpkg.com"));
    let config = ExternalConfig::from_cli(&cli).unwrap();
    assert_eq!(config.cdn.base(), "https://unpkg.com");
    assert_eq!(config.cdn.version("katex"), Some("0.16.11"));
    assert_eq!(config.cdn.version("lucide"), Some("latest"));

    assert!(parse_args(&["--cdn-version", "nope=1.0"]).is_err());
    assert!(parse_args(&["--cdn-version", "katex"]).is_err());
    assert!(parse_args(&["--cdn-version", "katex=1.0 2"]).is_err());
    assert!(parse_args(&["--cdn-base", "ftp://example.com"]).is_err());
    assert!(parse_args(&["--cdn-base", "https://example.com/bad path"]).is_err());

    let duplicate = parse_args(&[
        "--cdn-version",
        "katex=0.16.11",
        "--cdn-version",
        "katex=0.16.9",
    ])
    .unwrap();
    assert!(ExternalConfig::from_cli(&duplicate).is_err());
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
