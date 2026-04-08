//! map tool — module landscape overview.

use std::path::Path;

use rscope_core::context::ProjectSettings;
use rscope_core::error::RscopeError;
use rscope_core::landscape;
use rscope_format::formatter::FormatConfig;
use rscope_format::types::LandscapeResult;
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
/// let text = execute(".", 1, None).unwrap();
/// assert!(!text.is_empty());
/// ```
pub fn execute(
    root: &str,
    depth: usize,
    project_settings: Option<&ProjectSettings>,
) -> Result<String, RscopeError> {
    let root_path = Path::new(root);

    let scan = landscape::build_landscape_with_settings(root_path, depth, project_settings)?;

    let result = LandscapeResult {
        root: scan.root,
        depth,
        total_modules: scan.total_modules,
        total_functions: scan.total_functions,
        entries: scan.entries.into_iter().map(Into::into).collect(),
        cross_module_edges: scan.cross_module_edges,
    };

    let config = FormatConfig {
        kind: FormatKind::Text,
        token_budget: None,
    };

    Ok(TextFormatter.format_landscape(&result, &config))
}
