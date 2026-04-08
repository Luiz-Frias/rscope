//! Module landscape builder — walks a directory tree, parses source files,
//! and produces a structural overview with symbol counts and cross-module edges.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::callgraph::{
    is_excluded_project_dir, is_supported_project_file_with_settings, walk_project_files,
    walk_project_files_with_settings,
};
use crate::context::ProjectSettings;
use crate::error::RscopeError;
use crate::imports;
use crate::parser::lang::detect_language;
use crate::parser::provider::TreeSitterProvider;
use crate::symbols::SymbolKind;

/// Entry in the landscape tree (mirrors rscope_format::LandscapeEntry).
#[derive(Debug, Clone)]
pub struct LandscapeNode {
    pub path: String,
    pub is_dir: bool,
    pub pub_functions: usize,
    pub modules: usize,
    pub symbols: Vec<String>,
    pub children: Vec<LandscapeNode>,
}

/// Result of a landscape scan.
#[derive(Debug, Clone)]
pub struct LandscapeScan {
    pub root: String,
    pub total_modules: usize,
    pub total_functions: usize,
    pub entries: Vec<LandscapeNode>,
    pub cross_module_edges: Vec<(String, String, usize)>,
}

/// Build a directory landscape by scanning source files for exported symbols and import relationships.
///
/// Walks the directory tree, parses each source file for symbols,
/// and aggregates counts by directory. Detects cross-module import edges.
pub fn build_landscape(root: &Path, max_depth: usize) -> Result<LandscapeScan, RscopeError> {
    build_landscape_with_settings(root, max_depth, None)
}

/// Build a directory landscape honoring project scan settings.
pub fn build_landscape_with_settings(
    root: &Path,
    max_depth: usize,
    project_settings: Option<&ProjectSettings>,
) -> Result<LandscapeScan, RscopeError> {
    let provider = TreeSitterProvider::new();
    let project_files: Vec<PathBuf> = match project_settings {
        Some(settings) => walk_project_files_with_settings(root, Some(settings)),
        None => walk_project_files(root).collect(),
    };
    let first_party_modules: HashSet<String> = project_files
        .iter()
        .map(|file_path| module_name(root, file_path))
        .filter(|module| !module.is_empty())
        .collect();

    // Collect per-file symbol info
    let mut file_symbols: HashMap<PathBuf, Vec<FileSymbolInfo>> = HashMap::new();
    let mut import_edges: Vec<(String, String)> = Vec::new();

    for file_path in project_files {
        let lang = match detect_language(&file_path) {
            Some(l) => l,
            None => continue,
        };

        // Extract symbols
        if let Ok(symbols) = provider.list_symbols(&file_path) {
            let infos: Vec<FileSymbolInfo> = symbols
                .iter()
                .map(|s| FileSymbolInfo {
                    name: s.name.clone(),
                    kind: s.kind.clone(),
                    exported: s.exported,
                })
                .collect();
            file_symbols.insert(file_path.clone(), infos);
        }

        // Extract import edges for cross-module detection
        if let Ok(tree_and_source) = std::fs::read_to_string(&file_path) {
            let mut parser = tree_sitter::Parser::new();
            let grammar = crate::parser::lang::grammar_for(lang);
            if parser.set_language(&grammar).is_ok()
                && let Some(tree) = parser.parse(&tree_and_source, None)
            {
                let block = imports::parse_imports(&tree_and_source, &tree, lang);
                let from_mod = module_name(root, &file_path);
                for imp in &block.imports {
                    let to_mod = first_segment(&imp.module_path);
                    if !from_mod.is_empty()
                        && !to_mod.is_empty()
                        && to_mod != from_mod
                        && !is_external_edge(&to_mod, &first_party_modules)
                    {
                        import_edges.push((from_mod.clone(), to_mod));
                    }
                }
            }
        }
    }

    // Build directory tree
    let root_str = root.display().to_string();
    let entries = build_tree(root, root, &file_symbols, 0, max_depth, project_settings);

    // Count totals
    let total_functions = count_functions(&entries);
    let total_modules = count_modules(&entries);

    // Aggregate import edges into (from, to, count)
    let mut edge_counts: HashMap<(String, String), usize> = HashMap::new();
    for (from, to) in import_edges {
        *edge_counts.entry((from, to)).or_default() += 1;
    }
    let cross_module_edges: Vec<(String, String, usize)> = edge_counts
        .into_iter()
        .map(|((f, t), c)| (f, t, c))
        .collect();

    Ok(LandscapeScan {
        root: root_str,
        total_modules,
        total_functions,
        entries,
        cross_module_edges,
    })
}

#[derive(Clone)]
struct FileSymbolInfo {
    name: String,
    kind: SymbolKind,
    exported: bool,
}

