//! `rscope map` command handler.

use std::path::Path;

use rscope_core::landscape;
use rscope_format::formatter::FormatConfig;
use rscope_format::types::{LandscapeEntry, LandscapeResult};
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

/// Convert a core `LandscapeNode` into a format `LandscapeEntry`.
///
/// The returned entry preserves the node's `path`, `is_dir`, `pub_functions`,
/// `modules`, `symbols`, and recursively converts `children`. The `hotspot_callers`
/// field is set to `None`.
///
/// # Examples
///
/// ```no_run
/// use rscope_core::landscape::LandscapeNode;
/// use rscope_format::types::LandscapeEntry;
///
/// let node = LandscapeNode {
///     path: "src".into(),
///     is_dir: true,
///     pub_functions: 0,
///     modules: 0,
///     symbols: vec![],
///     children: vec![],
/// };
///
/// // Convert to the format type
/// let entry: LandscapeEntry = crate::core_to_format(node);
/// assert_eq!(entry.path, "src");
/// assert!(entry.hotspot_callers.is_none());
/// ```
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
