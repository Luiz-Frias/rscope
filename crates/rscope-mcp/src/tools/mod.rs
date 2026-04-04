//! Tool execution functions — one per rscope operation.
//!
//! Each module exposes an `execute` function that takes `&mut CallGraph`
//! and a pre-resolved `&Path` target file.
//!
//! Conversion utilities (core_to_display, filter_noise, etc.) live in
//! `rscope_format::convert` — shared with the CLI to avoid duplication.

pub mod blast_radius;
pub mod callers;
pub mod calls;
pub mod impact;
pub mod map;
pub mod trace_data;

use std::path::{Path, PathBuf};

/// Resolve a target file for a symbol query using the CallGraph's cache.
///
/// If `file` is provided, returns it directly. Otherwise uses
/// `graph.find_symbol_file()` which leverages cached FileCallData
/// from previous operations — near-free after the first project scan.
pub fn resolve_target_file(
    graph: &mut rscope_core::callgraph::CallGraph,
    function: &str,
    file: Option<&str>,
) -> Result<PathBuf, rscope_core::error::RscopeError> {
    match file {
        Some(f) => Ok(Path::new(f).to_path_buf()),
        None => graph.find_symbol_file(function).ok_or_else(|| {
            rscope_core::error::RscopeError::SymbolNotFound {
                name: function.to_string(),
                file: "project-wide scan".to_string(),
            }
        }),
    }
}
