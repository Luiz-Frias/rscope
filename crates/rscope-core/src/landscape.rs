//! Module landscape builder — walks a directory tree, parses source files,
//! and produces a structural overview with symbol counts and cross-module edges.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::callgraph::walk_project_files;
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

/// Build a landscape scan for a directory.
///
/// Walks the directory tree, parses each source file for symbols,
/// and aggregates counts by directory. Detects cross-module import edges.
pub fn build_landscape(
    root: &Path,
    max_depth: usize,
) -> Result<LandscapeScan, RscopeError> {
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
            if parser.set_language(&grammar).is_ok() {
                if let Some(tree) = parser.parse(&tree_and_source, None) {
                    let block = imports::parse_imports(&tree_and_source, &tree, lang);
                    let from_mod = module_name(root, &file_path);
                    for imp in &block.imports {
                        let to_mod = first_segment(&imp.module_path);
                        if !to_mod.is_empty() && to_mod != from_mod {
                            import_edges.push((from_mod.clone(), to_mod));
                        }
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

/// Build the tree recursively from a directory.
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
            if dir_name.starts_with('.') || dir_name == "target" || dir_name == "node_modules" {
                continue;
            }

            let children = build_tree(project_root, &path, file_symbols, current_depth + 1, max_depth);
            if children.is_empty() {
                continue; // Skip empty dirs
            }

            let pub_fns = count_functions(&children);
            let mods = children.iter().filter(|c| c.is_dir).count()
                + children.iter().filter(|c| !c.is_dir).count();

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
                    s.exported
                        && matches!(s.kind, SymbolKind::Function | SymbolKind::Method)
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

            let file_name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();

            entries.push(LandscapeNode {
                path: file_name,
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

/// Extract a module name from a file path (relative to project root).
fn module_name(root: &Path, file: &Path) -> String {
    file.parent()
        .and_then(|p| p.strip_prefix(root).ok())
        .and_then(|p| p.components().next())
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Get the first path segment of an import path.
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

fn count_functions(entries: &[LandscapeNode]) -> usize {
    entries.iter().map(|e| {
        if e.is_dir {
            count_functions(&e.children)
        } else {
            e.pub_functions
        }
    }).sum()
}

fn count_modules(entries: &[LandscapeNode]) -> usize {
    entries.iter().map(|e| {
        if e.is_dir {
            1 + count_modules(&e.children)
        } else {
            0
        }
    }).sum()
}
