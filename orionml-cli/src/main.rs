//! The `orionml` CLI: a small `cmark`-like front end for the library.
//!
//! Reads UTF-8 source from standard input or from the given files, parses it
//! with the default parser, renders HTML, and writes it to standard output
//! (or to a file with `-o`). By default the output is an HTML fragment; with
//! `--full` it is a complete HTML document with the default stylesheet.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

const DEFAULT_CSS: &str = include_str!("../assets/orionml.css");

const USAGE: &str = "\
Usage: orionml [OPTIONS] [FILE...]

Render OrionML markup as HTML.

If no FILE is given (or FILE is `-`), read from standard input.
Multiple files are concatenated before parsing.

Options:
  -f, --full                Output a complete HTML document with the default CSS
  -o, --output <FILE>       Write HTML to FILE instead of standard output
      --link-prefix <PATH>  Resolve [[target]] links to PATH + target
  -D, --define <NAME=VALUE> Define a global variable available as {{NAME}}
  -h, --help                Show this help
  -V, --version             Show version information
  --                        Treat remaining arguments as file names
";

#[derive(Debug, Default)]
struct Options {
    output: Option<PathBuf>,
    files: Vec<OsString>,
    full: bool,
    link_prefix: Option<String>,
    defines: Vec<(String, String)>,
    help: bool,
    version: bool,
}

fn main() -> ExitCode {
    let options = match parse_args(env::args_os().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("orionml: {message}");
            eprintln!("Try 'orionml --help' for more information.");
            return ExitCode::from(2);
        }
    };

    if options.help {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if options.version {
        println!("orionml {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("orionml: {message}");
            ExitCode::from(1)
        }
    }
}