/// Builds a directory/file landscape for `dir` up to `max_depth`.
///
/// Traverses the directory and returns a vector of `LandscapeNode` entries representing subdirectories and source files. Directory nodes are omitted when empty or when their name is hidden or a known build directory (e.g., `.*/target`, `node_modules`). File nodes are included only when a language is detected; their `pub_functions` reflects exported functions/methods and displayed `symbols` are capped at 5.
///
fn build_tree(
    project_root: &Path,
    dir: &Path,
    file_symbols: &HashMap<PathBuf, Vec<FileSymbolInfo>>,
    current_depth: usize,
    max_depth: usize,
    project_settings: Option<&ProjectSettings>,
) -> Vec<LandscapeNode> {
    if current_depth >= max_depth {
        return vec![];
    }

    let mut entries: Vec<LandscapeNode> = Vec::new();
    let mut dir_entries: Vec<std::fs::DirEntry> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok()).collect(),
        Err(_) => return vec![],
    };
    dir_entries.sort_by_key(|e| e.file_name());

    for entry in dir_entries {
        let path = entry.path();
        let name = path
            .strip_prefix(project_root)
            .unwrap_or(&path)
            .display()
            .to_string();

        if path.is_dir() {
            if is_excluded_project_dir(project_root, &path, project_settings) {
                continue;
            }

            let dir_name = path.file_name().unwrap_or_default().to_string_lossy();

            // Don't burn depth on well-known passthrough dirs like `src/`.
            // A Rust workspace `crates/foo/src/*.rs` would otherwise need
            // depth=4 just to see files.
            let depth_cost = if dir_name == "src" || dir_name == "lib" {
                0
            } else {
                1
            };

            let children = build_tree(
                project_root,
                &path,
                file_symbols,
                current_depth + depth_cost,
                max_depth,
                project_settings,
            );
            if children.is_empty() {
                continue; // Skip empty dirs
            }

            let pub_fns = count_functions(&children);
            let mods = count_modules(&children);

            entries.push(LandscapeNode {
                path: name,
                is_dir: true,
                pub_functions: pub_fns,
                modules: mods,
                symbols: vec![],
                children,
            });
        } else if is_supported_project_file_with_settings(&path, project_settings) {
            let syms = file_symbols.get(&path).cloned().unwrap_or_default();
            let pub_fns = syms
                .iter()
                .filter(|s| {
                    s.exported && matches!(s.kind, SymbolKind::Function | SymbolKind::Method)
                })
                .count();
            let symbol_names: Vec<String> = syms
                .iter()
                .filter(|s| {
                    matches!(
                        s.kind,
                        SymbolKind::Function | SymbolKind::Method | SymbolKind::Struct | SymbolKind::Enum
                    )
                })
                .take(5) // Cap at 5 to keep output compact
                .map(|s| s.name.clone())
                .collect();

            entries.push(LandscapeNode {
                path: name,
                is_dir: false,
                pub_functions: pub_fns,
                modules: 0,
                symbols: symbol_names,
                children: vec![],
            });
        }
    }

    entries
}

