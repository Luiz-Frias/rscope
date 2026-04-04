//! map tool — module landscape overview.

use std::path::Path;

use rscope_core::error::RscopeError;
use rscope_core::landscape;
use rscope_format::formatter::FormatConfig;
use rscope_format::types::{LandscapeEntry, LandscapeResult};
use rscope_format::{FormatKind, OutputFormatter, TextFormatter};

/// Execute module landscape map and return AI-optimized text.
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
