//! blast_radius tool — the primary rscope operation.

use rscope_core::callgraph::CallGraph;
use rscope_core::error::RscopeError;
use rscope_format::formatter::FormatConfig;
use rscope_format::types::{BlastRadiusResult, Direction};
use rscope_format::{FormatKind, OutputFormatter, TextFormatter};

use super::{core_to_display, count_files_in_tree, filter_noise, resolve_target_file};

/// Execute blast_radius analysis and return AI-optimized text.
pub fn execute(
    graph: &mut CallGraph,
    function: &str,
    file: Option<&str>,
    depth: usize,
    direction: Direction,
) -> Result<String, RscopeError> {
    let project_root = graph.project_root().to_path_buf();
    let target_file = resolve_target_file(&project_root, function, file)?;

    let mut warnings = Vec::new();

    let callees = if direction != Direction::CallersOnly {
        match graph.forward_tree(&target_file, function, depth) {
            Ok(tree) => filter_noise(tree.children.into_iter().map(core_to_display).collect()),
            Err(e) => {
                let msg = format!("forward_tree failed: {e}");
                log::warn!("{}", msg);
                warnings.push(msg);
                vec![]
            }
        }
    } else {
        vec![]
    };

    let signature = graph
        .build_file(&target_file)
        .ok()
        .and_then(|data| data.symbol_metadata.get(function).and_then(|m| m.signature.clone()));

    let callers = if direction != Direction::CalleesOnly {
        match graph.callers_of(&target_file, function, depth) {
            Ok(result) => result
                .callers
                .iter()
                .flat_map(|group| {
                    // Try to get signatures for callers from this file
                    let signature_map = graph
                        .build_file(&group.file)
                        .ok()
                        .map(|data| data.symbol_metadata)
                        .unwrap_or_default();

                    group.callers.iter().map(move |entry| {
                        let signature = signature_map
                            .get(&entry.symbol)
                            .and_then(|m| m.signature.clone());

                        rscope_format::DisplayNode {
                            name: entry.symbol.clone(),
                            file: group.file.clone(),
                            line: entry.line,
                            signature,
                            resolved: true,
                            children: vec![],
                        }
                    })
                })
                .collect(),
            Err(e) => {
                let msg = format!("callers_of failed: {e}");
                log::warn!("{}", msg);
                warnings.push(msg);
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
        warnings,
    };

    let config = FormatConfig {
        kind: FormatKind::Text,
        token_budget: None,
    };

    Ok(TextFormatter.format_blast_radius(&result, &config))
}