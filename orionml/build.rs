use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn command_output(program: &str, args: &[&str], dir: Option<&Path>) -> Option<String> {
    let mut command = Command::new(program);
    command.args(args);
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

fn git(manifest_dir: &Path, args: &[&str]) -> Option<String> {
    command_output("git", args, Some(manifest_dir)).map(|text| text.trim().to_string())
}

fn rustc_version() -> (String, String) {
    let rustc = env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let output = match command_output(&rustc, &["-vV"], None) {
        Some(output) => output,
        None => return ("unknown".to_string(), "unknown".to_string()),
    };
    let version = output
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("rustc "))
        .and_then(|rest| rest.split_whitespace().next())
        .filter(|value| !value.is_empty())
        .unwrap_or("unknown")
        .to_string();
    let channel = if version == "unknown" {
        "unknown"
    } else if version.contains("-beta") {
        "beta"
    } else if version.contains("-nightly") || version.contains("-dev") {
        "nightly"
    } else {
        "stable"
    };
    (version, channel.to_string())
}

fn compile_timestamp() -> i64 {
    if let Some(value) = env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|raw| raw.trim().parse::<i64>().ok())
        .filter(|value| *value > 0)
    {
        return value;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let repo_root = manifest_dir
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| manifest_dir.clone());
    for candidate in [repo_root.join(".git/HEAD"), repo_root.join(".git/index")] {
        if candidate.exists() {
            println!("cargo:rerun-if-changed={}", candidate.display());
        }
    }

    let (rust_version, rust_channel) = rustc_version();
    let profile = env::var("PROFILE").unwrap_or_else(|_| "unknown".to_string());
    let target = env::var("TARGET").unwrap_or_else(|_| "unknown".to_string());
    let commit = git(&manifest_dir, &["rev-parse", "HEAD"])
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "unknown".to_string());
    let commit_short = git(&manifest_dir, &["rev-parse", "--short=7", "HEAD"])
        .filter(|value| !value.is_empty())
        .or_else(|| (commit != "unknown" && commit.len() >= 7).then(|| commit[..7].to_string()))
        .unwrap_or_else(|| "unknown".to_string());
    let dirty = git(&manifest_dir, &["status", "--porcelain"])
        .map(|status| {
            if status.is_empty() {
                "false".to_string()
            } else {
                "true".to_string()
            }
        })
        .unwrap_or_else(|| "unknown".to_string());
    let compiled_at = compile_timestamp();

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is set by Cargo"));
    let generated = format!(
        "pub(crate) const BUILD_PROFILE: &str = {:?};\n\
         pub(crate) const BUILD_TARGET: &str = {:?};\n\
         pub(crate) const BUILD_RUST_VERSION: &str = {:?};\n\
         pub(crate) const BUILD_RUST_CHANNEL: &str = {:?};\n\
         pub(crate) const BUILD_COMPILED_AT: i64 = {};\n\
         pub(crate) const BUILD_GIT_COMMIT: &str = {:?};\n\
         pub(crate) const BUILD_GIT_COMMIT_SHORT: &str = {:?};\n\
         pub(crate) const BUILD_GIT_DIRTY: &str = {:?};\n",
        profile, target, rust_version, rust_channel, compiled_at, commit, commit_short, dirty,
    );
    fs::write(out_dir.join("compiler_build_info.rs"), generated)
        .expect("write compiler build information");
}
