//! impact tool — enriched callers with signatures, entry points, call expressions.

use rscope_core::callgraph::CallGraph;
use rscope_core::error::RscopeError;

use super::resolve_target_file;

/// Execute impact analysis and return JSON.
pub fn execute(
    graph: &mut CallGraph,
    function: &str,
    file: Option<&str>,
    depth: usize,
) -> Result<String, RscopeError> {
    let project_root = graph.project_root().to_path_buf();
    let target_file = resolve_target_file(&project_root, function, file)?;

    let result = graph.impact(&target_file, function, depth)?;
    serde_json::to_string_pretty(&result).map_err(|e| RscopeError::ParseError {
        message: format!("JSON serialization failed: {e}"),
    })
}