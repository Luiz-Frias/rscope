//! Project context resolution — delegates to `rscope_core::context`.

use std::path::Path;

use rscope_core::context::{self, ProjectContext};

/// Resolve the project context (root + optional config) using the core priority chain.
///
/// Priority: `--root` arg > `.env RSCOPE_PROJECT_ROOT` > `.rscope.toml` walk-up > CWD.
/// Never uses `.git` or `Cargo.toml` for inference.
pub fn resolve_project_context(explicit_root: Option<&Path>) -> Result<ProjectContext, String> {
    context::resolve_context(explicit_root, None).map_err(|e| e.to_string())
}
