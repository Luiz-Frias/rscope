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
        Some(f) => {
            let p = Path::new(f);
            if !p.exists() {
                return Err(rscope_core::error::RscopeError::FileNotFound {
                    path: f.to_string(),
                });
            }
            let canon = std::fs::canonicalize(p).map_err(|e| {
                rscope_core::error::RscopeError::IoError {
                    path: f.to_string(),
                    message: e.to_string(),
                }
            })?;
            let root_canon = std::fs::canonicalize(graph.project_root())
                .unwrap_or_else(|_| graph.project_root().to_path_buf());
            if !canon.starts_with(&root_canon) {
                return Err(rscope_core::error::RscopeError::InvalidRequest {
                    message: format!(
                        "file '{}' is outside project root '{}'",
                        canon.display(),
                        root_canon.display()
                    ),
                });
            }
            Ok(canon)
        }
        None => graph.find_symbol_file(function).ok_or_else(|| {
            rscope_core::error::RscopeError::SymbolNotFound {
                name: function.to_string(),
                file: "project-wide scan".to_string(),
            }
        }),
    }
}
