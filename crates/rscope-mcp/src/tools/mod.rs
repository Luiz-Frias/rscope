//! Tool execution functions — one per rscope operation.
//!
//! Each module exposes an `execute` function that takes `&mut CallGraph`
//! and returns a formatted string result.

pub mod blast_radius;
pub mod callers;
pub mod calls;
pub mod impact;
pub mod map;
pub mod trace_data;

use std::path::{Path, PathBuf};

use rscope_core::callgraph::{CallTreeNode, walk_project_files};
use rscope_core::filter::is_noise_callee;
use rscope_core::parser::lang::detect_language;
use rscope_core::parser::provider::TreeSitterProvider;
use rscope_format::types::DisplayNode;

/// Resolve a target file for a symbol query.
///
/// If `file` is provided, returns it directly. Otherwise scans the project
/// to find which file contains the symbol.
///
/// **This is intentionally separate from `with_graph`** — file resolution
/// does expensive I/O (walking + parsing every file) and must NOT hold the
/// CallGraph mutex. Call this *before* `with_graph`.
pub fn resolve_target_file(
    project_root: &Path,
    function: &str,
    file: Option<&str>,
) -> Result<PathBuf, rscope_core::error::RscopeError> {
    match file {
        Some(f) => {
            let p = Path::new(f).to_path_buf();
            if p.exists() {
                Ok(p)
            } else {
                Err(rscope_core::error::RscopeError::FileNotFound {
                    path: f.to_string(),
                })
            }
        }
        None => find_symbol_file(project_root, function).ok_or_else(|| {
            rscope_core::error::RscopeError::SymbolNotFound {
                name: function.to_string(),
                file: "project-wide scan".to_string(),
            }
        }),
    }
}

/// Scan the project to find which file contains a given symbol.
fn find_symbol_file(project_root: &Path, symbol: &str) -> Option<PathBuf> {
    let provider = TreeSitterProvider::new();

    for file in walk_project_files(project_root) {
        if detect_language(&file).is_none() {
            continue;
        }
        if let Ok(symbols) = provider.list_symbols(&file) {
            if symbols.iter().any(|s| s.name == symbol) {
                return Some(file);
            }
        }
    }
    None
}

/// Convert a core CallTreeNode to a format DisplayNode, filtering noise callees.
pub fn core_to_display(node: CallTreeNode) -> DisplayNode {
    DisplayNode {
        name: node.name,
        file: node.file,
        line: node.line,
        signature: node.signature,
        resolved: node.resolved,
        children: node
            .children
            .into_iter()
            .filter(|child| !is_noise_callee(&child.name))
            .map(core_to_display)
            .collect(),
    }
}

/// Filter top-level noise callees from a DisplayNode list.
pub fn filter_noise(nodes: Vec<DisplayNode>) -> Vec<DisplayNode> {
    nodes
        .into_iter()
        .filter(|n| !is_noise_callee(&n.name))
        .collect()
}

/// Recursively count unique files in a display tree.
pub fn count_files_in_tree(
    nodes: &[DisplayNode],
    files: &mut std::collections::HashSet<String>,
) {
    for node in nodes {
        files.insert(node.file.clone());
        count_files_in_tree(&node.children, files);
    }
}