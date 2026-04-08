//! Call graph engine: cross-file call resolution and forward traversal.
//!
//! Builds a lazy, worktree-scoped call graph that resolves calls across files
//! using import chains. Supports depth-limited forward traversal with cycle
//! detection.
//!
//! Extracted from [aft](https://github.com/cortexkit/aft) (MIT license).

mod build;
mod engine;
mod resolve;
mod types;

#[cfg(test)]
mod tests;

// Re-export the full public API so `crate::callgraph::*` is unchanged.
pub use engine::CallGraph;
pub use types::{
    CallSite, CallTreeNode, CallerEntry, CallerGroup, CallerSite, CallersResult, DataFlowHop,
    EdgeResolution, FileCallData, ImpactCaller, ImpactResult, SymbolMeta, TraceDataResult,
    TraceHop, TracePath, TraceToResult,
};
pub use types::{extract_parameters, is_entry_point};

pub(crate) use resolve::{is_excluded_project_dir, is_supported_project_file_with_settings};
pub use resolve::{walk_project_files, walk_project_files_with_settings};

// Expose internals for tests only
#[cfg(test)]
pub(crate) use resolve::find_alias_original;
