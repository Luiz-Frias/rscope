//! AI-optimized structured text formatter.
//!
//! Produces compact, hierarchical text output designed for LLM context windows.
//! Uses tree characters (├─ └─) for hierarchy and [file:line] annotations.

use crate::budget::estimate_tokens;
use crate::formatter::{FormatConfig, OutputFormatter};
use crate::types::{BlastRadiusResult, Direction, DisplayNode, LandscapeEntry, LandscapeResult};

/// The default AI-optimized text formatter.
pub struct TextFormatter;

impl OutputFormatter for TextFormatter {
    fn format_blast_radius(&self, result: &BlastRadiusResult, config: &FormatConfig) -> String {
        let mut out = String::with_capacity(2048);

        // Header
        out.push_str(&format!("# blast-radius: {}\n", result.function_name));
        let dir_str = match result.direction {
            Direction::Both => "both",
            Direction::CallersOnly => "callers",
            Direction::CalleesOnly => "callees",
        };
        out.push_str(&format!(
            "# depth: {} | direction: {} | files-touched: {}\n",
            result.depth, dir_str, result.files_touched
        ));

        // Callers section
        if result.direction != Direction::CalleesOnly && !result.callers.is_empty() {
            out.push_str("\n## CALLERS \u{2190}\n");
            for node in &result.callers {
                render_tree_node(&mut out, node, "  ", true);
            }
        }

        // Callees section
        if result.direction != Direction::CallersOnly && !result.callees.is_empty() {
            out.push_str("\n## CALLEES \u{2192}\n");
            for node in &result.callees {
                render_tree_node(&mut out, node, "  ", true);
            }
        }

        // Signature
        if let Some(sig) = &result.signature {
            out.push_str("\n## SIGNATURE\n");
            out.push_str(&format!("  {sig}\n"));
        }

        // Touched types
        if !result.touched_types.is_empty() {
            out.push_str("\n## TOUCHED TYPES\n");
            out.push_str(&format!("  {}\n", result.touched_types.join(", ")));
        }

        // Apply token budget truncation if configured
        if let Some(budget) = config.token_budget {
            truncate_to_budget(&mut out, budget);
        }

        out
    }

    fn format_landscape(&self, result: &LandscapeResult, config: &FormatConfig) -> String {
        let mut out = String::with_capacity(2048);

        // Header
        out.push_str(&format!("# landscape: {}\n", result.root));
        out.push_str(&format!(
            "# modules: {} | functions: {} | depth: {}\n",
            result.total_modules, result.total_functions, result.depth
        ));
        out.push('\n');

        // Module tree
        for (i, entry) in result.entries.iter().enumerate() {
            let is_last = i == result.entries.len() - 1;
            render_landscape_entry(&mut out, entry, "", is_last);
        }

        // Cross-module edges
        if !result.cross_module_edges.is_empty() {
            out.push_str("\n## CROSS-MODULE EDGES\n");
            for (from, to, count) in &result.cross_module_edges {
                let plural = if *count == 1 { "call" } else { "calls" };
                out.push_str(&format!("  {from} \u{2192} {to} ({count} {plural})\n"));
            }
        }

        if let Some(budget) = config.token_budget {
            truncate_to_budget(&mut out, budget);
        }

        out
    }
}

/// Render a single display node as an indented tree line.
fn render_tree_node(out: &mut String, node: &DisplayNode, prefix: &str, is_last: bool) {
    let connector = if is_last { "\u{2514}\u{2500}" } else { "\u{251c}\u{2500}" };
    let resolve_marker = if node.resolved { "" } else { " [unresolved]" };

    out.push_str(&format!(
        "{prefix}{connector} {} [{}:{}]{resolve_marker}\n",
        node.name, node.file, node.line
    ));

    let child_prefix = if is_last {
        format!("{prefix}   ")
    } else {
        format!("{prefix}\u{2502}  ")
    };

    for (i, child) in node.children.iter().enumerate() {
        let child_is_last = i == node.children.len() - 1;
        render_tree_node(out, child, &child_prefix, child_is_last);
    }
}

/// Render a landscape entry with tree characters.
fn render_landscape_entry(out: &mut String, entry: &LandscapeEntry, prefix: &str, is_last: bool) {
    let connector = if prefix.is_empty() {
        ""
    } else if is_last {
        "\u{2514}\u{2500} "
    } else {
        "\u{251c}\u{2500} "
    };

    if entry.is_dir {
        out.push_str(&format!(
            "{prefix}{connector}{}/ ({} pub fn, {} mod)\n",
            entry.path, entry.pub_functions, entry.modules
        ));
    } else {
        let hotspot = entry
            .hotspot_callers
            .map(|n| format!(" [hotspot: {n} callers]"))
            .unwrap_or_default();
        let syms = if entry.symbols.is_empty() {
            String::new()
        } else {
            format!(" \u{2014} {}", entry.symbols.join(", "))
        };
        out.push_str(&format!("{prefix}{connector}{}{syms}{hotspot}\n", entry.path));
    }

    let child_prefix = if prefix.is_empty() {
        String::new()
    } else if is_last {
        format!("{prefix}   ")
    } else {
        format!("{prefix}\u{2502}  ")
    };

    for (i, child) in entry.children.iter().enumerate() {
        let child_is_last = i == entry.children.len() - 1;
        render_landscape_entry(out, child, &child_prefix, child_is_last);
    }
}

/// Truncate output to approximate token budget.
/// Adds a truncation marker if content was cut.
fn truncate_to_budget(out: &mut String, budget: usize) {
    let estimated = estimate_tokens(out);
    if estimated > budget {
        // Approximate byte position for budget (~4 chars/token)
        let byte_limit = budget * 4;
        if byte_limit < out.len() {
            // Find a clean line boundary
            let truncate_at = out[..byte_limit]
                .rfind('\n')
                .unwrap_or(byte_limit);
            out.truncate(truncate_at);
            out.push_str("\n\n# truncated: true | budget: ");
            out.push_str(&budget.to_string());
            out.push('\n');
        }
    }
}
