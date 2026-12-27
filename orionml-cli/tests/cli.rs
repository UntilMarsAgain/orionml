use std::env;
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_orionml"))
}

#[test]
fn renders_stdin_to_stdout() {
    let mut child = bin()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn orionml");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"hello *world*\n")
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait for orionml");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).expect("utf-8 stdout"),
        "<p>hello <em>world</em></p>\n"
    );
}

#[test]
fn renders_file_to_output_file() {
    let dir = env::temp_dir();
    let input = dir.join(format!(
        "orionml-cli-test-{}-in.orionml",
        std::process::id()
    ));
    let output = dir.join(format!("orionml-cli-test-{}-out.html", std::process::id()));
    fs::write(&input, "**bold**").expect("write input");

    let result = bin()
        .arg("-o")
        .arg(&output)
        .arg(&input)
        .output()
        .expect("run orionml");
    let _ = fs::remove_file(&input);
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = fs::read_to_string(&output).expect("read output");
    let _ = fs::remove_file(&output);
    assert_eq!(html, "<p><strong>bold</strong></p>\n");
}

#[test]
fn full_mode_outputs_a_complete_document_with_css() {
    let mut child = bin()
        .arg("--full")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn orionml");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"*hi*")
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait for orionml");
    assert!(output.status.success());
    let html = String::from_utf8(output.stdout).expect("utf-8 stdout");
    assert!(html.starts_with("<!DOCTYPE html>\n<html>\n<head>\n"));
    assert!(html.contains("<style>\n"));
    assert!(html.contains("--orionml-bg:"));
    assert!(html.contains("<body>\n<p><em>hi</em></p>\n<script>\n"));
    assert!(html.contains("window.OrionML"));
    assert!(html.contains("</script>\n</body>\n</html>\n"));
    assert!(!html.contains("cdn.jsdelivr.net"), "{html}");
}

#[test]
fn full_mode_mounts_external_runtime_assets_for_features() {
    let source = concat!(
        "```rust\nfn main() {}\n```\n\n",
        "$E=mc^2$\n\n",
        "::mermaid:\n  graph TD;\n    A-->B;\n\n",
        "::callout type=tip:\n  hi\n",
    );
    let mut child = bin()
        .arg("--full")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn orionml");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(source.as_bytes())
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait for orionml");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let html = String::from_utf8(output.stdout).expect("utf-8 stdout");
    assert!(html.contains("katex.min.css"), "{html}");
    assert!(html.contains("katex.min.js"), "{html}");
    assert!(html.contains("mermaid.min.js"), "{html}");
    assert!(html.contains("highlight.min.js"), "{html}");
    assert!(html.contains("github.min.css"), "{html}");
    assert!(html.contains("github-dark.min.css"), "{html}");
    assert!(html.contains("lucide.min.js"), "{html}");
    assert!(
        html.contains("data-orionml-runtime-kind=\"lucide\""),
        "{html}"
    );
    assert!(html.contains("data-lucide=\"lightbulb\""), "{html}");
    assert!(
        html.contains("data-orionml-runtime-kind=\"mermaid\""),
        "{html}"
    );
    assert!(
        html.contains("data-orionml-runtime-kind=\"katex\""),
        "{html}"
    );
    assert!(
        html.contains("data-orionml-runtime-kind=\"highlight\""),
        "{html}"
    );
}

