//! `rscope blast-radius` command handler.

use std::path::Path;

use rscope_format::formatter::FormatConfig;
use rscope_format::types::{BlastRadiusResult, Direction};
use rscope_format::{OutputFormatter, TextFormatter, JsonFormatter, FormatKind};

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
    log::info!(
        "blast-radius: fn={function}, file={}, depth={depth}, root={}",
        file.map(|f| f.display().to_string()).unwrap_or_else(|| "auto".to_string()),
        project_root.display()
    );

    // TODO: Wire up to rscope-core CallGraph engine
    // For now, produce a placeholder result showing the output format works
    let direction_fmt = match direction {
        DirectionArg::Both => Direction::Both,
        DirectionArg::Callers => Direction::CallersOnly,
        DirectionArg::Callees => Direction::CalleesOnly,
    };

    let result = BlastRadiusResult {
        function_name: function.to_string(),
        file_path: file.map(|f| f.display().to_string()),
        depth,
        direction: direction_fmt,
        signature: None,
        callers: vec![],
        callees: vec![],
        touched_types: vec![],
        files_touched: 0,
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
