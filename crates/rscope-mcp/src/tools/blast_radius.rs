//! blast_radius tool — the primary rscope operation.

use std::path::Path;

use rscope_core::callgraph::CallGraph;
use rscope_core::error::RscopeError;
use rscope_core::filter::NoiseFilter;
use rscope_format::convert::{
    callers_to_display, core_to_display_with_noise_filter, count_files_in_tree, filter_noise_with,
};
use rscope_format::formatter::FormatConfig;
use rscope_format::types::{BlastRadiusResult, Direction};
use rscope_format::{FormatKind, OutputFormatter, TextFormatter};

/// Execute blast_radius analysis on a pre-resolved target file.
pub fn execute(
    graph: &mut CallGraph,
    function: &str,
    target_file: &Path,
    depth: usize,
    direction: Direction,
    noise_filter: &NoiseFilter,
) -> Result<String, RscopeError> {
    let callees = if direction != Direction::CallersOnly {
        match graph.forward_tree(target_file, function, depth) {
            Ok(tree) => filter_noise_with(
                tree.children
                    .into_iter()
                    .map(|child| core_to_display_with_noise_filter(child, noise_filter))
                    .collect(),
                noise_filter,
            ),
            Err(e) => {
                log::warn!("forward_tree: {e}");
                vec![]
            },
        }
    } else {
        vec![]
    };

    let signature = graph.build_file(target_file).ok().and_then(|data| {
        data.symbol_metadata
            .get(function)
            .and_then(|m| m.signature.clone())
    });

    let callers = if direction != Direction::CalleesOnly {
        match graph.callers_of(target_file, function, depth) {
            Ok(result) => callers_to_display(&result),
            Err(e) => {
                log::warn!("callers_of: {e}");
                vec![]
            },
        }
    } else {
        vec![]
    };

    let mut files_set = std::collections::HashSet::new();
    files_set.insert(target_file.display().to_string());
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
