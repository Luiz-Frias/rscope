//! `rscope callers` command handler.
//!
//! Uses `trace_to` to produce a hierarchical caller tree (entry point → ... → target)
//! rather than a flat list of call sites.

use std::path::Path;

use rscope_core::callgraph::CallGraph;
use rscope_format::formatter::FormatConfig;
use rscope_format::types::DisplayNode;
use rscope_format::{FormatKind, JsonFormatter, OutputFormatter, TextFormatter};
use rscope_format::types::{BlastRadiusResult, Direction};

use crate::cli::Format;

/// Execute the callers command using trace_to for hierarchical output.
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

    let trace = match graph.trace_to(&target_file, function, depth) {
        Ok(result) => result,
        Err(e) => {
            eprintln!("error: {e}");
            return;
        }
    };

    let signature = graph
        .build_file(&target_file)
        .ok()
        .and_then(|data| data.symbol_metadata.get(function).and_then(|m| m.signature.clone()));

    // Convert trace paths into a tree of DisplayNodes.
    // Each path is entry_point → ... → target. We build a merged tree
    // where shared prefixes are collapsed.
    let callers = merge_trace_paths(&trace.paths);

    let mut files_set = std::collections::HashSet::new();
    files_set.insert(target_file.display().to_string());
    count_files(&callers, &mut files_set);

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

/// Merge trace paths into a tree. Each path goes from entry point to target.
/// Shared prefixes (same symbol+file) are collapsed into single nodes with
/// diverging children.
fn merge_trace_paths(paths: &[rscope_core::callgraph::TracePath]) -> Vec<DisplayNode> {
    let mut roots: Vec<DisplayNode> = Vec::new();

    for path in paths {
        if path.hops.is_empty() {
            continue;
        }
        insert_path(&mut roots, &path.hops, 0);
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

    // Find existing node at this level with same symbol+file
    let existing = nodes.iter_mut().find(|n| n.name == hop.symbol && n.file == hop.file);

    if let Some(node) = existing {
        // Shared prefix — recurse into children
        insert_path(&mut node.children, hops, idx + 1);
    } else {
        // New branch — create the rest of the path
        let mut node = DisplayNode {
            name: hop.symbol.clone(),
            file: hop.file.clone(),
            line: hop.line,
            signature: hop.signature.clone(),
            resolved: true,
            children: vec![],
        };

        // Build remaining hops as nested children
        if idx + 1 < hops.len() {
            insert_path(&mut node.children, hops, idx + 1);
        }

        nodes.push(node);
    }
}

fn count_files(nodes: &[DisplayNode], files: &mut std::collections::HashSet<String>) {
    for node in nodes {
        files.insert(node.file.clone());
        count_files(&node.children, files);
    }
}
