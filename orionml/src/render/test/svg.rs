use super::*;

#[test]
fn image_svg_data_uri_is_sanitized_and_reencoded() {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    let raw = r#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" onload="alert(1)"><script>alert(2)</script><path d="M0 0"/></svg>"#;
    let encoded = STANDARD.encode(raw);
    let source = format!("::image alt=图:\n  data:image/svg+xml;charset=utf-8;base64,{encoded}\n");
    let html = render_html(&parse(&source));
    let src = html
        .split("src=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("image src");
    let payload = src
        .strip_prefix("data:image/svg+xml;base64,")
        .expect("canonical svg data uri");
    let sanitized = String::from_utf8(STANDARD.decode(payload).unwrap()).unwrap();
    assert!(sanitized.contains("<path"), "{sanitized}");
    assert!(
        sanitized.contains("xmlns=\"http://www.w3.org/2000/svg\""),
        "{sanitized}"
    );
    assert!(!sanitized.contains("script"), "{sanitized}");
    assert!(!sanitized.contains("alert"), "{sanitized}");
    assert!(!sanitized.contains("onload"), "{sanitized}");
}

#[test]
fn inline_svg_ids_are_unique_across_nested_renders() {
    let html = render_html(&parse(concat!(
        "::svg mode=inline:\n",
        "  <svg viewBox=\"0 0 4 4\"><path id=\"g\" d=\"M0 0\"/></svg>\n\n",
        "::html:\n",
        "  <markdown>\n",
        "  ::svg mode=inline:\n",
        "    <svg viewBox=\"0 0 4 4\"><path id=\"g\" d=\"M0 0\"/></svg>\n",
        "  </markdown>\n",
    )));
    let ids: Vec<&str> = html
        .match_indices("id=\"")
        .map(|(at, _)| {
            let rest = &html[at + 4..];
            rest.split('"').next().unwrap_or("")
        })
        .filter(|id| id.starts_with("orionml-svg-"))
        .collect();
    assert_eq!(ids.len(), 2, "{ids:?}: {html}");
    assert_ne!(ids[0], ids[1], "{ids:?}: {html}");
}

#[test]
fn runtime_placeholders_render_browser_binding_markers() {
    let html = render_html(&parse(
        "时间 {{runtime.datetime.utc}} / {{runtime.datetime.local}}，语言 {{runtime.locale}}。\n",
    ));
    assert!(
        html.contains("<time data-orionml-now=\"utc\" data-orionml-format=\"datetime\"></time>"),
        "{html}"
    );
    assert!(
        html.contains("<time data-orionml-now=\"local\" data-orionml-format=\"datetime\"></time>"),
        "{html}"
    );
    assert!(
        html.contains("<span data-orionml-runtime=\"locale\"></span>"),
        "{html}"
    );

    let sole = render_html(&parse("{{?runtime.date.utc}}\n"));
    assert!(
        sole.contains("<p><time data-orionml-now=\"utc\" data-orionml-format=\"date\"></time></p>"),
        "{sole}"
    );
    let initialized = render_html(&parse("{{runtime.initialized.timestamp}}\n"));
    assert!(
        initialized.contains("<span data-orionml-runtime=\"initialized.timestamp\"></span>"),
        "{initialized}"
    );
}

#[test]
fn svg_block_renders_sanitized_inline_svg() {
    let block = render_html(&parse(
        r##"::svg alt="示意图" caption="图注" mode=center width=320:
  <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" onload="alert(1)">
    <script>alert(2)</script>
    <defs><linearGradient id="g"><stop offset="0" stop-color="#fff"/></linearGradient></defs>
    <rect width="10" height="10" fill="url(#g)"/>
    <use href="#g"/>
  </svg>
"##,
    ));
    assert!(
        block.contains("<figure class=\"orionml-svg orionml-svg--center\">"),
        "{block}"
    );
    assert!(block.contains("role=\"img\""), "{block}");
    assert!(block.contains("aria-label=\"示意图\""), "{block}");
    assert!(block.contains("viewBox=\"0 0 10 10\""), "{block}");
    assert!(block.contains("style=\"max-width: 320px;\""), "{block}");
    assert!(block.contains("<figcaption>图注</figcaption>"), "{block}");
    assert!(!block.contains("script"), "{block}");
    assert!(!block.contains("alert"), "{block}");
    assert!(!block.contains("onload"), "{block}");
    let id = block
        .split("id=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap();
    assert!(id.starts_with("orionml-svg-"), "{block}");
    assert!(block.contains(&format!("fill=\"url(#{id})\"")), "{block}");
    assert!(block.contains(&format!("href=\"#{id}\"")), "{block}");

    let inline = render_html(&parse(
        "::svg alt=图标 mode=inline:\n  <svg viewBox=\"0 0 24 24\"><path d=\"M0 0\"/></svg>\n",
    ));
    assert!(
        inline.contains("<svg xmlns=\"http://www.w3.org/2000/svg\""),
        "{inline}"
    );
    assert!(
        inline.contains("class=\"orionml-svg__graphic orionml-svg--inline\""),
        "{inline}"
    );
    assert!(inline.contains("role=\"img\""), "{inline}");
    assert!(!inline.contains("<figure"), "{inline}");
    assert!(!inline.contains("<figcaption"), "{inline}");

    let decorative = render_html(&parse(
        "::svg mode=inline:\n  <svg viewBox=\"0 0 24 24\"></svg>\n",
    ));
    assert!(decorative.contains("aria-hidden=\"true\""), "{decorative}");
}

#[test]
fn svg_block_reports_usage_and_structure_errors() {
    for (source, needle) in [
        ("::svg:\n", "missing SVG body"),
        (
            "::svg mode=inline caption=图注:\n  <svg></svg>\n",
            "mode=inline",
        ),
        (
            "::svg src=/x.svg:\n  <svg></svg>\n",
            "does not support src=",
        ),
        ("::svg:\n  <div>x</div>\n", "single complete"),
        ("::svg:\n  <svg></svg><svg></svg>\n", "single complete"),
        ("::svg:\n  <!DOCTYPE svg><svg></svg>\n", "DOCTYPE"),
    ] {
        let html = render_html(&parse(source));
        assert!(
            html.contains("orionml-template--problem"),
            "{source:?}: {html}"
        );
        assert!(html.contains(needle), "{source:?}: {html}");
    }
}
