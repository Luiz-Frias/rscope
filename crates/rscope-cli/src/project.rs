//! Project root auto-detection.

use std::env;
use std::path::{Path, PathBuf};

/// Detect the project root by walking up from the current directory
/// looking for a `.git` directory or `Cargo.toml` file.
///
/// If `explicit` is provided, validates and returns it directly.
pub fn detect_project_root(explicit: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(root) = explicit {
        if root.is_dir() {
            return Ok(root.to_path_buf());
        }
        return Err(format!(
            "specified root is not a directory: {}",
            root.display()
        ));
    }

    let cwd = env::current_dir().map_err(|e| format!("cannot determine cwd: {e}"))?;
    let mut dir = cwd.as_path();

    loop {
        if dir.join(".git").exists() || dir.join("Cargo.toml").exists() {
            return Ok(dir.to_path_buf());
        }
        match dir.parent() {
            Some(parent) => dir = parent,
            None => break,
        }
    }

    // Fallback: use cwd
    Ok(cwd)
}
