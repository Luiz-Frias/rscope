//! Module landscape builder — walks a directory tree, parses source files,
//! and produces a structural overview with symbol counts and cross-module edges.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::callgraph::{is_excluded_dir_name, walk_project_files};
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
    let provider = TreeSitterProvider::new();

    // Collect per-file symbol info
    let mut file_symbols: HashMap<PathBuf, Vec<FileSymbolInfo>> = HashMap::new();
    let mut import_edges: Vec<(String, String)> = Vec::new();

    for file_path in walk_project_files(root) {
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
                        && !is_external_edge(&to_mod)
                    {
                        import_edges.push((from_mod.clone(), to_mod));
                    }
                }
            }
        }
    }

    // Build directory tree
    let root_str = root.display().to_string();
    let entries = build_tree(root, root, &file_symbols, 0, max_depth);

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
            let dir_name = path.file_name().unwrap_or_default().to_string_lossy();
            // Skip hidden/build dirs
            if is_excluded_dir_name(dir_name.as_ref()) {
                continue;
            }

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
        } else if detect_language(&path).is_some() {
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
fn is_external_edge(module_name: &str) -> bool {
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

    use super::{LandscapeNode, build_landscape};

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

    /// Python stdlib imports (os, sys, json, etc.) must NOT appear as cross-module
    /// edges since they are external to the project.
    #[test]
    fn python_stdlib_imports_not_in_edges() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("app")).unwrap();

        // app/util.py imports python stdlib modules and one intra-project module
        fs::write(
            dir.path().join("app/util.py"),
            "import os\nimport sys\nimport json\n",
        )
        .unwrap();

        let scan = build_landscape(dir.path(), 10).unwrap();

        // None of the stdlib imports should appear as edges
        for (_, to, _) in &scan.cross_module_edges {
            assert!(
                !matches!(to.as_str(), "os" | "sys" | "json"),
                "stdlib import '{to}' should be filtered from cross-module edges"
            );
        }
    }

    /// Rust stdlib / crate keyword imports must NOT appear as cross-module edges.
    #[test]
    fn rust_stdlib_and_crate_keywords_not_in_edges() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("src")).unwrap();

        fs::write(
            dir.path().join("src/lib.rs"),
            "use std::collections::HashMap;\nuse core::fmt;\n",
        )
        .unwrap();

        let scan = build_landscape(dir.path(), 10).unwrap();

        for (_, to, _) in &scan.cross_module_edges {
            assert!(
                !matches!(to.as_str(), "std" | "core" | "alloc" | "crate" | "self" | "super"),
                "Rust keyword/stdlib import '{to}' should be filtered from cross-module edges"
            );
        }
    }

    /// Common external Rust crates (serde, tokio, clap, etc.) must not appear as edges.
    #[test]
    fn common_external_crates_not_in_edges() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("src")).unwrap();

        fs::write(
            dir.path().join("src/main.rs"),
            "use serde::Deserialize;\nuse tokio::runtime::Runtime;\nuse clap::Parser;\n",
        )
        .unwrap();

        let scan = build_landscape(dir.path(), 10).unwrap();

        for (_, to, _) in &scan.cross_module_edges {
            assert!(
                !matches!(to.as_str(), "serde" | "tokio" | "clap"),
                "External crate import '{to}' should be filtered from cross-module edges"
            );
        }
    }

    /// TS/JS framework imports (react, express, fs, etc.) must not appear as edges.
    #[test]
    fn ts_js_external_imports_not_in_edges() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("src")).unwrap();

        fs::write(
            dir.path().join("src/index.ts"),
            "import React from 'react';\nimport express from 'express';\nimport fs from 'fs';\n",
        )
        .unwrap();

        let scan = build_landscape(dir.path(), 10).unwrap();

        for (_, to, _) in &scan.cross_module_edges {
            assert!(
                !matches!(to.as_str(), "react" | "express" | "fs" | "path" | "http"),
                "TS/JS external import '{to}' should be filtered from cross-module edges"
            );
        }
    }

    /// Intra-project imports between two modules should still appear as edges.
    #[test]
    fn intra_project_edges_are_preserved() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("api")).unwrap();
        fs::create_dir_all(dir.path().join("core")).unwrap();

        fs::write(
            dir.path().join("api/handler.py"),
            "from core import process\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("core/__init__.py"),
            "def process():\n    return 1\n",
        )
        .unwrap();

        let scan = build_landscape(dir.path(), 10).unwrap();

        let has_edge = scan
            .cross_module_edges
            .iter()
            .any(|(from, to, _)| from == "api" && to == "core");
        assert!(
            has_edge,
            "intra-project edge api→core should be in cross_module_edges"
        );
    }
}