/// Returns the top-level module directory name for `file` relative to `root`.
///
/// If `file` has no parent or is not located under `root`, returns an empty string.
///
fn module_name(root: &Path, file: &Path) -> String {
    file.parent()
        .and_then(|p| p.strip_prefix(root).ok())
        .and_then(|p| p.components().next())
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Extracts the first segment from an import path using common separators (`::`, `/`, `.`).
///
/// Returns the first non-empty segment encountered, or the original string if no separator is present.
///
fn first_segment(import_path: &str) -> String {
    import_path
        .split("::")
        .next()
        .unwrap_or(import_path)
        .split('/')
        .next()
        .unwrap_or(import_path)
        .split('.')
        .next()
        .unwrap_or(import_path)
        .to_string()
}

/// Returns true if an edge target is external (stdlib, common crates, Rust keywords).
/// These are filtered from cross-module edges since they're not intra-project dependencies.
fn is_external_edge(module_name: &str, first_party_modules: &HashSet<String>) -> bool {
    if first_party_modules.contains(module_name) {
        return false;
    }

    matches!(
        module_name,
        // Rust stdlib
        "std" | "core" | "alloc"
        // Rust module keywords
        | "crate" | "self" | "super"
        // Common external crates
        | "serde" | "serde_json" | "serde_yaml" | "toml"
        | "tokio" | "async_trait" | "futures"
        | "clap" | "log" | "env_logger" | "tracing"
        | "thiserror" | "anyhow"
        | "chrono" | "uuid" | "rand" | "regex"
        | "reqwest" | "hyper" | "axum" | "tower"
        | "sqlx" | "diesel"
        // Python stdlib (common)
        | "os" | "sys" | "json" | "re" | "math" | "time" | "datetime"
        | "pathlib" | "subprocess" | "typing" | "collections" | "functools"
        | "hashlib" | "sqlite3" | "csv" | "gzip" | "shutil" | "tempfile"
        | "argparse" | "dataclasses" | "statistics" | "mmap" | "io"
        | "matplotlib" | "numpy" | "pandas"
        // TS/JS
        | "react" | "next" | "express" | "node" | "fs" | "path" | "http"
    )
}

/// Count the total number of public functions contained in the given landscape entries and their descendants.
///
fn count_functions(entries: &[LandscapeNode]) -> usize {
    entries
        .iter()
        .map(|e| {
            if e.is_dir {
                count_functions(&e.children)
            } else {
                e.pub_functions
            }
        })
        .sum()
}

/// Counts directory nodes in a landscape tree recursively, treating each directory as one module.
///
/// Returns the total number of modules (directory nodes) present in `entries`, including nested directories.
///
fn count_modules(entries: &[LandscapeNode]) -> usize {
    entries
        .iter()
        .map(|e| {
            if e.is_dir {
                1 + count_modules(&e.children)
            } else {
                0
            }
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::{LandscapeNode, build_landscape, build_landscape_with_settings};
    use crate::context::ProjectSettings;

    fn find_entry<'a>(entries: &'a [LandscapeNode], path: &str) -> Option<&'a LandscapeNode> {
        entries.iter().find_map(|entry| {
            if entry.path == path {
                Some(entry)
            } else {
                find_entry(&entry.children, path)
            }
        })
    }

    fn collect_paths(entries: &[LandscapeNode], out: &mut Vec<String>) {
        for entry in entries {
            out.push(entry.path.clone());
            collect_paths(&entry.children, out);
        }
    }

    #[test]
    fn directory_module_counts_only_nested_directories() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("src/nested/deeper")).unwrap();
        fs::write(dir.path().join("src/lib.rs"), "pub fn top() {}\n").unwrap();
        fs::write(dir.path().join("src/utils.rs"), "pub fn util() {}\n").unwrap();
        fs::write(dir.path().join("src/nested/mod.rs"), "pub fn nested() {}\n").unwrap();
        fs::write(
            dir.path().join("src/nested/deeper/mod.rs"),
            "pub fn deeper() {}\n",
        )
        .unwrap();

        let scan = build_landscape(dir.path(), 10).unwrap();
        let src = find_entry(&scan.entries, "src").unwrap();

        assert_eq!(src.modules, 2);
        assert_eq!(scan.total_modules, 3);
    }

    #[test]
    fn tree_builder_skips_excluded_directories() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("app")).unwrap();
        fs::create_dir_all(dir.path().join("venv/lib/site-packages")).unwrap();
        fs::write(
            dir.path().join("app/main.py"),
            "def main():\n    return 1\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("venv/lib/site-packages/pkg.py"),
            "def vendored():\n    return 1\n",
        )
        .unwrap();

        let scan = build_landscape(dir.path(), 10).unwrap();
        let mut paths = Vec::new();
        collect_paths(&scan.entries, &mut paths);

        assert!(paths.iter().all(|path| !path.contains("venv")));
    }

    #[test]
    fn root_level_sources_do_not_create_empty_module_edges() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("app")).unwrap();
        fs::create_dir_all(dir.path().join("pkg")).unwrap();
        fs::write(dir.path().join("main.py"), "import pkg.util\n").unwrap();
        fs::write(dir.path().join("app/main.py"), "import pkg.util\n").unwrap();
        fs::write(
            dir.path().join("pkg/util.py"),
            "def util():\n    return 1\n",
        )
        .unwrap();

        let scan = build_landscape(dir.path(), 10).unwrap();

        assert!(
            scan.cross_module_edges
                .iter()
                .all(|(from, _, _)| !from.is_empty())
        );
        assert!(
            scan.cross_module_edges
                .iter()
                .any(|(from, to, count)| from == "app" && to == "pkg" && *count == 1)
        );
    }

    #[test]
    fn preserves_first_party_edges_for_stdlib_like_module_names() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("app")).unwrap();
        fs::create_dir_all(dir.path().join("json")).unwrap();
        fs::write(
            dir.path().join("app/main.py"),
            "import json.util\nimport os.path\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("json/util.py"),
            "def helper():\n    return 1\n",
        )
        .unwrap();

        let scan = build_landscape(dir.path(), 10).unwrap();

        assert!(
            scan.cross_module_edges
                .iter()
                .any(|(from, to, count)| from == "app" && to == "json" && *count == 1),
            "expected internal json edge, got {:?}",
            scan.cross_module_edges
        );
        assert!(
            scan.cross_module_edges
                .iter()
                .all(|(from, to, _)| !(from == "app" && to == "os")),
            "expected stdlib os edge to stay filtered, got {:?}",
            scan.cross_module_edges
        );
    }

    #[test]
    fn build_landscape_honors_language_and_exclude_settings() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("app")).unwrap();
        fs::create_dir_all(dir.path().join("vendor")).unwrap();
        fs::write(dir.path().join("app/main.rs"), "pub fn main() {}\n").unwrap();
        fs::write(
            dir.path().join("app/helper.py"),
            "def helper():\n    return 1\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("vendor/ignored.rs"),
            "pub fn ignored() {}\n",
        )
        .unwrap();

        let settings = ProjectSettings {
            languages: Some(vec!["rust".to_string()]),
            exclude: vec!["vendor".to_string()],
        };

        let scan = build_landscape_with_settings(dir.path(), 10, Some(&settings)).unwrap();
        let mut paths = Vec::new();
        collect_paths(&scan.entries, &mut paths);

        assert!(paths.iter().any(|path| path.ends_with("app/main.rs")));
        assert!(paths.iter().all(|path| !path.contains("helper.py")));
        assert!(paths.iter().all(|path| !path.contains("vendor")));
    }
}
