//! Result types for formatted output.

use serde::Serialize;

/// Direction for blast radius analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Direction {
    Both,
    CallersOnly,
    CalleesOnly,
}

/// A node in a caller/callee tree for display.
#[derive(Debug, Clone, Serialize)]
pub struct DisplayNode {
    pub name: String,
    pub file: String,
    pub line: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    pub resolved: bool,
    pub children: Vec<DisplayNode>,
}

/// Complete blast radius result ready for formatting.
#[derive(Debug, Clone, Serialize)]
pub struct BlastRadiusResult {
    pub function_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    pub depth: usize,
    pub direction: Direction,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    pub callers: Vec<DisplayNode>,
    pub callees: Vec<DisplayNode>,
    pub touched_types: Vec<String>,
    pub files_touched: usize,
}

/// A single entry in the module landscape.
#[derive(Debug, Clone, Serialize)]
pub struct LandscapeEntry {
    pub path: String,
    pub is_dir: bool,
    pub pub_functions: usize,
    pub modules: usize,
    pub symbols: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hotspot_callers: Option<usize>,
    pub children: Vec<LandscapeEntry>,
}

/// Complete module landscape result.
#[derive(Debug, Clone, Serialize)]
pub struct LandscapeResult {
    pub root: String,
    pub depth: usize,
    pub total_modules: usize,
    pub total_functions: usize,
    pub entries: Vec<LandscapeEntry>,
    /// (from_module, to_module, call_count)
    pub cross_module_edges: Vec<(String, String, usize)>,
}

impl From<rscope_core::landscape::LandscapeNode> for LandscapeEntry {
    fn from(node: rscope_core::landscape::LandscapeNode) -> Self {
        LandscapeEntry {
            path: node.path,
            is_dir: node.is_dir,
            pub_functions: node.pub_functions,
            modules: node.modules,
            symbols: node.symbols,
            hotspot_callers: None,
            children: node.children.into_iter().map(Into::into).collect(),
        }
    }
}