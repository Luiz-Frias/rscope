//! trace_data tool — data flow tracking through assignments and function calls.

use std::path::Path;

use rscope_core::callgraph::CallGraph;
use rscope_core::error::RscopeError;

use super::find_symbol_file;

/// Execute data flow tracing and return JSON.
pub fn execute(
    graph: &mut CallGraph,
    function: &str,
    expression: &str,
    file: Option<&str>,
    depth: usize,
) -> Result<String, RscopeError> {
    let project_root = graph.project_root().to_path_buf();

    let target_file = match file {
        Some(f) => Path::new(f).to_path_buf(),
        None => find_symbol_file(&project_root, function).ok_or_else(|| {
            RscopeError::SymbolNotFound {
                name: function.to_string(),
                file: "project-wide scan".to_string(),
            }
        })?,
    };

    let result = graph.trace_data(&target_file, function, expression, depth)?;
    serde_json::to_string_pretty(&result).map_err(|e| RscopeError::ParseError {
        message: format!("JSON serialization failed: {e}"),
    })
}
