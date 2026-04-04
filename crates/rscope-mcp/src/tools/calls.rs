//! calls tool — forward call tree: what does this function call?

use rscope_core::callgraph::CallGraph;
use rscope_core::error::RscopeError;

use super::resolve_target_file;

/// Execute forward call tree and return JSON.
pub fn execute(
    graph: &mut CallGraph,
    function: &str,
    file: Option<&str>,
    depth: usize,
) -> Result<String, RscopeError> {
    let project_root = graph.project_root().to_path_buf();
    let target_file = resolve_target_file(&project_root, function, file)?;

    let result = graph.forward_tree(&target_file, function, depth)?;
    serde_json::to_string_pretty(&result).map_err(|e| RscopeError::ParseError {
        message: format!("JSON serialization failed: {e}"),
    })
}