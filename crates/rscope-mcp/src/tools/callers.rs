//! callers tool — reverse lookup: who calls this function?

use std::path::Path;

use rscope_core::callgraph::CallGraph;
use rscope_core::error::RscopeError;
use rscope_format::core_text;

/// Execute callers analysis on a pre-resolved target file.
pub fn execute(
    graph: &mut CallGraph,
    function: &str,
    target_file: &Path,
    depth: usize,
) -> Result<String, RscopeError> {
    let result = graph.callers_of(target_file, function, depth)?;

    let callers: Vec<(String, String, u32)> = result
        .callers
        .iter()
        .flat_map(|group| {
            group
                .callers
                .iter()
                .map(|entry| (entry.symbol.clone(), group.file.clone(), entry.line))
        })
        .collect();

    Ok(core_text::format_callers_text(
        &result.symbol,
        &result.file,
        &callers,
        result.total_callers,
        result.scanned_files,
    ))
}
