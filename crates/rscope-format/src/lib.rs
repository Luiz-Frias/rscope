//! rscope-format — AI-optimized output formatters.
//!
//! Renders call graph analysis results into structured text
//! or JSON — optimized for LLM context window consumption.

pub mod budget;
pub mod convert;
pub mod core_text;
pub mod formatter;
pub mod json;
pub mod text;
mod tree_render;
pub mod types;

// Convenience re-exports
pub use formatter::{FormatConfig, FormatKind, OutputFormatter};
pub use json::JsonFormatter;
pub use text::TextFormatter;
pub use types::{BlastRadiusResult, Direction, DisplayNode, LandscapeEntry, LandscapeResult};

#[cfg(test)]
mod tests;
