//! Validated style values for the unified `::style` meta-template.

use std::collections::{HashMap, HashSet};

/// Normalizes `#rgb` / `#rrggbb` colors to lowercase `#rrggbb`.
pub(super) fn normalize_hex(value: &str) -> Option<String> {
    let body = value.trim().strip_prefix('#')?;
    let expanded: String = match body.len() {
        3 => body.chars().flat_map(|ch| [ch, ch]).collect(),
        6 => body.to_string(),
        _ => return None,
    };
    if !expanded.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("#{}", expanded.to_lowercase()))
}

/// Picks a readable foreground color for a background hex color.
pub(super) fn text_on(background: &str) -> &'static str {
    let Some(body) = background.strip_prefix('#') else {
        return "var(--orionml-text, #1a1c1f)";
    };
    let Ok(value) = u32::from_str_radix(body, 16) else {
        return "var(--orionml-text, #1a1c1f)";
    };
    let (r, g, b) = ((value >> 16) & 0xff, (value >> 8) & 0xff, value & 0xff);
    let luminance = (0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64) / 255.0;
    if luminance > 0.6 {
        "#101010"
    } else {
        "#f5f5f5"
    }
}

/// Validates a CSS length (number + allowed unit) and optionally defaults to px.
pub(super) fn size_value(value: &str, default_px: bool) -> Option<String> {
    let trimmed = value.trim();
    let digits: String = trimmed
        .chars()
        .take_while(|ch| ch.is_ascii_digit() || *ch == '.')
        .collect();
    if digits.is_empty() || digits.parse::<f64>().is_err() {
        return None;
    }
    let unit = &trimmed[digits.len()..];
    if !matches!(unit, "" | "px" | "%" | "em" | "rem" | "vh" | "vw") {
        return None;
    }
    let unit = if unit.is_empty() && default_px {
        "px"
    } else {
        unit
    };
    Some(format!("{digits}{unit}"))
}

pub(super) fn height_declaration(value: &str) -> Result<String, String> {
    let Some(size) = size_value(value, true) else {
        return Err(
            "`height=` only accepts a number with unit px / % / em / rem / vh / vw".to_string(),
        );
    };
    Ok(format!(
        "min-height: {size}; display: flex; align-items: center; justify-content: center;"
    ))
}

pub(super) fn indent_declaration(value: &str) -> Result<String, String> {
    let number: f64 = value
        .trim()
        .parse()
        .map_err(|_| "`indent=` only accepts a non-negative number".to_string())?;
    if !number.is_finite() || number < 0.0 {
        return Err("`indent=` only accepts a non-negative number".to_string());
    }
    Ok(format!("--orionml-indent: {number};"))
}

/// Builds validated color declarations for `color=` / `text=`.
pub(super) fn color_declarations(
    color: Option<&str>,
    text: Option<&str>,
) -> Result<Vec<String>, String> {
    let mut declarations = Vec::new();
    let color = color.filter(|value| !value.trim().is_empty());
    let text = text.filter(|value| !value.trim().is_empty());
    if let Some(color) = color {
        let Some(hex) = normalize_hex(color) else {
            return Err("`color=` only accepts #rgb or #rrggbb".to_string());
        };
        declarations.push(format!("background: {hex};"));
        match text {
            None => declarations.push(format!("color: {};", text_on(&hex))),
            Some(text) if text.trim().eq_ignore_ascii_case("auto") => {
                declarations.push(format!("color: {};", text_on(&hex)));
            }
            Some(text) => {
                let Some(fg) = normalize_hex(text) else {
                    return Err("`text=` only accepts #rgb, #rrggbb or auto".to_string());
                };
                declarations.push(format!("color: {fg};"));
            }
        }
    } else if let Some(text) = text {
        if !text.trim().eq_ignore_ascii_case("auto") {
            let Some(fg) = normalize_hex(text) else {
                return Err("`text=` only accepts #rgb, #rrggbb or auto".to_string());
            };
            declarations.push(format!("color: {fg};"));
        }
    }
    Ok(declarations)
}

