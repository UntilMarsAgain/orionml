//! Input file and standard-input reading.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;

pub(crate) fn read_input(file: Option<&OsString>) -> Result<String, String> {
    match file {
        None => read_stdin(),
        Some(file) if file.to_str() == Some("-") => read_stdin(),
        Some(file) => {
            let path = PathBuf::from(file);
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))
        }
    }
}

fn read_stdin() -> Result<String, String> {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|error| format!("standard input: {error}"))?;
    Ok(input)
}
