//! `rscope map` command handler.

use std::path::Path;

use rscope_core::context::RscopeConfig;
use rscope_core::landscape;
use rscope_format::formatter::FormatConfig;
use rscope_format::types::LandscapeResult;
use rscope_format::{FormatKind, JsonFormatter, OutputFormatter, TextFormatter};

use crate::cli::Format;

/// Builds and prints a landscape map for a project root or an explicit path.
///
/// The command determines the map root (explicit `path` if provided, otherwise `project_root`),
/// performs a landscape scan up to `depth`, formats the resulting `LandscapeResult` as either
/// text or JSON according to `format`, and writes the formatted output to stdout. If the
/// landscape scan fails, an error is printed to stderr and the command returns early.
///
/// # Parameters
///
/// - `project_root`: base directory of the project to map.
/// - `path`: optional override for the map root; when `Some`, mapping is performed from this path.
/// - `depth`: maximum recursion depth for the landscape scan.
/// - `format`: output format selector (text or JSON).
/// - `budget`: optional token budget passed into the formatter.
///
/// # Examples
///
/// ```no_run
/// use std::path::Path;
/// use rscope_cli::commands::map::{run, Format};
///
/// let project_root = Path::new(".");
/// // Map the current project up to depth 3 and print text output with a token budget.
/// run(project_root, None, 3, Format::Text, Some(2000));
/// ```
pub fn run(
    project_root: &Path,
    project_config: Option<&RscopeConfig>,
    path: Option<&Path>,
    depth: usize,
    format: Format,
    budget: Option<usize>,
) {
    let map_root = match path {
        Some(p) if p.is_absolute() => p.to_path_buf(),
        Some(p) => project_root.join(p),
        None => project_root.to_path_buf(),
    };

    let scan = match landscape::build_landscape_with_settings(
        &map_root,
        depth,
        project_config.map(|config| &config.project),
    ) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            return;
        },
    };

    let result = LandscapeResult {
        root: scan.root,
        depth,
        total_modules: scan.total_modules,
        total_functions: scan.total_functions,
        entries: scan.entries.into_iter().map(Into::into).collect(),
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
