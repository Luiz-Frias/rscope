//! `rscope blast-radius` command handler.

use std::path::Path;

use rscope_core::callgraph::CallGraph;
use rscope_core::context::RscopeConfig;
use rscope_core::filter::NoiseFilter;

use rscope_format::convert::{
    callers_to_display, core_to_display_with_noise_filter, count_files_in_tree, filter_noise_with,
};
use rscope_format::formatter::FormatConfig;
use rscope_format::types::{BlastRadiusResult, Direction};
use rscope_format::{FormatKind, JsonFormatter, OutputFormatter, TextFormatter};

use crate::cli::{DirectionArg, Format};

/// Execute the blast-radius command.
pub fn run(
    project_root: &Path,
    project_config: Option<&RscopeConfig>,
    function: &str,
    file: Option<&Path>,
    depth: usize,
    direction: DirectionArg,
    format: Format,
    budget: Option<usize>,
) {
    let direction_fmt = match direction {
        DirectionArg::Both => Direction::Both,
        DirectionArg::Callers => Direction::CallersOnly,
        DirectionArg::Callees => Direction::CalleesOnly,
    };

    let mut graph = CallGraph::new_with_settings(
        project_root.to_path_buf(),
        project_config.map(|cfg| &cfg.project),
    );
    let noise_filter = NoiseFilter::from_config(project_config);

    // Resolve the target file — uses graph's cached symbol data
    let target_file = match file {
        Some(f) => f.to_path_buf(),
        None => match graph.find_symbol_file(function) {
            Some(f) => f,
            None => {
                eprintln!("error: symbol '{function}' not found in project");
                eprintln!("  hint: use --file to specify the source file");
                return;
            },
        },
    };

    // Build callees (forward tree), filtering stdlib noise
    let callees = if direction_fmt != Direction::CallersOnly {
        match graph.forward_tree(&target_file, function, depth) {
            Ok(tree) => filter_noise_with(
                tree.children
                    .into_iter()
                    .map(|child| core_to_display_with_noise_filter(child, &noise_filter))
                    .collect(),
                &noise_filter,
            ),
            Err(e) => {
                log::warn!("forward_tree failed: {e}");
                vec![]
            },
        }
    } else {
        vec![]
    };

    // Get the signature
    let signature = graph.build_file(&target_file).ok().and_then(|data| {
        data.symbol_metadata
            .get(function)
            .and_then(|m| m.signature.clone())
    });

    // Build callers (reverse)
    let callers = if direction_fmt != Direction::CalleesOnly {
        match graph.callers_of(&target_file, function, depth) {
            Ok(result) => callers_to_display(&result),
            Err(e) => {
                log::warn!("callers_of failed: {e}");
                vec![]
            },
        }
    } else {
        vec![]
    };

    // Count unique files touched
    let mut files_set = std::collections::HashSet::new();
    count_files_in_tree(&callees, &mut files_set);
    count_files_in_tree(&callers, &mut files_set);
    if let Some(fp) = file {
        files_set.insert(fp.display().to_string());
    }

    let result = BlastRadiusResult {
        function_name: function.to_string(),
        file_path: Some(target_file.display().to_string()),
        depth,
        direction: direction_fmt,
        signature,
        callers,
        callees,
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
