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

use rscope_core::callgraph::CallTreeNode;
use rscope_core::filter::is_noise_callee;
use rscope_format::types::DisplayNode;

/// Resolve a target file for a symbol query using the CallGraph's cache.
///
/// If `file` is provided, returns it directly. Otherwise uses
/// `graph.find_symbol_file()` which leverages cached FileCallData
/// from previous operations — near-free after the first project scan.
pub fn resolve_target_file(
    graph: &mut rscope_core::callgraph::CallGraph,
    function: &str,
    file: Option<&str>,
) -> Result<PathBuf, rscope_core::error::RscopeError> {
    match file {
        Some(f) => Ok(Path::new(f).to_path_buf()),
        None => graph.find_symbol_file(function).ok_or_else(|| {
            rscope_core::error::RscopeError::SymbolNotFound {
                name: function.to_string(),
                file: "project-wide scan".to_string(),
            }
        }),
    }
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
