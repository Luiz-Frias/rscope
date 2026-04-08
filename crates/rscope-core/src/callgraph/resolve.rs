//! Module path resolution, alias resolution, and worktree file discovery.

use std::path::{Path, PathBuf};

use crate::context::ProjectSettings;
use crate::imports::ImportBlock;
use crate::parser::{LangId, detect_language};
use crate::rust_resolve::{self, ModTree};

// ---------------------------------------------------------------------------
// Module path resolution
// ---------------------------------------------------------------------------

/// Resolve a module path relative to a directory.
///
/// Handles both TS/JS relative imports (`./utils`) and Rust use paths
/// (`crate::server::handler`). For Rust paths, `project_root` is used
/// to find the crate's `src/` directory.
pub(crate) fn resolve_module_path(from_dir: &Path, module_path: &str) -> Option<PathBuf> {
    // Rust crate-rooted paths: crate::, self::, super::
    if module_path.starts_with("crate::")
        || module_path.starts_with("self::")
        || module_path.starts_with("super::")
    {
        return resolve_rust_module_path(from_dir, module_path);
    }

    // TS/JS relative imports
    if !module_path.starts_with('.') {
        return None;
    }

    let base = from_dir.join(module_path);

    if base.is_file() {
        return Some(std::fs::canonicalize(&base).unwrap_or(base));
    }

    let extensions = [".ts", ".tsx", ".js", ".jsx"];
    for ext in &extensions {
        let with_ext = base.with_extension(ext.trim_start_matches('.'));
        if with_ext.is_file() {
            return Some(std::fs::canonicalize(&with_ext).unwrap_or(with_ext));
        }
    }

    if base.is_dir()
        && let Some(index) = find_index_file(&base)
    {
        return Some(index);
    }

    None
}

/// Resolve a Rust use path (`crate::foo::bar`) to a file path.
///
/// Walks up from `from_dir` to find the crate root (src/ directory),
/// then resolves the path through the module tree.
fn resolve_rust_module_path(from_dir: &Path, use_path: &str) -> Option<PathBuf> {
    // Find the crate root by walking up from from_dir looking for src/lib.rs or src/main.rs
    let crate_root = find_crate_src_root(from_dir)?;
    let mod_tree = ModTree::from_crate_root(&crate_root);

    // Construct a synthetic "from_file" for self::/super:: resolution
    // from_dir is the directory of the calling file
    let from_file = from_dir.join("_.rs"); // placeholder filename

    let (file, _symbol) = rust_resolve::resolve_rust_use_path(&mod_tree, use_path, &from_file)?;
    Some(file)
}

/// Walk up from a directory to find the `src/` directory containing lib.rs or main.rs.
fn find_crate_src_root(from_dir: &Path) -> Option<PathBuf> {
    let mut dir = from_dir;
    loop {
        // Check if this IS the src dir
        if dir.join("lib.rs").is_file() || dir.join("main.rs").is_file() {
            return Some(dir.to_path_buf());
        }
        // Check for src/ subdirectory
        let src = dir.join("src");
        if src.join("lib.rs").is_file() || src.join("main.rs").is_file() {
            return Some(src);
        }
        match dir.parent() {
            Some(parent) => dir = parent,
            None => return None,
        }
    }
}

/// Find an index file in a directory.
pub(super) fn find_index_file(dir: &Path) -> Option<PathBuf> {
    let candidates = ["index.ts", "index.tsx", "index.js", "index.jsx"];
    for name in &candidates {
        let p = dir.join(name);
        if p.is_file() {
            return Some(std::fs::canonicalize(&p).unwrap_or(p));
        }
    }
    None
}

/// Resolve an aliased import: `import { foo as bar } from './utils'`
/// where `local_name` is "bar". Returns `(original_name, resolved_file_path)`.
pub(super) fn resolve_aliased_import(
    local_name: &str,
    import_block: &ImportBlock,
    caller_dir: &Path,
) -> Option<(String, PathBuf)> {
    for imp in &import_block.imports {
        // Parse the raw text to find "as <alias>" patterns
        // This handles: import { foo as bar, baz as qux } from './mod'
        if let Some(original) = find_alias_original(&imp.raw_text, local_name)
            && let Some(resolved_path) = resolve_module_path(caller_dir, &imp.module_path)
        {
            return Some((original, resolved_path));
        }
    }
    None
}

/// Parse import raw text to find the original name for an alias.
/// Given raw text like `import { foo as bar, baz } from './utils'` and
/// local_name "bar", returns Some("foo").
pub(crate) fn find_alias_original(raw_import: &str, local_name: &str) -> Option<String> {
    // Look for pattern: <original> as <alias>
    // This is a simple text-based search; handles the common TS/JS pattern
    let search = format!(" as {}", local_name);
    if let Some(pos) = raw_import.find(&search) {
        // Walk backwards from `pos` to find the original name
        let before = &raw_import[..pos];
        // The original name is the last word-like token before " as "
        let original = before
            .rsplit(|c: char| c == '{' || c == ',' || c.is_whitespace())
            .find(|s| !s.is_empty())?;
        return Some(original.to_string());
    }
    None
}

// ---------------------------------------------------------------------------
// Worktree file discovery
// ---------------------------------------------------------------------------

pub(crate) fn is_excluded_dir_name(name: &str) -> bool {
    name.starts_with('.')
        || matches!(
            name,
            "node_modules" | "target" | "venv" | "__pycache__" | "dist" | "build"
        )
}

