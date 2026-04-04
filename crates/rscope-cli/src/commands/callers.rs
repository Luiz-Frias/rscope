//! `rscope callers` command handler.

use std::path::Path;

use crate::cli::Format;

/// Execute the callers command.
pub fn run(
    _project_root: &Path,
    function: &str,
    file: Option<&Path>,
    depth: usize,
    _format: Format,
    _budget: Option<usize>,
) {
    log::info!(
        "callers: fn={function}, file={}, depth={depth}",
        file.map(|f| f.display().to_string()).unwrap_or_else(|| "auto".to_string())
    );

    // TODO: Wire up to rscope-core CallGraph::callers_of
    eprintln!("rscope callers: not yet implemented (requires core engine wiring)");
}
