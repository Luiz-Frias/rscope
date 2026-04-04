//! OutputFormatter trait and format configuration.

use crate::types::{BlastRadiusResult, LandscapeResult};

/// Available output formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatKind {
    /// AI-optimized structured text (default).
    Text,
    /// Machine-readable JSON.
    Json,
}

/// Configuration for output formatting.
#[derive(Debug, Clone)]
pub struct FormatConfig {
    pub kind: FormatKind,
    /// Maximum approximate token count. `None` = unlimited.
    pub token_budget: Option<usize>,
}

impl Default for FormatConfig {
    fn default() -> Self {
        Self {
            kind: FormatKind::Text,
            token_budget: Some(4000),
        }
    }
}

/// Trait for rendering analysis results into formatted output.
pub trait OutputFormatter {
    fn format_blast_radius(&self, result: &BlastRadiusResult, config: &FormatConfig) -> String;
    fn format_landscape(&self, result: &LandscapeResult, config: &FormatConfig) -> String;
}