/// Accumulates inline style declarations and validated custom properties.
#[derive(Default)]
pub(super) struct StyleBuilder {
    declarations: Vec<String>,
    variables: Vec<(String, String)>,
    backgrounds: HashSet<String>,
    foregrounds: HashSet<String>,
}

impl StyleBuilder {
    pub(super) fn new() -> Self {
        Self::default()
    }

    pub(super) fn push(&mut self, declaration: impl Into<String>) {
        self.declarations.push(declaration.into());
    }

    pub(super) fn add_custom(&mut self, name: &str, raw_value: &str) -> Result<(), String> {
        let Some(rest) = name.strip_prefix("--") else {
            return Err(format!("style variable `{name}` must start with `--`"));
        };
        if rest.is_empty()
            || !rest
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        {
            return Err(format!(
                "style variable `{name}` may only contain letters, digits, `-` and `_`"
            ));
        }
        let value = raw_value.trim();
        if value.is_empty() {
            return Ok(());
        }
        let value = if name.ends_with("-bg") {
            normalize_hex(value)
                .ok_or_else(|| format!("style variable `{name}` only accepts #rgb / #rrggbb"))?
        } else if name.ends_with("-fg") {
            if value.eq_ignore_ascii_case("auto") {
                "auto".to_string()
            } else {
                normalize_hex(value).ok_or_else(|| {
                    format!("style variable `{name}` only accepts #rgb / #rrggbb or auto")
                })?
            }
        } else {
            normalize_hex(value)
                .or_else(|| size_value(value, false))
                .ok_or_else(|| {
                    format!(
                        "style variable `{name}` only accepts #rgb / #rrggbb or a length with px / % / em / rem / vh / vw"
                    )
                })?
        };
        if name.ends_with("-bg") {
            self.backgrounds.insert(name.to_string());
        }
        if name.ends_with("-fg") {
            self.foregrounds.insert(name.to_string());
        }
        self.variables.push((name.to_string(), value));
        Ok(())
    }

    pub(super) fn finish(self) -> Result<Option<String>, String> {
        for (name, value) in &self.variables {
            if value != "auto" {
                continue;
            }
            let Some(bg) = name
                .strip_suffix("-fg")
                .map(|prefix| format!("{prefix}-bg"))
            else {
                return Err(format!(
                    "style variable `{name}` used auto, but it is not a --name-fg variable"
                ));
            };
            if !self.backgrounds.contains(&bg) {
                return Err(format!(
                    "style variable `{name}` used auto, but `{bg}` was not provided"
                ));
            }
        }

        let values: HashMap<String, String> = self.variables.iter().cloned().collect();
        let mut out_vars: Vec<(String, String)> = Vec::new();
        for (name, value) in self.variables {
            if value == "auto" {
                let bg = format!("{}-bg", name.strip_suffix("-fg").expect("checked above"));
                let bg_value = values
                    .get(&bg)
                    .ok_or_else(|| format!("style variable `{name}` has no matching `{bg}`"))?;
                let hex = normalize_hex(bg_value).expect("background was validated");
                out_vars.push((name, text_on(&hex).to_string()));
                continue;
            }
            let auto_fg = name.ends_with("-bg")
                && !self
                    .foregrounds
                    .contains(&format!("{}-fg", name.strip_suffix("-bg").unwrap_or(&name)));
            let auto_value = auto_fg.then(|| text_on(&value).to_string());
            out_vars.push((name.clone(), value));
            if let (Some(fg), Some(value)) = (
                name.strip_suffix("-bg")
                    .map(|prefix| format!("{prefix}-fg")),
                auto_value,
            ) {
                out_vars.push((fg, value));
            }
        }

        let mut all = self.declarations;
        for (name, value) in out_vars {
            all.push(format!("{name}: {value};"));
        }
        Ok((!all.is_empty()).then(|| all.join(" ")))
    }
}
