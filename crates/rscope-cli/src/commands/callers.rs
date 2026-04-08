//! `rscope callers` command handler.
//!
//! Default: flat list of direct call sites via `callers_of`.
//! With `--tree`: hierarchical tree via `trace_to` (entry point → ... → target).

use std::path::Path;

use rscope_core::callgraph::CallGraph;
use rscope_core::context::RscopeConfig;
use rscope_format::convert::{callers_to_display, count_files_in_tree};
use rscope_format::formatter::FormatConfig;
use rscope_format::types::{BlastRadiusResult, Direction, DisplayNode};
use rscope_format::{FormatKind, JsonFormatter, OutputFormatter, TextFormatter};

use crate::cli::Format;

/// Execute the callers command.
pub fn run(
    project_root: &Path,
    project_config: Option<&RscopeConfig>,
    function: &str,
    file: Option<&Path>,
    depth: usize,
    tree: bool,
    format: Format,
    budget: Option<usize>,
) {
    let mut graph = CallGraph::new_with_settings(
        project_root.to_path_buf(),
        project_config.map(|cfg| &cfg.project),
    );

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

    let callers = if tree {
        // Hierarchical: trace_to produces entry_point → ... → target paths
        match graph.trace_to(&target_file, function, depth) {
            Ok(trace) => merge_trace_paths(&trace.paths),
            Err(e) => {
                eprintln!("error: {e}");
                return;
            },
        }
    } else {
        // Flat: direct call sites grouped by file
        match graph.callers_of(&target_file, function, depth) {
            Ok(result) => callers_to_display(&result),
            Err(e) => {
                eprintln!("error: {e}");
                return;
            },
        }
    };

    let signature = graph.build_file(&target_file).ok().and_then(|data| {
        data.symbol_metadata
            .get(function)
            .and_then(|m| m.signature.clone())
    });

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

/// Merge trace paths into a tree with shared-prefix collapsing.
fn merge_trace_paths(paths: &[rscope_core::callgraph::TracePath]) -> Vec<DisplayNode> {
    let mut roots: Vec<DisplayNode> = Vec::new();
    for path in paths {
        if !path.hops.is_empty() {
            insert_path(&mut roots, &path.hops, 0);
        }
    }
    roots
}

fn insert_path(
    nodes: &mut Vec<DisplayNode>,
    hops: &[rscope_core::callgraph::TraceHop],
    idx: usize,
) {
    if idx >= hops.len() {
        return;
    }
    let hop = &hops[idx];

    if let Some(node) = nodes
        .iter_mut()
        .find(|n| n.name == hop.symbol && n.file == hop.file)
    {
        insert_path(&mut node.children, hops, idx + 1);
    } else {
        let mut node = DisplayNode {
            name: hop.symbol.clone(),
            file: hop.file.clone(),
            line: hop.line,
            signature: hop.signature.clone(),
            resolved: true,
            children: vec![],
        };
        insert_path(&mut node.children, hops, idx + 1);
        nodes.push(node);
    }
}
