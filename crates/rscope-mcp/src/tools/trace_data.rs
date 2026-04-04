//! trace_data tool — data flow tracking through assignments and function calls.

use std::path::Path;

use rscope_core::callgraph::CallGraph;
use rscope_core::error::RscopeError;
use rscope_format::core_text::{self, DataFlowHopInfo};

/// Execute data flow tracing on a pre-resolved target file.
pub fn execute(
    graph: &mut CallGraph,
    function: &str,
    expression: &str,
    target_file: &Path,
    depth: usize,
) -> Result<String, RscopeError> {
    let result = graph.trace_data(target_file, function, expression, depth)?;

    let hops: Vec<DataFlowHopInfo> = result
        .hops
        .iter()
        .map(|h| DataFlowHopInfo {
            file: h.file.clone(),
            symbol: h.symbol.clone(),
            variable: h.variable.clone(),
            line: h.line,
            kind: h.flow_type.clone(),
            approximate: h.approximate,
        })
        .collect();

    Ok(core_text::format_trace_data_text(
        &result.expression,
        &result.origin_file,
        &result.origin_symbol,
        &hops,
        result.depth_limited,
    ))
}
