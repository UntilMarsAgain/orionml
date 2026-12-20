//! The advanced `code` block.

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node};

use super::super::super::args::{self, call_parts};
use super::{error, raw_named};

pub(crate) fn expand_code(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let result = (|| -> Result<Vec<Fragment>, String> {
        let language = raw_named(ctx, header, "lang")?
            .unwrap_or_default()
            .trim()
            .to_string();

        let fold = match raw_named(ctx, header, "fold")?.as_deref().map(str::trim) {
            None | Some("") | Some("off") | Some("false") | Some("no") => None,
            Some("on") | Some("closed") => Some(false),
            Some("open") => Some(true),
            Some(other) => {
                return Err(format!("fold= only accepts on / open / off, got `{other}`"));
            }
        };

        let source = match raw_named(ctx, header, "source")?.as_deref().map(str::trim) {
            Some("") => {
                return Err("source= needs a source URL, or remove the parameter".to_string());
            }
            Some(value) if !safe_source(value) => {
                return Err(
                    "source= uses a disallowed URL scheme (javascript / data / vbscript are rejected)"
                        .to_string(),
                );
            }
            Some(value) => Some(value.to_string()),
            None => None,
        };
        let source_text = raw_named(ctx, header, "source-text")?
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| "View source".to_string());
        if source.is_none() && args::named_arg(header, "source-text").is_some() {
            return Err("source-text= requires source=".to_string());
        }

        let lines_param = raw_named(ctx, header, "lines")?.map(|value| value.trim().to_string());
        let lines_on = match lines_param.as_deref() {
            None => false,
            Some("on" | "true" | "yes" | "1") => true,
            Some("off" | "false" | "no" | "0") => false,
            Some(other) => {
                return Err(format!("lines= only accepts on / off, got `{other}`"));
            }
        };

        let start_param = raw_named(ctx, header, "start")?.map(|value| value.trim().to_string());
        let start = match start_param.as_deref() {
            None => 1,
            Some(value) => match value.parse::<usize>() {
                Ok(number) if number > 0 => number,
                _ => return Err("start= must be a positive integer starting from 1".to_string()),
            },
        };
        if start_param.is_some() && lines_param.as_deref() == Some("off") {
            return Err(
                "start= enables line numbers and cannot be combined with lines=off".to_string(),
            );
        }
        let lines_on = lines_on || start_param.is_some();

        let line_count = body.lines().count().max(1);
        let highlight = match raw_named(ctx, header, "highlight")?
            .as_deref()
            .map(str::trim)
        {
            None => None,
            Some(value) => Some(normalize_highlight(value, start, line_count)?),
        };

        Ok(vec![Fragment::leaf(Node::CodeTemplate {
            language,
            lines: (lines_param.is_some() || start_param.is_some()).then_some(lines_on),
            line_start: start_param.map(|_| start),
            highlight,
            fold,
            source,
            source_text,
            content: body.clone(),
        })])
    })();
    result.unwrap_or_else(|message| error(ctx, header, message, &body))
}

fn safe_source(value: &str) -> bool {
    let probe: String = value
        .chars()
        .filter(|ch| !ch.is_control() && !ch.is_whitespace())
        .collect();
    let lower = probe.to_ascii_lowercase();
    !["javascript:", "data:", "vbscript:"]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

fn normalize_highlight(value: &str, start: usize, line_count: usize) -> Result<String, String> {
    if value.is_empty() {
        return Err("highlight= needs line numbers, for example `2-3,5`".to_string());
    }
    let end = start.saturating_add(line_count).saturating_sub(1);
    let mut parts = Vec::new();
    for piece in value.split(',') {
        let piece = piece.trim();
        if piece.is_empty() {
            return Err(
                "highlight= contains an empty range; write ranges like `2-3,5`".to_string(),
            );
        }
        let (from, to) = match piece.split_once('-') {
            Some((from, to)) => (from.trim(), Some(to.trim())),
            None => (piece, None),
        };
        let from = parse_line_number(from, "highlight=")?;
        let to = match to {
            Some(to) => parse_line_number(to, "highlight=")?,
            None => from,
        };
        if to < from {
            return Err(format!("highlight= range `{piece}` ends before it starts"));
        }
        if from < start || to > end {
            return Err(format!(
                "highlight= range `{piece}` is outside the code block: current lines are {start}-{end}"
            ));
        }
        parts.push(if from == to {
            from.to_string()
        } else {
            format!("{from}-{to}")
        });
    }
    Ok(parts.join(","))
}

fn parse_line_number(value: &str, what: &str) -> Result<usize, String> {
    match value.parse::<usize>() {
        Ok(number) if number > 0 => Ok(number),
        _ => Err(format!("`{value}` in {what} is not a positive integer")),
    }
}
