//! Project context resolution wrapper for the CLI.

use std::path::Path;

use rscope_core::context::{self, ProjectContext};

/// Resolve project context using the standard priority chain.
///
/// Priority: --root arg → .env RSCOPE_PROJECT_ROOT → .rscope.toml walk-up → CWD.
/// Never uses .git or Cargo.toml for root detection.
pub fn resolve_project_context(explicit_root: Option<&Path>) -> Result<ProjectContext, String> {
    context::resolve_context(explicit_root, None).map_err(|e| e.to_string())
}
