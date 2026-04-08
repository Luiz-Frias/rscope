//! calls tool — forward call tree: what does this function call?

use std::path::Path;

use rscope_core::callgraph::{CallGraph, CallTreeNode};
use rscope_core::error::RscopeError;
use rscope_core::filter::NoiseFilter;
use rscope_format::core_text::{self, CallTreeChild};

/// Execute forward call tree on a pre-resolved target file.
pub fn execute(
    graph: &mut CallGraph,
    function: &str,
    target_file: &Path,
    depth: usize,
    noise_filter: &NoiseFilter,
) -> Result<String, RscopeError> {
    let result = graph.forward_tree(target_file, function, depth)?;

    let children: Vec<CallTreeChild> = result
        .children
        .into_iter()
        .filter(|c| !noise_filter.is_noise_callee(&c.name))
        .map(|child| core_to_child(child, noise_filter))
        .collect();

    Ok(core_text::format_call_tree_text(
        &result.name,
        &result.file,
        result.line,
        result.signature.as_deref(),
        &children,
        depth,
    ))
}

fn core_to_child(node: CallTreeNode, noise_filter: &NoiseFilter) -> CallTreeChild {
    CallTreeChild {
        name: node.name,
        file: node.file,
        line: node.line,
        resolved: node.resolved,
        children: node
            .children
            .into_iter()
            .filter(|c| !noise_filter.is_noise_callee(&c.name))
            .map(|child| core_to_child(child, noise_filter))
            .collect(),
    }
}
