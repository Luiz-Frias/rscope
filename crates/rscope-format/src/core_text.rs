//! AI-optimized text formatters for rscope-core types.
//!
//! These format the raw core engine output (CallersResult, CallTreeNode,
//! ImpactResult, etc.) into structured text for LLM consumption.
//! Complements the existing TextFormatter which works on format-layer types.

/// Format a CallersResult (from `callers_of`) as AI-optimized text.
pub fn format_callers_text(
    symbol: &str,
    file: &str,
    callers: &[(String, String, u32)], // (caller_symbol, caller_file, line)
    total: usize,
    scanned: usize,
) -> String {
    let mut out = String::with_capacity(1024);

    out.push_str(&format!("# callers: {symbol}\n"));
    out.push_str(&format!("# file: {file} | total: {total} | scanned: {scanned} files\n"));

    if callers.is_empty() {
        out.push_str("\nNo callers found.\n");
        return out;
    }

    out.push('\n');
    for (sym, f, line) in callers {
        out.push_str(&format!("  \u{2514}\u{2500} {sym} [{f}:{line}]\n"));
    }

    out
}

/// A child node in the call tree for text rendering.
pub struct CallTreeChild {
    pub name: String,
    pub file: String,
    pub line: u32,
    pub resolved: bool,
    pub children: Vec<CallTreeChild>,
}

/// Format a forward CallTreeNode as AI-optimized text.
pub fn format_call_tree_text(
    name: &str,
    file: &str,
    line: u32,
    signature: Option<&str>,
    children: &[CallTreeChild],
    depth: usize,
) -> String {
    let mut out = String::with_capacity(2048);

    out.push_str(&format!("# calls: {name}\n"));
    out.push_str(&format!("# file: {file}:{line} | depth: {depth}\n"));

    if let Some(sig) = signature {
        out.push_str(&format!("\n## SIGNATURE\n  {sig}\n"));
    }

    if children.is_empty() {
        out.push_str("\n## CALLEES \u{2192}\n  (none)\n");
    } else {
        out.push_str("\n## CALLEES \u{2192}\n");
        for child in children {
            render_call_child(&mut out, child, "  ", true);
        }
    }

    out
}

fn render_call_child(out: &mut String, child: &CallTreeChild, prefix: &str, is_last: bool) {
    // Stack item: (child, prefix, is_last)
    let mut stack: Vec<(&CallTreeChild, String, bool)> = vec![(child, prefix.to_string(), is_last)];

    while let Some((node, prefix, is_last)) = stack.pop() {
        let connector = if is_last { "\u{2514}\u{2500}" } else { "\u{251c}\u{2500}" };
        let resolve_marker = if node.resolved { "" } else { " [unresolved]" };

        out.push_str(&format!(
            "{prefix}{connector} {} [{}:{}]{resolve_marker}\n",
            node.name, node.file, node.line
        ));

        if !node.children.is_empty() {
            let child_prefix = if is_last {
                format!("{prefix}   ")
            } else {
                format!("{prefix}\u{2502}  ")
            };

            // Push children in reverse order so they are popped in correct order
            for (i, grandchild) in node.children.iter().enumerate().rev() {
                let grandchild_is_last = i == node.children.len() - 1;
                stack.push((grandchild, child_prefix.clone(), grandchild_is_last));
            }
        }
    }
}

/// Caller info for impact text formatting.
pub struct ImpactCallerInfo {
    pub symbol: String,
    pub file: String,
    pub line: u32,
    pub is_entry_point: bool,
    pub call_expression: Option<String>,
}

/// Format an ImpactResult as AI-optimized text.
pub fn format_impact_text(
    symbol: &str,
    file: &str,
    signature: Option<&str>,
    parameters: &[String],
    callers: &[ImpactCallerInfo],
    total_affected: usize,
    affected_files: usize,
) -> String {
    let mut out = String::with_capacity(2048);

    out.push_str(&format!("# impact: {symbol}\n"));
    out.push_str(&format!(
        "# file: {file} | affected: {total_affected} call sites | {affected_files} files\n"
    ));

    if let Some(sig) = signature {
        out.push_str(&format!("\n## SIGNATURE\n  {sig}\n"));
    }

    if !parameters.is_empty() {
        out.push_str(&format!("\n## PARAMETERS\n  {}\n", parameters.join(", ")));
    }

    if callers.is_empty() {
        out.push_str("\n## AFFECTED CALLERS\n  (none)\n");
    } else {
        out.push_str("\n## AFFECTED CALLERS\n");
        for caller in callers {
            let ep_marker = if caller.is_entry_point { " [entry point]" } else { "" };
            out.push_str(&format!(
                "  \u{2514}\u{2500} {} [{}:{}]{ep_marker}\n",
                caller.symbol, caller.file, caller.line
            ));
            if let Some(expr) = &caller.call_expression {
                out.push_str(&format!("       {expr}\n"));
            }
        }
    }

    out
}

/// Hop info for trace data text formatting.
pub struct DataFlowHopInfo {
    pub file: String,
    pub symbol: String,
    pub variable: String,
    pub line: u32,
    pub kind: String,
}

/// Format a TraceDataResult as AI-optimized text.
pub fn format_trace_data_text(
    expression: &str,
    origin_file: &str,
    origin_symbol: &str,
    hops: &[DataFlowHopInfo],
    depth_limited: bool,
) -> String {
    let mut out = String::with_capacity(1024);

    out.push_str(&format!("# trace-data: {expression}\n"));
    out.push_str(&format!("# origin: {origin_symbol} [{origin_file}]\n"));
    if depth_limited {
        out.push_str("# truncated: depth limit reached\n");
    }

    if hops.is_empty() {
        out.push_str("\n## DATA FLOW\n  (no hops traced)\n");
    } else {
        out.push_str("\n## DATA FLOW\n");
        for (i, hop) in hops.iter().enumerate() {
            let arrow = if i == 0 { "\u{25b6}" } else { "\u{2192}" };
            out.push_str(&format!(
                "  {arrow} {} = {} [{}:{}] ({})\n",
                hop.variable, hop.kind, hop.file, hop.line, hop.symbol
            ));
        }
    }

    out
}