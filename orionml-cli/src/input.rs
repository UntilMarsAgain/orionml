//! Input file and standard-input reading.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;

pub(crate) fn read_input(files: &[OsString]) -> Result<String, String> {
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
