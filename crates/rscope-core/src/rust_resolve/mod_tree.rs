//! Module tree: maps a Rust crate's module hierarchy to filesystem paths.

use std::path::{Path, PathBuf};

/// Represents the module tree rooted at a crate's `src/` directory.
///
/// This is intentionally simple — it just tracks the crate root path.
/// Module resolution walks the filesystem directly rather than building
/// a full in-memory tree, because:
/// 1. Filesystem walks are fast (< 1ms for typical projects)
/// 2. No need to parse `mod` declarations (filesystem IS the truth for 2018+ edition)
/// 3. Avoids stale state when files change
pub struct ModTree {
    /// The `src/` directory of the crate (contains lib.rs or main.rs).
    crate_root: PathBuf,
}

impl ModTree {
    /// Create a ModTree from the crate root source directory.
    ///
    /// `crate_root` should be the `src/` directory (e.g., `/path/to/project/src`).
    pub fn from_crate_root(crate_root: impl Into<PathBuf>) -> Self {
        Self {
            crate_root: crate_root.into(),
        }
    }

    /// Detect the crate root from a project root directory.
    ///
    /// Looks for `src/lib.rs` or `src/main.rs` under the project root.
    /// Falls back to the project root itself if no `src/` directory exists.
    pub fn detect(project_root: &Path) -> Self {
        let src = project_root.join("src");
        if src.join("lib.rs").is_file() || src.join("main.rs").is_file() {
            Self::from_crate_root(src)
        } else {
            // Might be a workspace member or flat layout
            Self::from_crate_root(project_root.to_path_buf())
        }
    }

    /// Get the crate root directory.
    pub fn crate_root(&self) -> &Path {
        &self.crate_root
    }
}