fn parse_args(args: impl IntoIterator<Item = OsString>) -> Result<Options, String> {
    let mut options = Options::default();
    let mut iter = args.into_iter();
    let mut options_done = false;

    while let Some(arg) = iter.next() {
        if options_done {
            options.files.push(arg);
            continue;
        }
        let Some(text) = arg.to_str() else {
            options.files.push(arg);
            continue;
        };
        match text {
            "--" => options_done = true,
            "-f" | "--full" => options.full = true,
            "-h" | "--help" => options.help = true,
            "-V" | "--version" => options.version = true,
            "-o" | "--output" => {
                let Some(value) = iter.next() else {
                    return Err(format!("option `{text}` requires a file name"));
                };
                options.output = Some(PathBuf::from(value));
            }
            _ if text.starts_with("--output=") => {
                let value = &text["--output=".len()..];
                if value.is_empty() {
                    return Err("option `--output=` requires a file name".to_string());
                }
                options.output = Some(PathBuf::from(value));
            }
            "--link-prefix" => {
                let Some(value) = iter.next() else {
                    return Err(format!("option `{text}` requires a path prefix"));
                };
                let value = value.to_string_lossy().into_owned();
                if value.is_empty() {
                    return Err(format!("option `{text}` requires a path prefix"));
                }
                options.link_prefix = Some(value);
            }
            _ if text.starts_with("--link-prefix=") => {
                let value = &text["--link-prefix=".len()..];
                if value.is_empty() {
                    return Err("option `--link-prefix=` requires a path prefix".to_string());
                }
                options.link_prefix = Some(value.to_string());
            }
            "-D" | "--define" => {
                let Some(value) = iter.next() else {
                    return Err(format!("option `{text}` requires a NAME=VALUE definition"));
                };
                let value = value.to_string_lossy().into_owned();
                options.defines.push(parse_define(&value)?);
            }
            _ if text.starts_with("--define=") => {
                let value = &text["--define=".len()..];
                if value.is_empty() {
                    return Err("option `--define=` requires a NAME=VALUE definition".to_string());
                }
                options.defines.push(parse_define(value)?);
            }
            _ if text.starts_with("-D") && text.len() > 2 => {
                options.defines.push(parse_define(&text[2..])?);
            }
            _ if text.starts_with('-') && text != "-" => {
                return Err(format!("unknown option `{text}`"));
            }
            _ => options.files.push(arg),
        }
    }

    Ok(options)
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

fn run(options: &Options) -> Result<(), String> {
    let mut parser = orionml::Parser::new();
    for (name, value) in &options.defines {
        parser
            .define_variable(name.clone(), value.clone())
            .map_err(|message| format!("definition `{name}={value}`: {message}"))?;
    }

    let input = read_input(&options.files)?;
    let tree = parser.parse(&input);
    let fragment = match &options.link_prefix {
        Some(prefix) => {
            let resolver = PrefixResolver {
                prefix: prefix.clone(),
            };
            let context = orionml::render::RenderContext::new().with_links(&resolver);
            orionml::render::render_html_with(&tree, &context)
        }
        None => orionml::render::render_html(&tree),
    };
    let html = if options.full {
        full_document(&fragment)
    } else {
        fragment
    };

    match &options.output {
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

/// Wraps an HTML fragment in a complete document with the default stylesheet.
fn full_document(fragment: &str) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html>\n<head>\n");
    out.push_str("<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str("<title>OrionML</title>\n");
    out.push_str("<style>\n");
    out.push_str(DEFAULT_CSS);
    if !DEFAULT_CSS.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("</style>\n</head>\n<body>\n");
    out.push_str(fragment);
    if !fragment.is_empty() && !fragment.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("</body>\n</html>\n");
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

    #[test]
    fn parses_output_and_files() {
        let options = parse_args(args(&["-o", "out.html", "a.mdpp", "b.mdpp"])).unwrap();
        assert_eq!(options.output, Some(PathBuf::from("out.html")));
        assert_eq!(options.files, args(&["a.mdpp", "b.mdpp"]));
    }

    #[test]
    fn parses_output_equals_and_double_dash() {
        let options = parse_args(args(&["--output=out.html", "--", "-weird"])).unwrap();
        assert_eq!(options.output, Some(PathBuf::from("out.html")));
        assert_eq!(options.files, args(&["-weird"]));
    }

    #[test]
    fn parses_full_flag() {
        assert!(parse_args(args(&["--full"])).unwrap().full);
        assert!(parse_args(args(&["-f"])).unwrap().full);
        assert!(!parse_args(args(&["x.mdpp"])).unwrap().full);
    }

    #[test]
    fn full_document_embeds_css_and_wraps_fragment() {
        let html = full_document("<p>hi</p>\n");
        assert!(html.starts_with("<!DOCTYPE html>\n<html>\n<head>\n"));
        assert!(html.contains("<meta charset=\"utf-8\">"));
        assert!(html.contains("<style>\n"));
        assert!(html.contains("--orionml-bg:"));
        assert!(html.contains("</style>\n</head>\n<body>\n<p>hi</p>\n</body>\n</html>\n"));
    }

    #[test]
    fn parses_link_prefix() {
        assert_eq!(
            parse_args(args(&["--link-prefix", "/notes/"]))
                .unwrap()
                .link_prefix,
            Some("/notes/".to_string())
        );
        assert_eq!(
            parse_args(args(&["--link-prefix=/wiki/"]))
                .unwrap()
                .link_prefix,
            Some("/wiki/".to_string())
        );
        assert!(parse_args(args(&["--link-prefix"])).is_err());
        assert!(parse_args(args(&["--link-prefix="])).is_err());
    }

    #[test]
    fn parses_define_options() {
        let options = parse_args(args(&[
            "-D",
            "version=1.2.3",
            "--define",
            "name=with=equals",
            "--define=empty=",
            "-Dcompact=ok",
        ]))
        .unwrap();
        assert_eq!(
            options.defines,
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
        assert!(parse_args(args(&["-D"])).is_err());
        assert!(parse_args(args(&["--define"])).is_err());
        assert!(parse_args(args(&["--define="])).is_err());
        assert!(parse_args(args(&["-D", "version"])).is_err());
        assert!(parse_args(args(&["-D", "=1.2.3"])).is_err());
        assert!(parse_args(args(&["--define=version"])).is_err());
    }

    #[test]
    fn rejects_unknown_options_and_missing_output_value() {
        assert!(parse_args(args(&["--nope"])).is_err());
        assert!(parse_args(args(&["-o"])).is_err());
        assert!(parse_args(args(&["--output="])).is_err());
    }
}
