//! Custom template-page directory loading.

use std::fs;
use std::path::{Path, PathBuf};

pub(crate) fn load_template_dir(dir: &Path) -> Result<orionml::TemplatePages, String> {
    let entries = fs::read_dir(dir)
        .map_err(|error| format!("template directory {}: {error}", dir.display()))?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension == "orionml")
        })
        .collect();
    paths.sort();

    let mut pages = orionml::template::pages::MemoryTemplates::new();
    for path in paths {
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| format!("template page {}: {error}", path.display()))?;
        if !metadata.file_type().is_file() {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let Some(key) = orionml::template::pages::page_key(stem) else {
            return Err(format!("invalid template page name: {}", path.display()));
        };
        let text = fs::read_to_string(&path)
            .map_err(|error| format!("template page {}: {error}", path.display()))?;
        if pages.insert(key.clone(), text).is_some() {
            return Err(format!(
                "duplicate template page name `{key}` (case-insensitive) in {}",
                dir.display()
            ));
        }
    }
    Ok(pages.into_pages())
}
