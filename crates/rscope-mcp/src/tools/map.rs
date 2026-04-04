//! map tool — module landscape overview.

use std::path::Path;

use rscope_core::error::RscopeError;
use rscope_core::landscape;
use rscope_format::formatter::FormatConfig;
use rscope_format::types::{LandscapeEntry, LandscapeResult};
use rscope_format::{FormatKind, OutputFormatter, TextFormatter};

/// Scan a filesystem root to build a module/function landscape and render it as AI-optimized text.
///
/// Builds a landscape from `root` up to `depth`, formats the result as text, and returns the formatted representation. Errors produced while scanning the filesystem are propagated.
///
/// # Returns
///
/// The formatted landscape as a `String`.
///
/// # Examples
///
/// ```
/// let text = execute(".", 1).unwrap();
/// assert!(!text.is_empty());
/// ```
pub fn execute(root: &str, depth: usize) -> Result<String, RscopeError> {
    let root_path = Path::new(root);

    let scan = landscape::build_landscape(root_path, depth)?;

    let result = LandscapeResult {
        root: scan.root,
        depth,
        total_modules: scan.total_modules,
        total_functions: scan.total_functions,
        entries: scan.entries.into_iter().map(core_to_format).collect(),
        cross_module_edges: scan.cross_module_edges,
    };

    let config = FormatConfig {
        kind: FormatKind::Text,
        token_budget: None,
    };

    Ok(TextFormatter.format_landscape(&result, &config))
}

/// Convert a scanned `landscape::LandscapeNode` into a `LandscapeEntry`, recursively converting all children.
///
/// The resulting `LandscapeEntry` copies `path`, `is_dir`, `pub_functions`, `modules`, and `symbols` from
/// the input node, sets `hotspot_callers` to `None`, and maps each child node through this same conversion.
///
/// # Examples
///
/// ```rust,no_run
/// use crate::landscape;
/// // Construct a `LandscapeNode` (fields shown for illustration) and convert it:
/// let node = landscape::LandscapeNode {
///     path: std::path::PathBuf::from("src"),
///     is_dir: true,
///     pub_functions: 1,
///     modules: 0,
///     symbols: vec![],
///     children: vec![],
/// };
/// let entry = crate::core_to_format(node);
/// assert!(entry.path.ends_with("src"));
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
