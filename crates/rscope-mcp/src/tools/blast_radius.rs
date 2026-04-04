//! blast_radius tool — the primary rscope operation.

use std::path::Path;

use rscope_core::callgraph::CallGraph;
use rscope_core::error::RscopeError;
use rscope_format::formatter::FormatConfig;
use rscope_format::types::{BlastRadiusResult, Direction};
use rscope_format::{FormatKind, OutputFormatter, TextFormatter};

use super::{core_to_display, count_files_in_tree, filter_noise};

/// Execute blast_radius analysis on a pre-resolved target file.
///
/// The caller must resolve `target_file` *outside* the CallGraph mutex
/// via `tools::resolve_target_file()`.
pub fn execute(
    graph: &mut CallGraph,
    function: &str,
    target_file: &Path,
    depth: usize,
    direction: Direction,
) -> Result<String, RscopeError> {
    let callees = if direction != Direction::CallersOnly {
        match graph.forward_tree(target_file, function, depth) {
            Ok(tree) => filter_noise(tree.children.into_iter().map(core_to_display).collect()),
            Err(e) => {
                log::warn!("forward_tree: {e}");
                vec![]
            }
        }
    } else {
        vec![]
    };

    let signature = graph
        .build_file(target_file)
        .ok()
        .and_then(|data| data.symbol_metadata.get(function).and_then(|m| m.signature.clone()));

    let callers = if direction != Direction::CalleesOnly {
        match graph.callers_of(target_file, function, depth) {
            Ok(result) => result
                .callers
                .iter()
                .flat_map(|group| {
                    group.callers.iter().map(|entry| rscope_format::DisplayNode {
                        name: entry.symbol.clone(),
                        file: group.file.clone(),
                        line: entry.line,
                        signature: None,
                        resolved: true,
                        children: vec![],
                    })
                })
                .collect(),
            Err(e) => {
                log::warn!("callers_of: {e}");
                vec![]
            }
        }
    } else {
        vec![]
    };

    let mut files_set = std::collections::HashSet::new();
    count_files_in_tree(&callees, &mut files_set);
    count_files_in_tree(&callers, &mut files_set);

    let result = BlastRadiusResult {
        function_name: function.to_string(),
        file_path: Some(target_file.display().to_string()),
        depth,
        direction,
        signature,
        callers,
        callees,
        touched_types: vec![],
        files_touched: files_set.len(),
    };

    let config = FormatConfig {
        kind: FormatKind::Text,
        token_budget: None,
    };

    Ok(TextFormatter.format_blast_radius(&result, &config))
}
