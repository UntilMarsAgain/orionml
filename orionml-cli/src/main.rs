//! The `orionml` CLI: a small `cmark`-like front end for the library.
//!
//! Reads UTF-8 source from standard input or from the given files, parses it
//! with the default parser, renders HTML, and writes it to standard output
//! (or to a file with `-o`). By default the output is an HTML fragment; with
//! `--full` it is a complete HTML document with the default stylesheet.

use std::process::ExitCode;

use clap::Parser;

mod cli;
mod document;
mod external;
mod input;
mod pipeline;
mod templates;
#[cfg(test)]
mod test;

fn main() -> ExitCode {
    let cli = cli::Cli::parse();

    match pipeline::run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("orionml: {message}");
            ExitCode::from(1)
        }
    }
}
