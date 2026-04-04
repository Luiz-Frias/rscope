//! JSON output formatter.

use crate::formatter::{FormatConfig, OutputFormatter};
use crate::types::{BlastRadiusResult, LandscapeResult};

/// JSON formatter — renders results as pretty-printed JSON.
pub struct JsonFormatter;

impl OutputFormatter for JsonFormatter {
    fn format_blast_radius(&self, result: &BlastRadiusResult, _config: &FormatConfig) -> String {
        serde_json::to_string_pretty(result).unwrap_or_else(|e| format!("{{\"error\": \"{e}\"}}"))
    }

    fn format_landscape(&self, result: &LandscapeResult, _config: &FormatConfig) -> String {
        serde_json::to_string_pretty(result).unwrap_or_else(|e| format!("{{\"error\": \"{e}\"}}"))
    }
}
