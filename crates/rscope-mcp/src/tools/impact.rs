//! impact tool — enriched callers with signatures, entry points, call expressions.

use std::path::Path;

use rscope_core::callgraph::CallGraph;
use rscope_core::error::RscopeError;
use rscope_format::core_text::{self, ImpactCallerInfo};

/// Execute impact analysis on a pre-resolved target file.
pub fn execute(
    graph: &mut CallGraph,
    function: &str,
    target_file: &Path,
    depth: usize,
) -> Result<String, RscopeError> {
    let result = graph.impact(target_file, function, depth)?;

    let callers: Vec<ImpactCallerInfo> = result
        .callers
        .iter()
        .map(|c| ImpactCallerInfo {
            symbol: c.caller_symbol.clone(),
            file: c.caller_file.clone(),
            line: c.line,
            is_entry_point: c.is_entry_point,
            call_expression: c.call_expression.clone(),
        })
        .collect();

    Ok(core_text::format_impact_text(
        &result.symbol,
        &result.file,
        result.signature.as_deref(),
        &result.parameters,
        &callers,
        result.total_affected,
        result.affected_files,
    ))
}
