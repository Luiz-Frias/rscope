//! Conversion utilities: rscope-core types → rscope-format display types.
//!
//! These bridge the core engine's output (CallTreeNode, CallersResult)
//! to the format layer's display types (DisplayNode). Shared by both
//! the CLI and MCP server to avoid duplication.

use std::collections::HashSet;

use rscope_core::callgraph::{CallTreeNode, CallersResult};
use rscope_core::filter::NoiseFilter;

use crate::types::DisplayNode;

/// Convert a core CallTreeNode to a format DisplayNode, filtering noise callees.
///
/// Recursively filters stdlib receiver methods (`.len()`, `.iter()`, etc.)
/// from the callee tree at every depth level.
pub fn core_to_display(node: CallTreeNode) -> DisplayNode {
    core_to_display_with_noise_filter(node, &NoiseFilter::default())
}

/// Convert a core CallTreeNode using a caller-provided noise filter.
pub fn core_to_display_with_noise_filter(
    node: CallTreeNode,
    noise_filter: &NoiseFilter,
) -> DisplayNode {
    DisplayNode {
        name: node.name,
        file: node.file,
        line: node.line,
        signature: node.signature,
        resolved: node.resolved,
        children: node
            .children
            .into_iter()
            .filter(|child| !noise_filter.is_noise_callee(&child.name))
            .map(|child| core_to_display_with_noise_filter(child, noise_filter))
            .collect(),
    }
}

/// Filter top-level noise callees from a DisplayNode list.
pub fn filter_noise(nodes: Vec<DisplayNode>) -> Vec<DisplayNode> {
    filter_noise_with(nodes, &NoiseFilter::default())
}

/// Filter top-level noise callees using a caller-provided noise filter.
pub fn filter_noise_with(nodes: Vec<DisplayNode>, noise_filter: &NoiseFilter) -> Vec<DisplayNode> {
    nodes
        .into_iter()
        .filter(|n| !noise_filter.is_noise_callee(&n.name))
        .collect()
}

/// Convert a CallersResult into a flat list of DisplayNodes.
pub fn callers_to_display(result: &CallersResult) -> Vec<DisplayNode> {
    result
        .callers
        .iter()
        .flat_map(|group| {
            group.callers.iter().map(|entry| DisplayNode {
                name: entry.symbol.clone(),
                file: group.file.clone(),
                line: entry.line,
                signature: None,
                resolved: true,
                children: vec![],
            })
        })
        .collect()
}

/// Recursively count unique files in a display tree.
pub fn count_files_in_tree(nodes: &[DisplayNode], files: &mut HashSet<String>) {
    for node in nodes {
        files.insert(node.file.clone());
        count_files_in_tree(&node.children, files);
    }
}