/// Walk project files respecting .gitignore, excluding common non-source dirs.
///
/// Returns an iterator of file paths for supported source file types.
pub fn walk_project_files(root: &Path) -> std::vec::IntoIter<PathBuf> {
    walk_project_files_with_settings(root, None).into_iter()
}

/// Walk project files honoring project language and exclude settings.
pub fn walk_project_files_with_settings(
    root: &Path,
    settings: Option<&ProjectSettings>,
) -> Vec<PathBuf> {
    use ignore::WalkBuilder;

    let root = root.to_path_buf();
    let exclude_patterns = configured_excludes(settings);
    let allowed_languages = configured_languages(settings);

    let walker = WalkBuilder::new(&root)
        .hidden(true)         // skip hidden files/dirs
        .git_ignore(true)     // respect .gitignore
        .git_global(true)     // respect global gitignore
        .git_exclude(true)    // respect .git/info/exclude
        .filter_entry(move |entry| {
            let name = entry.file_name().to_string_lossy();
            // Always exclude these directories regardless of .gitignore
            if entry.file_type().is_some_and(|ft| ft.is_dir()) {
                return !is_excluded_dir_name(name.as_ref())
                    && !is_config_excluded_dir(&root, entry.path(), &exclude_patterns);
            }
            true
        })
        .build();

    walker
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_some_and(|ft| ft.is_file()))
        .filter(|entry| is_supported_project_file(entry.path(), allowed_languages.as_ref()))
        .map(|entry| entry.into_path())
        .collect()
}

pub(crate) fn is_excluded_project_dir(
    root: &Path,
    path: &Path,
    settings: Option<&ProjectSettings>,
) -> bool {
    let dir_name = path.file_name().unwrap_or_default().to_string_lossy();
    is_excluded_dir_name(dir_name.as_ref())
        || is_config_excluded_dir(root, path, &configured_excludes(settings))
}

pub(crate) fn is_supported_project_file(
    path: &Path,
    allowed_languages: Option<&Vec<LangId>>,
) -> bool {
    let Some(lang) = detect_language(path) else {
        return false;
    };

    allowed_languages.is_none_or(|langs| langs.contains(&lang))
}

pub(crate) fn is_supported_project_file_with_settings(
    path: &Path,
    settings: Option<&ProjectSettings>,
) -> bool {
    let allowed_languages = configured_languages(settings);
    is_supported_project_file(path, allowed_languages.as_ref())
}

fn configured_languages(settings: Option<&ProjectSettings>) -> Option<Vec<LangId>> {
    settings.and_then(|settings| {
        settings.languages.as_ref().map(|languages| {
            languages
                .iter()
                .flat_map(|language| language_aliases(language))
                .collect()
        })
    })
}

fn language_aliases(language: &str) -> Vec<LangId> {
    match language.trim().to_ascii_lowercase().as_str() {
        "rust" | "rs" => vec![LangId::Rust],
        "python" | "py" => vec![LangId::Python],
        "javascript" | "js" | "jsx" => vec![LangId::JavaScript],
        "typescript" | "ts" => vec![LangId::TypeScript, LangId::Tsx],
        "tsx" => vec![LangId::Tsx],
        _ => vec![],
    }
}

fn configured_excludes(settings: Option<&ProjectSettings>) -> Vec<Vec<String>> {
    settings
        .into_iter()
        .flat_map(|settings| settings.exclude.iter())
        .map(|pattern| {
            pattern
                .split('/')
                .filter(|segment| !segment.is_empty() && *segment != ".")
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        })
        .filter(|pattern| !pattern.is_empty())
        .collect()
}

fn is_config_excluded_dir(root: &Path, path: &Path, patterns: &[Vec<String>]) -> bool {
    if patterns.is_empty() {
        return false;
    }

    let relative = path.strip_prefix(root).unwrap_or(path);
    let components: Vec<String> = relative
        .components()
        .filter_map(|component| component.as_os_str().to_str().map(ToString::to_string))
        .collect();

    patterns.iter().any(|pattern| {
        (pattern.len() == 1 && components.iter().any(|component| component == &pattern[0]))
            || relative.starts_with(PathBuf::from_iter(pattern.iter().map(String::as_str)))
    })
}

// ---------------------------------------------------------------------------
// Utility: line/col → byte offset
// ---------------------------------------------------------------------------

/// Convert a 0-based (line, col) position to a byte offset in source text.
///
/// Handles both `\n` and `\r\n` line endings. Clamps col to line length.
/// Extracted from aft's edit.rs — pure utility, no edit.rs dependency needed.
pub(super) fn line_col_to_byte(source: &str, line: u32, col: u32) -> usize {
    let bytes = source.as_bytes();
    let target_line = line as usize;
    let mut current_line = 0usize;
    let mut line_start = 0usize;

    loop {
        let mut line_end = line_start;
        while line_end < bytes.len() && bytes[line_end] != b'\n' && bytes[line_end] != b'\r' {
            line_end += 1;
        }

        if current_line == target_line {
            return line_start + (col as usize).min(line_end.saturating_sub(line_start));
        }

        if line_end >= bytes.len() {
            return source.len();
        }

        line_start = if bytes[line_end] == b'\r'
            && line_end + 1 < bytes.len()
            && bytes[line_end + 1] == b'\n'
        {
            line_end + 2
        } else {
            line_end + 1
        };
        current_line += 1;
    }
}
