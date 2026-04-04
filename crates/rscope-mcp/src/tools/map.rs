//! map tool — module landscape overview.

use rscope_core::error::RscopeError;
use rscope_format::formatter::FormatConfig;
use rscope_format::types::LandscapeResult;
use rscope_format::{FormatKind, OutputFormatter, TextFormatter};

/// Execute module landscape map and return AI-optimized text.
///
/// TODO: Wire to parser for real symbol extraction. Currently returns
/// a placeholder showing the output format.
pub fn execute(root: &str, depth: usize) -> Result<String, RscopeError> {
    let result = LandscapeResult {
        root: root.to_string(),
        depth,
        total_modules: 0,
        total_functions: 0,
        entries: vec![],
        cross_module_edges: vec![],
    };

    let config = FormatConfig {
        kind: FormatKind::Text,
        token_budget: None,
    };

    Ok(TextFormatter.format_landscape(&result, &config))
}
