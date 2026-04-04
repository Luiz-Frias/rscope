//! `rscope blast-radius` command handler.

use std::path::Path;

use rscope_core::callgraph::{CallGraph, CallTreeNode, CallersResult, walk_project_files};
use rscope_core::filter::is_noise_callee;
use rscope_core::parser::provider::TreeSitterProvider;
use rscope_core::parser::lang::detect_language;

use rscope_format::formatter::FormatConfig;
use rscope_format::types::{BlastRadiusResult, Direction, DisplayNode};
use rscope_format::{FormatKind, JsonFormatter, OutputFormatter, TextFormatter};

use crate::cli::{DirectionArg, Format};

/// Execute the blast-radius command.
pub fn run(
    project_root: &Path,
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

    // Find the file containing the target symbol
    let target_file = match file {
        Some(f) => f.to_path_buf(),
        None => match find_symbol_file(project_root, function) {
            Some(f) => f,
            None => {
                eprintln!("error: symbol '{function}' not found in project");
                eprintln!("  hint: use --file to specify the source file");
                return;
            }
        },
    };

    let mut graph = CallGraph::new(project_root.to_path_buf());

    // Build callees (forward tree), filtering stdlib noise
    let callees = if direction_fmt != Direction::CallersOnly {
        match graph.forward_tree(&target_file, function, depth) {
            Ok(tree) => filter_noise(
                tree.children.into_iter().map(core_to_display).collect(),
            ),
            Err(e) => {
                log::warn!("forward_tree failed: {e}");
                vec![]
            }
        }
    } else {
        vec![]
    };

    // Get the signature from the forward tree attempt
    let signature = match graph.build_file(&target_file) {
        Ok(data) => data
            .symbol_metadata
            .get(function)
            .and_then(|m| m.signature.clone()),
        Err(_) => None,
    };

    // Build callers (reverse)
    let callers = if direction_fmt != Direction::CalleesOnly {
        match graph.callers_of(&target_file, function, depth) {
            Ok(result) => callers_result_to_display(&result),
            Err(e) => {
                log::warn!("callers_of failed: {e}");
                vec![]
            }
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

/// Scan the project to find which file contains a given symbol.
fn find_symbol_file(project_root: &Path, symbol: &str) -> Option<std::path::PathBuf> {
    let provider = TreeSitterProvider::new();

    for file in walk_project_files(project_root) {
        if detect_language(&file).is_none() {
            continue;
        }
        if let Ok(symbols) = provider.list_symbols(&file) {
            if symbols.iter().any(|s| s.name == symbol) {
                return Some(file);
            }
        }
    }
    None
}

/// Convert a core CallTreeNode to a format DisplayNode, filtering noise callees.
fn core_to_display(node: CallTreeNode) -> DisplayNode {
    DisplayNode {
        name: node.name,
        file: node.file,
        line: node.line,
        signature: node.signature,
        resolved: node.resolved,
        children: node
            .children
            .into_iter()
            .filter(|child| !is_noise_callee(&child.name))
            .map(core_to_display)
            .collect(),
    }
}

/// Filter top-level noise callees from a DisplayNode list.
fn filter_noise(nodes: Vec<DisplayNode>) -> Vec<DisplayNode> {
    nodes
        .into_iter()
        .filter(|n| !is_noise_callee(&n.name))
        .collect()
}

/// Convert a CallersResult into a flat list of DisplayNodes.
fn callers_result_to_display(result: &CallersResult) -> Vec<DisplayNode> {
    result
        .callers
        .iter()
        .flat_map(|group| {
            group.callers.iter().map(|entry| DisplayNode {
                name: entry.symbol.clone(),
                file: group.file.clone(),
                line: entry.line,
                signature: None,
                resolved: true,
                children: vec![],
            })
        })
        .collect()
}

/// Recursively count unique files in a display tree.
fn count_files_in_tree(nodes: &[DisplayNode], files: &mut std::collections::HashSet<String>) {
    for node in nodes {
        files.insert(node.file.clone());
        count_files_in_tree(&node.children, files);
    }
}
