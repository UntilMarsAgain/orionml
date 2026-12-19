//! Extraction and dedenting of call block bodies.

/// Extracts the body from a block call's raw source, removing the header line
/// and the common leading indentation of non-blank body lines.
pub(super) fn extract_body(content: &str) -> String {
    let mut split = content.splitn(2, '\n');
    let _header = split.next().unwrap_or("");
    let Some(rest) = split.next() else {
        return String::new();
    };
    let had_newline = rest.ends_with('\n');
    let rest = rest.strip_suffix('\n').unwrap_or(rest);
    let lines: Vec<&str> = rest.split('\n').collect();
    let min_indent = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| leading_whitespace_bytes(line))
        .min()
        .unwrap_or(0);

    let mut out = String::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        if line.trim().is_empty() {
            continue;
        }
        let indent = leading_whitespace_bytes(line).min(min_indent);
        out.push_str(&line[indent..]);
    }
    if had_newline {
        out.push('\n');
    }
    out
}

fn leading_whitespace_bytes(line: &str) -> usize {
    line.char_indices()
        .find(|(_, ch)| !matches!(ch, ' ' | '\t'))
        .map(|(index, _)| index)
        .unwrap_or(line.len())
}
