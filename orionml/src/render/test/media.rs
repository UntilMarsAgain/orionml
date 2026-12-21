use super::*;

#[test]
fn image_video_and_audio_render_expected_markup() {
    let image = render_html(&parse(
        "::image alt=示意图 width=320 height=200 caption=图注:\n  /img/a.png\n",
    ));
    assert!(
        image.contains("<figure class=\"orionml-image orionml-image--center\">"),
        "{image}"
    );
    assert!(
        image.contains("<img src=\"/img/a.png\" alt=\"示意图\" loading=\"lazy\" style=\"max-width: 320px;max-height: 200px;\">"),
        "{image}"
    );
    assert!(image.contains("<figcaption>图注</figcaption>"), "{image}");

    let from_body = render_html(&parse("::image alt=图:\n  /x.svg\n"));
    assert!(from_body.contains("src=\"/x.svg\""), "{from_body}");
    let normalized = render_html(&parse("::image alt=图:\n  /图 片.png\n"));
    assert!(
        normalized.contains("src=\"/%E5%9B%BE%20%E7%89%87.png\""),
        "{normalized}"
    );
    assert!(!from_body.contains("<figcaption>"), "{from_body}");
    let no_alt = render_html(&parse("::image:\n  /x.png\n"));
    assert!(no_alt.contains("alt=\"\""), "{no_alt}");
    let sneaky = render_html(&parse(
        "::image width=\"1px; background: url(//evil)\":\n  /x.svg\n",
    ));
    assert!(!sneaky.contains("style="), "{sneaky}");

    let inline = render_html(&parse("::image mode=inline alt=星标:\n  /i.svg\n"));
    assert!(inline.contains(
        "<img class=\"orionml-image orionml-image--inline\" src=\"/i.svg\" alt=\"星标\" loading=\"lazy\">"
    ), "{inline}");
    let inline_ignores_size = render_html(&parse(
        "::image mode=inline width=20 height=30 alt=星标:\n  /i.svg\n",
    ));
    assert!(
        inline_ignores_size.contains(
            "<img class=\"orionml-image orionml-image--inline\" src=\"/i.svg\" alt=\"星标\" loading=\"lazy\">"
        ),
        "{inline_ignores_size}"
    );
    assert!(
        !inline_ignores_size.contains("style="),
        "{inline_ignores_size}"
    );
    assert!(!inline.contains("<figure"), "{inline}");
    assert!(!inline.contains("<figcaption"), "{inline}");

    let video = render_html(&parse(
        "::video caption=视频说明 width=480 mode=right:\n  /v.mp4\n",
    ));
    assert!(
        video
            .contains("<figure class=\"orionml-media orionml-media--video orionml-media--right\">"),
        "{video}"
    );
    assert!(
        video.contains("<video src=\"/v.mp4\" controls=\"controls\" preload=\"metadata\" style=\"max-width: 480px;\">"),
        "{video}"
    );
    assert!(
        video.contains("<figcaption>视频说明</figcaption>"),
        "{video}"
    );
    assert!(video.contains("</video>"), "{video}");

    let audio = render_html(&parse("::audio caption=声音注释:\n  /a.mp3\n"));
    assert!(
        audio.contains(
            "<figure class=\"orionml-media orionml-media--audio orionml-media--center\">"
        ),
        "{audio}"
    );
    assert!(
        audio.contains("<audio src=\"/a.mp3\" controls=\"controls\" preload=\"metadata\"></audio>"),
        "{audio}"
    );
    assert!(
        audio.contains("<figcaption>声音注释</figcaption>"),
        "{audio}"
    );
}

