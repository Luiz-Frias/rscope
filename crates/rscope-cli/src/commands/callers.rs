//! `rscope callers` command handler.

use std::path::Path;

use rscope_core::callgraph::CallGraph;
use rscope_format::convert::{callers_to_display, count_files_in_tree};
use rscope_format::formatter::FormatConfig;
use rscope_format::types::{BlastRadiusResult, Direction};
use rscope_format::{FormatKind, JsonFormatter, OutputFormatter, TextFormatter};

use crate::cli::Format;

/// Execute the callers command.
pub fn run(
    project_root: &Path,
    function: &str,
    file: Option<&Path>,
    depth: usize,
    format: Format,
    budget: Option<usize>,
) {
    let mut graph = CallGraph::new(project_root.to_path_buf());

    let target_file = match file {
        Some(f) => f.to_path_buf(),
        None => match graph.find_symbol_file(function) {
            Some(f) => f,
            None => {
                eprintln!("error: symbol '{function}' not found in project");
                eprintln!("  hint: use --file to specify the source file");
                return;
            }
        },
    };

    let callers = match graph.callers_of(&target_file, function, depth) {
        Ok(result) => callers_to_display(&result),
        Err(e) => {
            eprintln!("error: {e}");
            return;
        }
    };

    let signature = graph
        .build_file(&target_file)
        .ok()
        .and_then(|data| data.symbol_metadata.get(function).and_then(|m| m.signature.clone()));

    let mut files_set = std::collections::HashSet::new();
    files_set.insert(target_file.display().to_string());
    count_files_in_tree(&callers, &mut files_set);

    let result = BlastRadiusResult {
        function_name: function.to_string(),
        file_path: Some(target_file.display().to_string()),
        depth,
        direction: Direction::CallersOnly,
        signature,
        callers,
        callees: vec![],
        touched_types: vec![],
        files_touched: files_set.len(),
    };

    let config = FormatConfig {
        kind: match format {
            Format::Text => FormatKind::Text,
            Format::Json => FormatKind::Json,
        },
        token_budget: budget,
    };

    let output = match format {
        Format::Text => TextFormatter.format_blast_radius(&result, &config),
        Format::Json => JsonFormatter.format_blast_radius(&result, &config),
    };

    print!("{output}");
}
