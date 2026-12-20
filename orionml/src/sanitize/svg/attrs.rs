//! SVG attribute validation and reference rewriting.

use std::collections::HashMap;

pub(super) fn canonical_attr(lower: &str) -> Option<&'static str> {
    Some(match lower {
        "id" => "id",
        "class" => "class",
        "role" => "role",
        "aria-label" => "aria-label",
        "aria-hidden" => "aria-hidden",
        "focusable" => "focusable",
        "viewbox" => "viewBox",
        "preserveaspectratio" => "preserveAspectRatio",
        "d" => "d",
        "points" => "points",
        "x" => "x",
        "y" => "y",
        "x1" => "x1",
        "y1" => "y1",
        "x2" => "x2",
        "y2" => "y2",
        "cx" => "cx",
        "cy" => "cy",
        "r" => "r",
        "rx" => "rx",
        "ry" => "ry",
        "fx" => "fx",
        "fy" => "fy",
        "fr" => "fr",
        "width" => "width",
        "height" => "height",
        "transform" => "transform",
        "pathlength" => "pathLength",
        "fill" => "fill",
        "fill-opacity" => "fill-opacity",
        "fill-rule" => "fill-rule",
        "stroke" => "stroke",
        "stroke-width" => "stroke-width",
        "stroke-linecap" => "stroke-linecap",
        "stroke-linejoin" => "stroke-linejoin",
        "stroke-miterlimit" => "stroke-miterlimit",
        "stroke-dasharray" => "stroke-dasharray",
        "stroke-dashoffset" => "stroke-dashoffset",
        "stroke-opacity" => "stroke-opacity",
        "opacity" => "opacity",
        "color" => "color",
        "stop-color" => "stop-color",
        "stop-opacity" => "stop-opacity",
        "offset" => "offset",
        "clip-path" => "clip-path",
        "clip-rule" => "clip-rule",
        "mask" => "mask",
        "marker-start" => "marker-start",
        "marker-mid" => "marker-mid",
        "marker-end" => "marker-end",
        "visibility" => "visibility",
        "display" => "display",
        "overflow" => "overflow",
        "font-family" => "font-family",
        "font-size" => "font-size",
        "font-weight" => "font-weight",
        "font-style" => "font-style",
        "text-anchor" => "text-anchor",
        "dominant-baseline" => "dominant-baseline",
        "alignment-baseline" => "alignment-baseline",
        "baseline-shift" => "baseline-shift",
        "letter-spacing" => "letter-spacing",
        "word-spacing" => "word-spacing",
        "writing-mode" => "writing-mode",
        "direction" => "direction",
        "paint-order" => "paint-order",
        "vector-effect" => "vector-effect",
        "shape-rendering" => "shape-rendering",
        "text-rendering" => "text-rendering",
        "image-rendering" => "image-rendering",
        "color-interpolation" => "color-interpolation",
        "gradientunits" => "gradientUnits",
        "gradienttransform" => "gradientTransform",
        "spreadmethod" => "spreadMethod",
        "patternunits" => "patternUnits",
        "patterncontentunits" => "patternContentUnits",
        "patterntransform" => "patternTransform",
        "clippathunits" => "clipPathUnits",
        "maskunits" => "maskUnits",
        "maskcontentunits" => "maskContentUnits",
        "markerwidth" => "markerWidth",
        "markerheight" => "markerHeight",
        "refx" => "refX",
        "refy" => "refY",
        "orient" => "orient",
        "markerunits" => "markerUnits",
        "startoffset" => "startOffset",
        "method" => "method",
        "spacing" => "spacing",
        "lengthadjust" => "lengthAdjust",
        "textlength" => "textLength",
        "side" => "side",
        "dx" => "dx",
        "dy" => "dy",
        "rotate" => "rotate",
        _ => return None,
    })
}

pub(super) fn valid_class_token(token: &str) -> bool {
    !token.is_empty()
        && token
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
}

pub(super) fn dangerous_value(value: &str) -> bool {
    let compact: String = value
        .chars()
        .filter(|ch| !ch.is_whitespace() && !ch.is_control())
        .collect::<String>()
        .to_ascii_lowercase();
    compact.contains("javascript:") || compact.contains("vbscript:") || compact.contains("data:")
}

pub(super) fn rewrite_url_refs(value: &str, ids: &HashMap<String, String>) -> Option<String> {
    let lower = value.to_ascii_lowercase();
    let mut out = String::new();
    let mut pos = 0;
    while let Some(rel) = lower[pos..].find("url(") {
        let start = pos + rel;
        out.push_str(&value[pos..start]);
        let inner_start = start + 4;
        let close = inner_start + lower[inner_start..].find(')')?;
        let raw = value[inner_start..close].trim();
        let raw = raw
            .strip_prefix('"')
            .and_then(|inner| inner.strip_suffix('"'))
            .or_else(|| {
                raw.strip_prefix('\'')
                    .and_then(|inner| inner.strip_suffix('\''))
            })
            .unwrap_or(raw)
            .trim();
        let id = raw.strip_prefix('#')?;
        let mapped = ids.get(id)?;
        out.push_str("url(#");
        out.push_str(mapped);
        out.push(')');
        pos = close + 1;
    }
    out.push_str(&value[pos..]);
    Some(out)
}
