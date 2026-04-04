//! `rscope calls` command handler.

use std::path::Path;

use crate::cli::Format;

/// Execute the calls (forward tree) command.
pub fn run(
    _project_root: &Path,
    function: &str,
    file: Option<&Path>,
    depth: usize,
    _format: Format,
    _budget: Option<usize>,
) {
    log::info!(
        "calls: fn={function}, file={}, depth={depth}",
        file.map(|f| f.display().to_string()).unwrap_or_else(|| "auto".to_string())
    );

    // TODO: Wire up to rscope-core CallGraph::forward_tree
    eprintln!("rscope calls: not yet implemented (requires core engine wiring)");
}
