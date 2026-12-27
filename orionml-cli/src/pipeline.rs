//! CLI execution pipeline.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::cli::Cli;
use crate::document::full_document;
use crate::external::ExternalConfig;
use crate::input::read_input;
use crate::templates::load_template_dir;

/// Resolves every `[[target]]` to `prefix + target` and records the target.
struct PrefixResolver {
    prefix: String,
}

impl orionml::render::LinkResolver for PrefixResolver {
    fn resolve(&self, target: &str) -> Option<orionml::render::ResolvedLink> {
        Some(
            orionml::render::ResolvedLink::link(format!("{}{}", self.prefix, target))
                .attribute("data-orionml-doc-target", target),
        )
    }
}

pub(crate) fn run(cli: &Cli) -> Result<(), String> {
    let external = ExternalConfig::from_cli(cli)?;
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

    let input = read_input(cli.file.as_ref())?;
    let tree = parser.parse(&input);
    let rendered = render_tree(cli, parser, &tree);
    let html = if cli.full {
        full_document(&rendered, &external, &env)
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

pub(crate) fn render_tree(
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
