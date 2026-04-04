//! `rscope map` command handler.

use std::path::Path;

use rscope_core::landscape;
use rscope_format::formatter::FormatConfig;
use rscope_format::types::{LandscapeEntry, LandscapeResult};
use rscope_format::{FormatKind, JsonFormatter, OutputFormatter, TextFormatter};

use crate::cli::Format;

/// Execute the map command.
pub fn run(
    project_root: &Path,
    path: Option<&Path>,
    depth: usize,
    format: Format,
    budget: Option<usize>,
) {
    let map_root = path.unwrap_or(project_root);

    let scan = match landscape::build_landscape(map_root, depth) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            return;
        }
    };

    let result = LandscapeResult {
        root: scan.root,
        depth,
        total_modules: scan.total_modules,
        total_functions: scan.total_functions,
        entries: scan.entries.into_iter().map(core_to_format).collect(),
        cross_module_edges: scan.cross_module_edges,
    };

    let config = FormatConfig {
        kind: match format {
            Format::Text => FormatKind::Text,
            Format::Json => FormatKind::Json,
        },
        token_budget: budget,
    };

    let output = match format {
        Format::Text => TextFormatter.format_landscape(&result, &config),
        Format::Json => JsonFormatter.format_landscape(&result, &config),
    };

    print!("{output}");
}

fn core_to_format(node: landscape::LandscapeNode) -> LandscapeEntry {
    LandscapeEntry {
        path: node.path,
        is_dir: node.is_dir,
        pub_functions: node.pub_functions,
        modules: node.modules,
        symbols: node.symbols,
        hotspot_callers: None,
        children: node.children.into_iter().map(core_to_format).collect(),
    }
}
