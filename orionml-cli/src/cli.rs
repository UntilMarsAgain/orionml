//! Command-line argument definitions and parsers.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::{Parser, ValueEnum};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ExternalScript {
    /// Mount KaTeX/Mermaid/highlight.js/Lucide from jsDelivr when needed.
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
    after_help = "If no FILE is given (or FILE is `-`), read from standard input."
)]
pub(crate) struct Cli {
    /// Output a complete HTML document with the default CSS
    #[arg(short = 'f', long = "full")]
    pub(crate) full: bool,

    /// Control external runtime scripts in `--full` output
    #[arg(
        long = "external-script",
        value_enum,
        default_value_t = ExternalScript::Cdn,
        value_name = "MODE"
    )]
    pub(crate) external_script: ExternalScript,

    /// Override a CDN library version: LIB=VERSION (katex, mermaid, highlight, lucide; VERSION may be `latest`)
    #[arg(
        long = "cdn-version",
        value_name = "LIB=VERSION",
        value_parser = crate::external::parse_version_option
    )]
    pub(crate) cdn_versions: Vec<(String, String)>,

    /// Base URL for npm-style CDN packages used by --full (default: <https://cdn.jsdelivr.net/npm>)
    #[arg(
        long = "cdn-base",
        value_name = "URL",
        value_parser = crate::external::validate_base
    )]
    pub(crate) cdn_base: Option<String>,

    /// Write HTML to FILE instead of standard output
    #[arg(
        short = 'o',
        long = "output",
        value_name = "FILE",
        value_parser = parse_output
    )]
    pub(crate) output: Option<PathBuf>,

    /// Resolve `[[target]]` links to PATH + target
    #[arg(
        long = "link-prefix",
        value_name = "PATH",
        value_parser = parse_non_empty
    )]
    pub(crate) link_prefix: Option<String>,

    /// Define a global variable available as {{NAME}}
    #[arg(
        short = 'D',
        long = "define",
        value_name = "NAME=VALUE",
        value_parser = parse_define
    )]
    pub(crate) defines: Vec<(String, String)>,

    /// Load custom template pages (*.orionml) from DIR; may be repeated
    #[arg(
        long = "template-dir",
        value_name = "DIR",
        value_parser = parse_non_empty
    )]
    pub(crate) template_dirs: Vec<String>,

    /// Input file; standard input is used when omitted or when FILE is `-`
    #[arg(value_name = "FILE")]
    pub(crate) file: Option<OsString>,
}

pub(crate) fn parse_non_empty(input: &str) -> Result<String, String> {
    if input.is_empty() {
        Err("value cannot be empty".to_string())
    } else {
        Ok(input.to_string())
    }
}

pub(crate) fn parse_output(input: &str) -> Result<PathBuf, String> {
    if input.is_empty() {
        Err("option `--output=` requires a file name".to_string())
    } else {
        Ok(PathBuf::from(input))
    }
}

/// Parses a CLI variable definition `NAME=VALUE`; the value may be empty.
pub(crate) fn parse_define(input: &str) -> Result<(String, String), String> {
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
