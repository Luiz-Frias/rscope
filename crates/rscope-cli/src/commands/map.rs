//! `rscope map` command handler.

use std::path::Path;

use rscope_format::formatter::FormatConfig;
use rscope_format::types::LandscapeResult;
use rscope_format::{OutputFormatter, TextFormatter, JsonFormatter, FormatKind};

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
    log::info!("map: root={}, depth={depth}", map_root.display());

    // TODO: Wire up to rscope-core parser for symbol extraction
    let result = LandscapeResult {
        root: map_root.display().to_string(),
        depth,
        total_modules: 0,
        total_functions: 0,
        entries: vec![],
        cross_module_edges: vec![],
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