#[test]
fn media_blocks_accept_inline_data_and_base64_sources() {
    let data_uri = render_html(&parse(
        "::image alt=像素:\n  data:image/png;base64,iVBORw0KGgo=\n",
    ));
    assert!(
        data_uri.contains("src=\"data:image/png;base64,iVBORw0KGgo=\""),
        "{data_uri}"
    );

    let raw_base64 = render_html(&parse(
        "::image alt=像素 encoding=base64:\n  iVBORw0KGgo=\n",
    ));
    assert!(
        raw_base64.contains("src=\"data:image/png;base64,iVBORw0KGgo=\""),
        "{raw_base64}"
    );

    let mime_check = render_html(&parse(
        "::image encoding=base64 mime=image/png:\n  iVBORw0KGgo=\n",
    ));
    assert!(
        mime_check.contains("src=\"data:image/png;base64,iVBORw0KGgo=\""),
        "{mime_check}"
    );

    let wrapped = render_html(&parse("::image encoding=base64:\n  iVBORw0K\n  Ggo=\n"));
    assert!(
        wrapped.contains("src=\"data:image/png;base64,iVBORw0KGgo=\""),
        "{wrapped}"
    );

    let video = render_html(&parse(
        "::video:\n  data:video/mp4;base64,AAAAIGZ0eXBpc29t\n",
    ));
    assert!(
        video.contains("src=\"data:video/mp4;base64,AAAAIGZ0eXBpc29t\""),
        "{video}"
    );

    let audio = render_html(&parse("::audio encoding=base64:\n  UklGRgAAAABXQVZF\n"));
    assert!(
        audio.contains("src=\"data:audio/wav;base64,UklGRgAAAABXQVZF\""),
        "{audio}"
    );
}

#[test]
fn media_blocks_reject_bad_inline_sources() {
    for (source, needle) in [
        ("::image:\n", "missing image source"),
        ("::image src=/a.png:\n  /b.png\n", "`src=` was removed"),
        ("::image:\n  javascript:alert(1)\n", "disallowed scheme"),
        ("::image:\n  /a.png\n  /b.png\n", "single-line URL"),
        (
            "::image:\n  data:text/html;base64,QQ==\n",
            "does not support MIME",
        ),
        (
            "::image:\n  data:image/png;base64,/9j/4AAQ\n",
            "does not match",
        ),
        ("::image:\n  data:image/png,iVBORw0KGgo=\n", "base64"),
        (
            "::image encoding=base64 mime=image/jpeg:\n  iVBORw0KGgo=\n",
            "does not match",
        ),
        (
            "::image encoding=base64:\n  data:image/png;base64,iVBORw0KGgo=\n",
            "data URI",
        ),
        ("::image encoding=base64:\n  not-base64!\n", "base64"),
        (
            "::image:\n  <svg xmlns=\"http://www.w3.org/2000/svg\"></svg>\n",
            "::svg",
        ),
        ("::video:\n", "missing video source"),
        (
            "::audio:\n  data:image/png;base64,iVBORw0KGgo=\n",
            "does not support MIME",
        ),
    ] {
        let html = render_html(&parse(source));
        assert!(
            html.contains("orionml-template--problem"),
            "{source:?}: {html}"
        );
        assert!(html.contains(needle), "{source:?}: {html}");
    }
}

#[test]
fn media_blocks_report_usage_errors() {
    for (source, needle) in [
        (
            "::image mode=wat:\n  /x.png\n",
            "left / center / right / inline",
        ),
        (
            "::image align=right:\n  /x.png\n",
            "align= was replaced by mode=",
        ),
        (
            "::image mode=left align=right:\n  /x.png\n",
            "align= was replaced by mode=",
        ),
        (
            "::image width=wide:\n  /x.png\n",
            "`width=` only accepts",
        ),
        (
            "::image mode=inline alt=a caption=c:\n  /x.png\n",
            "mode=inline",
        ),
        (
            "::video mode=inline:\n  /x.mp4\n",
            "video and audio do not support mode=inline",
        ),
        ("::audio mode=up:\n  /a.mp3\n", "left / center / right"),
    ] {
        let html = render_html(&parse(source));
        assert!(
            html.contains("orionml-template--problem"),
            "{source:?}: {html}"
        );
        assert!(html.contains(needle), "{source:?}: {html}");
    }
}
