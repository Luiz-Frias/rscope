//! Rust module resolution: maps `use crate::foo::bar` to filesystem paths.
//!
//! Builds a module tree from `mod` declarations and filesystem layout,
//! then resolves `crate::`, `self::`, and `super::` prefixed paths.

mod mod_tree;

use std::path::{Path, PathBuf};

pub use mod_tree::ModTree;

/// Resolve a Rust use path to a (file, symbol_name) pair.
///
/// Handles:
/// - `crate::foo::bar::Baz` → `src/foo/bar.rs`, symbol `Baz`
/// - `self::util::helper` → relative to `from_file`'s module dir
/// - `super::other::Thing` → parent module dir
///
/// Returns `None` if the path cannot be resolved.
pub fn resolve_rust_use_path(
    mod_tree: &ModTree,
    use_path: &str,
    from_file: &Path,
) -> Option<(PathBuf, String)> {
    let segments: Vec<&str> = use_path.split("::").collect();
    if segments.is_empty() {
        return None;
    }

    let (start_dir, rest) = match segments[0] {
        "crate" => {
            // Absolute from crate root
            (mod_tree.crate_root().to_path_buf(), &segments[1..])
        },
        "self" => {
            // Relative to current module's directory
            let dir = module_dir_for_file(from_file);
            (dir, &segments[1..])
        },
        "super" => {
            // Parent module directory — each `super` pops one level
            let mut dir = module_dir_for_file(from_file);
            let mut i = 0;
            while i < segments.len() && segments[i] == "super" {
                dir = dir.parent().unwrap_or(&dir).to_path_buf();
                i += 1;
            }
            (dir, &segments[i..])
        },
        _ => {
            // External crate or bare name — not resolvable within this crate
            return None;
        },
    };

    if rest.is_empty() {
        return None;
    }

    // Walk path segments: each segment except the last is a module (directory or file)
    // The last segment is the symbol name
    let module_segments = &rest[..rest.len() - 1];
    let symbol_name = rest[rest.len() - 1];

    let resolved_dir = walk_module_path(&start_dir, module_segments)?;

    // The symbol could be in:
    // 1. A file named after the last module segment: resolved_dir.rs
    // 2. A mod.rs inside a directory: resolved_dir/mod.rs
    // 3. The resolved_dir itself (if it's already a file)

    // If module_segments is empty, the symbol is in the start_dir's module file
    if module_segments.is_empty() {
        // Look for the symbol in files within start_dir
        let candidates = find_module_file(&start_dir, symbol_name);
        if let Some(file_path) = candidates {
            return Some((file_path, symbol_name.to_string()));
        }
        // Maybe symbol_name is actually a symbol in the directory's mod.rs or lib.rs
        for entry_name in &["mod.rs", "lib.rs", "main.rs"] {
            let entry = start_dir.join(entry_name);
            if entry.is_file() {
                return Some((entry, symbol_name.to_string()));
            }
        }
        return None;
    }

    // resolved_dir is the directory after walking module segments
    // Look for the symbol in that module's files
    for entry_name in &["mod.rs", "lib.rs"] {
        let entry = resolved_dir.join(entry_name);
        if entry.is_file() {
            return Some((entry, symbol_name.to_string()));
        }
    }

    // Try the last module segment as a file
    let last_module = module_segments.last().copied().unwrap_or("");
    let file_as_rs = resolved_dir
        .parent()
        .unwrap_or(&resolved_dir)
        .join(format!("{last_module}.rs"));
    if file_as_rs.is_file() {
        return Some((file_as_rs, symbol_name.to_string()));
    }

    None
}

/// Get the module directory for a given source file.
///
/// For `src/foo/bar.rs` → `src/foo/`
/// For `src/foo/mod.rs` → `src/foo/`
fn module_dir_for_file(file: &Path) -> PathBuf {
    if file
        .file_name()
        .map(|n| n == "mod.rs" || n == "lib.rs" || n == "main.rs")
        == Some(true)
    {
        // mod.rs/lib.rs/main.rs: the module IS the parent directory
        file.parent().unwrap_or(file).to_path_buf()
    } else {
        // foo.rs: the module is in the parent directory
        file.parent().unwrap_or(file).to_path_buf()
    }
}

