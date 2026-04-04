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

use std::fs;
use std::path::{Path, PathBuf};

use rscope_core::callgraph::{CallTreeNode, walk_project_files};
use rscope_core::error::RscopeError;
use rscope_core::filter::is_noise_callee;
use rscope_core::parser::lang::detect_language;
use rscope_core::parser::provider::TreeSitterProvider;
use rscope_format::types::DisplayNode;

/// Scan the project to find which file contains a given symbol.
pub fn find_symbol_file(project_root: &Path, symbol: &str) -> Option<PathBuf> {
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

/// Resolve the target file for a function, either from an explicit path or by scanning.
///
/// If a file path is provided, validates that it exists and is inside the project root.
/// If no file path is provided, scans the project to find the symbol.
pub fn resolve_target_file(
    project_root: &Path,
    function: &str,
    file: Option<&str>,
) -> Result<PathBuf, RscopeError> {
    match file {
        Some(f) => {
            let provided_path = Path::new(f);

            // Canonicalize both paths for proper comparison
            let canonical_provided = provided_path.canonicalize().map_err(|_| {
                RscopeError::FileNotFound {
                    path: f.to_string(),
                }
            })?;

            let canonical_root = project_root.canonicalize().map_err(|e| {
                RscopeError::IoError {
                    path: project_root.display().to_string(),
                    message: format!("failed to canonicalize project root: {e}"),
                }
            })?;

            // Check if file exists
            if !fs::metadata(&canonical_provided).is_ok() {
                return Err(RscopeError::FileNotFound {
                    path: f.to_string(),
                });
            }

            // Check if file is inside project root
            if !canonical_provided.starts_with(&canonical_root) {
                return Err(RscopeError::InvalidRequest {
                    message: format!(
                        "file '{}' is outside project root '{}'",
                        f,
                        project_root.display()
                    ),
                });
            }

            Ok(provided_path.to_path_buf())
        }
        None => find_symbol_file(project_root, function).ok_or_else(|| {
            RscopeError::SymbolNotFound {
                name: function.to_string(),
                file: "project-wide scan".to_string(),
            }
        }),
    }
}

/// Convert a core CallTreeNode to a format DisplayNode, filtering noise callees.
///
/// Note: This function filters children but not the root node itself. The root
/// node represents the user's query target, so it's intentionally preserved even
/// if it would normally be considered noise (e.g., test functions, main functions).
/// Top-level noise filtering is handled separately by `filter_noise`.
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

/// Recursively filter noise callees from a DisplayNode tree.
///
/// Removes nodes at all levels where `is_noise_callee` returns true,
/// and recursively processes all children.
pub fn filter_noise(nodes: Vec<DisplayNode>) -> Vec<DisplayNode> {
    nodes
        .into_iter()
        .filter(|n| !is_noise_callee(&n.name))
        .map(|mut n| {
            n.children = filter_noise(n.children);
            n
        })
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