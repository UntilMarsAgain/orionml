use super::sanitize_svg;

#[test]
fn sanitizes_scripts_events_and_external_references() {
    let svg = sanitize_svg(
            r#"<svg viewBox="0 0 10 10" onload="alert(1)"><script>alert(2)</script><a href="javascript:alert(3)"><text>evil</text></a><path d="M0 0"/><image href="https://evil.example/x.png"/><rect width="10" height="10" fill="url(https://evil.example/x)"/><circle cx="5" cy="5" r="2" style="fill:red"/></svg>"#,
            "p-",
            &[],
        )
        .unwrap();
    assert!(svg.contains("<path"), "{svg}");
    assert!(svg.contains("<rect"), "{svg}");
    assert!(!svg.contains("script"), "{svg}");
    assert!(!svg.contains("alert"), "{svg}");
    assert!(!svg.contains("onload"), "{svg}");
    assert!(!svg.contains("evil.example"), "{svg}");
    assert!(!svg.contains("style="), "{svg}");
    assert!(!svg.contains("<image"), "{svg}");
}

#[test]
fn namespaces_ids_and_rewrites_local_references() {
    let svg = sanitize_svg(
            r##"<svg viewBox="0 0 10 10"><defs><linearGradient id="g"><stop offset="0" stop-color="#fff"/></linearGradient></defs><rect width="10" height="10" fill="url(#g)"/><use href="#g"/></svg>"##,
            "om-svg-1-",
            &[("class", "icon".to_string()), ("aria-label", "图示".to_string())],
        )
        .unwrap();
    assert!(svg.contains("id=\"om-svg-1-g\""), "{svg}");
    assert!(svg.contains("fill=\"url(#om-svg-1-g)\""), "{svg}");
    assert!(svg.contains("href=\"#om-svg-1-g\""), "{svg}");
    assert!(svg.contains("class=\"icon\""), "{svg}");
    assert!(svg.contains("aria-label=\"图示\""), "{svg}");
}

#[test]
fn rejects_non_svg_roots_and_doctype() {
    for source in [
        "<div>no</div>",
        "<svg></svg><svg></svg>",
        "<svg></svg> extra",
        "<!DOCTYPE svg><svg></svg>",
    ] {
        assert!(sanitize_svg(source, "p-", &[]).is_err(), "{source}");
    }
}