/// Walk module path segments, resolving each to a directory or file.
fn walk_module_path(start: &Path, segments: &[&str]) -> Option<PathBuf> {
    let mut current = start.to_path_buf();

    for segment in segments {
        // Try as directory first (foo/ containing mod.rs)
        let as_dir = current.join(segment);
        if as_dir.is_dir() {
            current = as_dir;
            continue;
        }

        // Try as file (foo.rs)
        let as_file = current.join(format!("{segment}.rs"));
        if as_file.is_file() {
            // If this is not the last segment, we can't descend further into a file
            // But for module resolution, foo.rs and foo/mod.rs are equivalent
            current = current.join(segment);
            continue;
        }

        // Cannot resolve this segment
        return None;
    }

    Some(current)
}

/// Find a module file for a given name in a directory.
///
/// Given dir `src/foo/` and name `bar`:
/// - Tries `src/foo/bar.rs`
/// - Tries `src/foo/bar/mod.rs`
fn find_module_file(dir: &Path, name: &str) -> Option<PathBuf> {
    // Try name.rs
    let as_file = dir.join(format!("{name}.rs"));
    if as_file.is_file() {
        return Some(as_file);
    }

    // Try name/mod.rs
    let as_dir_mod = dir.join(name).join("mod.rs");
    if as_dir_mod.is_file() {
        return Some(as_dir_mod);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn setup_rust_project() -> TempDir {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("src");

        // src/
        //   lib.rs
        //   server/
        //     mod.rs
        //     handler.rs
        //   config.rs
        fs::create_dir_all(src.join("server")).unwrap();
        fs::write(
            src.join("lib.rs"),
            "mod server;\nmod config;\npub fn lib_fn() {}",
        )
        .unwrap();
        fs::write(
            src.join("server").join("mod.rs"),
            "mod handler;\npub fn server_fn() {}",
        )
        .unwrap();
        fs::write(
            src.join("server").join("handler.rs"),
            "pub fn handle_request() {}",
        )
        .unwrap();
        fs::write(src.join("config.rs"), "pub fn load_config() {}").unwrap();

        dir
    }

    #[test]
    fn resolve_crate_path_to_file() {
        let dir = setup_rust_project();
        let mod_tree = ModTree::from_crate_root(dir.path().join("src"));

        // crate::config::load_config → src/config.rs, "load_config"
        let result = resolve_rust_use_path(
            &mod_tree,
            "crate::config::load_config",
            &dir.path().join("src/lib.rs"),
        );
        assert!(
            result.is_some(),
            "should resolve crate::config::load_config"
        );
        let (file, sym) = result.unwrap();
        assert!(file.ends_with("config.rs"), "file={}", file.display());
        assert_eq!(sym, "load_config");
    }

    #[test]
    fn resolve_crate_path_to_mod_dir() {
        let dir = setup_rust_project();
        let mod_tree = ModTree::from_crate_root(dir.path().join("src"));

        // crate::server::handler::handle_request → src/server/handler.rs
        let result = resolve_rust_use_path(
            &mod_tree,
            "crate::server::handler::handle_request",
            &dir.path().join("src/lib.rs"),
        );
        assert!(result.is_some(), "should resolve nested module path");
        let (file, sym) = result.unwrap();
        assert!(file.ends_with("handler.rs"), "file={}", file.display());
        assert_eq!(sym, "handle_request");
    }

    #[test]
    fn resolve_self_path() {
        let dir = setup_rust_project();
        let mod_tree = ModTree::from_crate_root(dir.path().join("src"));

        // self::handler::handle_request from server/mod.rs
        let result = resolve_rust_use_path(
            &mod_tree,
            "self::handler::handle_request",
            &dir.path().join("src/server/mod.rs"),
        );
        assert!(result.is_some(), "should resolve self:: path");
        let (file, sym) = result.unwrap();
        assert!(file.ends_with("handler.rs"), "file={}", file.display());
        assert_eq!(sym, "handle_request");
    }

    #[test]
    fn external_crate_returns_none() {
        let dir = setup_rust_project();
        let mod_tree = ModTree::from_crate_root(dir.path().join("src"));

        let result = resolve_rust_use_path(
            &mod_tree,
            "serde::Deserialize",
            &dir.path().join("src/lib.rs"),
        );
        assert!(result.is_none(), "external crates should return None");
    }
}