#[test]
fn full_mode_allows_cdn_version_and_base_overrides() {
    let source = "$E=mc^2$\n\n::callout type=note:\n  hi\n";
    let mut child = bin()
        .args([
            "--full",
            "--cdn-base",
            "https://unpkg.example/npm/",
            "--cdn-version",
            "katex=0.16.11",
            "--cdn-version",
            "lucide=latest",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn orionml");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(source.as_bytes())
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait for orionml");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let html = String::from_utf8(output.stdout).expect("utf-8 stdout");
    assert!(
        html.contains("https://unpkg.example/npm/katex@0.16.11/dist/katex.min.css"),
        "{html}"
    );
    assert!(
        html.contains("https://unpkg.example/npm/lucide@latest/dist/umd/lucide.min.js"),
        "{html}"
    );
    assert!(
        !html.contains("https://unpkg.example/npm/@highlightjs/cdn-assets@11.7.0/highlight.min.js"),
        "{html}"
    );
}

#[test]
fn invalid_cdn_options_fail() {
    let output = bin()
        .args(["--full", "--cdn-version", "nope=1"])
        .output()
        .expect("run orionml");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("unknown CDN library"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = bin()
        .args(["--full", "--cdn-base", "ftp://example.com"])
        .output()
        .expect("run orionml");
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn link_prefix_resolves_wikilinks() {
    let mut child = bin()
        .args(["--link-prefix", "/notes/"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn orionml");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all("x [[目标|显示]] y".as_bytes())
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait for orionml");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).expect("utf-8 stdout"),
        "<p>x <a class=\"orionml-wikilink\" data-orionml-doc=\"目标\" href=\"/notes/%E7%9B%AE%E6%A0%87\" data-orionml-doc-target=\"目标\">显示</a> y</p>\n"
    );
}

#[test]
fn help_version_and_errors() {
    let help = bin().arg("--help").output().expect("run --help");
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage: orionml"));

    let version = bin().arg("--version").output().expect("run --version");
    assert!(version.status.success());
    assert!(String::from_utf8_lossy(&version.stdout).starts_with("orionml "));

    let unknown = bin().arg("--nope").output().expect("run --nope");
    assert_eq!(unknown.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("unexpected argument"));

    let multiple = bin()
        .args(["a.orionml", "b.orionml"])
        .output()
        .expect("run with multiple files");
    assert_eq!(multiple.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&multiple.stderr).contains("unexpected argument"));
}

#[test]
fn define_supplies_root_global_variables() {
    let mut child = bin()
        .args(["-D", "version=1.2.3", "--define", "name=Orion"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn orionml");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"Version {{version}} by {{name}}.")
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait for orionml");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).expect("utf-8 stdout"),
        "<p>Version 1.2.3 by Orion.</p>\n"
    );
}

#[test]
fn invalid_definitions_fail() {
    let missing_equals = bin()
        .args(["-D", "version"])
        .stdin(Stdio::null())
        .output()
        .expect("run orionml");
    assert_eq!(missing_equals.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing_equals.stderr).contains("expected NAME=VALUE"));

    let duplicate = bin()
        .args(["-D", "version=1", "-D", "version=2"])
        .stdin(Stdio::null())
        .output()
        .expect("run orionml");
    assert_eq!(duplicate.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("duplicate template variable"));
}

#[test]
fn collected_page_resources_are_assembled_for_fragments_and_full_pages() {
    let source = concat!(
        "::css:\n  .x { color: red; }\n\n",
        "正文\n\n",
        "::js:\n  console.log(1)\n",
    );
    let mut child = bin()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn orionml");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(source.as_bytes())
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait for orionml");
    assert!(output.status.success());
    let html = String::from_utf8(output.stdout).expect("utf-8 stdout");
    assert!(
        html.starts_with("<style>\n.x { color: red; }\n</style>\n"),
        "{html}"
    );
    assert!(html.contains("<p>正文</p>\n"), "{html}");
    assert!(html.ends_with("</script>\n"), "{html}");
    assert!(html.contains("console.log(1)"), "{html}");

    let mut child = bin()
        .arg("--full")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn orionml");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(source.as_bytes())
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait for orionml");
    assert!(output.status.success());
    let html = String::from_utf8(output.stdout).expect("utf-8 stdout");
    let head_end = html.find("</head>").expect("head");
    let body_start = html.find("<body>").expect("body");
    assert!(html[..head_end].contains(".x { color: red; }"), "{html}");
    assert!(html[body_start..].contains("console.log(1)"), "{html}");
    assert!(!html[body_start..].contains("<style>"), "{html}");
}

#[test]
fn nested_demo_uses_cli_global_definitions() {
    let mut child = bin()
        .args(["-D", "version=1.2.3"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn orionml");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"::demo:\n  **{{version}}**\n")
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait for orionml");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let html = String::from_utf8(output.stdout).expect("utf-8 stdout");
    assert!(
        html.contains("&lt;strong&gt;1.2.3&lt;/strong&gt;"),
        "{html}"
    );
}

#[test]
fn template_dir_loads_custom_pages_and_can_override_standard_templates() {
    let dir = env::temp_dir().join(format!("orionml-template-dir-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create template dir");
    fs::write(
        dir.join("card.orionml"),
        "::element tag=div class=card:\n  **{{?title}}**: {{body}}\n",
    )
    .expect("write card page");
    fs::write(dir.join("aside.orionml"), "CUSTOM_ASIDE {{body}}\n").expect("write aside page");

    let mut child = bin()
        .args(["--template-dir", dir.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn orionml");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"::card title=Hi:\n  body text\n\n::aside:\n  original\n")
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait for orionml");
    let _ = fs::remove_dir_all(&dir);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let html = String::from_utf8(output.stdout).expect("utf-8 stdout");
    assert!(html.contains("class=\"card\""), "{html}");
    assert!(html.contains("<strong>Hi</strong>: body text"), "{html}");
    assert!(html.contains("CUSTOM_ASIDE"), "{html}");
    assert!(!html.contains("orionml-aside"), "{html}");
}

#[test]
fn renders_builtin_environment_variables_and_build_mode() {
    let mut child = bin()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn orionml");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"{{orionml.version}}|{{build.mode}}|{{platform.os}}")
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait for orionml");
    assert!(output.status.success());
    let html = String::from_utf8(output.stdout).expect("utf-8 stdout");
    assert!(html.contains(env!("CARGO_PKG_VERSION")), "{html}");
    assert!(html.contains("|fragment|"), "{html}");
    assert!(html.contains(std::env::consts::OS), "{html}");

    let mut child = bin()
        .arg("--full")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn orionml");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"{{build.mode}}")
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait for orionml");
    assert!(output.status.success());
    let html = String::from_utf8(output.stdout).expect("utf-8 stdout");
    assert!(
        html.contains("<script id=\"orionml-env\" type=\"application/json\">"),
        "{html}"
    );
    assert!(html.contains("\"mode\":\"full\""), "{html}");
    assert!(html.contains("<p>full</p>"), "{html}");
}
