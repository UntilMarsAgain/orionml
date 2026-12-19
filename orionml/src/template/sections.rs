//! Shared `[label]` section parsing for meta-templates.

/// One `[label]` section with a dedented body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Section {
    pub(super) label: String,
    pub(super) body: String,
}

/// Parses `[label]` sections from a block body.
pub(super) fn parse(source: &str) -> Result<Vec<Section>, String> {
    let lines: Vec<&str> = source.split('\n').collect();
    let mut raw_sections: Vec<(String, Vec<&str>)> = Vec::new();
    let mut base: Option<usize> = None;
    let mut current: Option<(String, Vec<&str>)> = None;

    for (number, raw_line) in lines.iter().enumerate() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if line.trim().is_empty() {
            if let Some((_, body)) = current.as_mut() {
                body.push("");
            }
            continue;
        }
        let indent = leading_whitespace_bytes(line);
        match base {
            None => {
                let Some(label) = section_label(&line[indent..]) else {
                    return Err(format!(
                        "the first non-empty line of a sectioned block must be `[label]` (line {})",
                        number + 1
                    ));
                };
                base = Some(indent);
                current = Some((label, Vec::new()));
            }
            Some(base) => {
                if indent < base {
                    return Err(format!(
                        "line {} is indented less than its `[label]`",
                        number + 1
                    ));
                }
                if indent == base {
                    let Some(label) = section_label(&line[indent..]) else {
                        return Err(format!(
                            "line {} is at the section-label level but has no `[label]`",
                            number + 1
                        ));
                    };
                    if let Some(done) = current.take() {
                        raw_sections.push(done);
                    }
                    current = Some((label, Vec::new()));
                } else if let Some((_, body)) = current.as_mut() {
                    body.push(line);
                }
            }
        }
    }

    if let Some(done) = current.take() {
        raw_sections.push(done);
    }
    if raw_sections.is_empty() {
        return Err("a sectioned block needs at least one `[label]` section".to_string());
    }

    Ok(raw_sections
        .into_iter()
        .map(|(label, lines)| Section {
            label,
            body: finish_body(&lines),
        })
        .collect())
}

fn section_label(line: &str) -> Option<String> {
    let trimmed = line.trim();
    let inner = trimmed.strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() || inner.contains(['[', ']']) {
        return None;
    }
    Some(inner.to_string())
}

fn finish_body(lines: &[&str]) -> String {
    let mut start = 0usize;
    let mut end = lines.len();
    while start < end && lines[start].trim().is_empty() {
        start += 1;
    }
    while end > start && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    if start == end {
        return String::new();
    }
    let body_lines = &lines[start..end];
    let min_indent = body_lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| leading_whitespace_bytes(line))
        .min()
        .unwrap_or(0);
    let mut out = String::new();
    for (index, line) in body_lines.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        if line.trim().is_empty() {
            continue;
        }
        let indent = leading_whitespace_bytes(line).min(min_indent);
        out.push_str(&line[indent..]);
    }
    out.push('\n');
    out
}

fn leading_whitespace_bytes(line: &str) -> usize {
    line.char_indices()
        .find(|(_, ch)| !matches!(ch, ' ' | '\t'))
        .map(|(index, _)| index)
        .unwrap_or(line.len())
}
