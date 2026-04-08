//! Project context resolution — determines the project root and loads config.
//!
//! Priority chain (never uses .git or Cargo.toml):
//! 1. `explicit_root` argument (--root flag or MCP tool param)
//! 2. `.env` file in CWD with `RSCOPE_PROJECT_ROOT`
//! 3. `.rscope.toml` walk-up from CWD (sentinel + config)
//! 4. CWD as-is (no walk-up, no inference)

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::error::RscopeError;

/// Resolved project context: root path + optional config from `.rscope.toml`.
#[derive(Debug, Clone)]
pub struct ProjectContext {
    /// The resolved project root directory.
    pub root: PathBuf,
    /// Configuration from `.rscope.toml`, if found.
    pub config: Option<RscopeConfig>,
}

/// Project-specific configuration from `.rscope.toml`.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct RscopeConfig {
    /// Project settings.
    #[serde(default)]
    pub project: ProjectSettings,
    /// Noise filter overrides.
    #[serde(default)]
    pub filter: FilterSettings,
    /// Default values for CLI/MCP parameters.
    #[serde(default)]
    pub defaults: DefaultSettings,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ProjectSettings {
    /// Limit scanning to these languages (e.g., ["rust", "python"]).
    pub languages: Option<Vec<String>>,
    /// Additional directories to exclude from scanning.
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct FilterSettings {
    /// Additional function names to treat as noise (extends the built-in list).
    #[serde(default)]
    pub noise: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct DefaultSettings {
    /// Default traversal depth for blast-radius/callers/calls.
    pub depth: Option<usize>,
}

const CONFIG_FILE_NAME: &str = ".rscope.toml";
const ENV_FILE_NAME: &str = ".env";

/// Resolve project context using the priority chain.
///
/// 1. `explicit_root` (--root arg or MCP tool param)
/// 2. `.env` file in `from_dir` with `RSCOPE_PROJECT_ROOT`
/// 3. `.rscope.toml` walk-up from `from_dir` (sentinel — NOT .git)
/// 4. `from_dir` as-is
///
/// `from_dir` defaults to CWD when `None`. Pass explicitly in tests
/// to avoid process-global `set_current_dir` races.
///
/// Never uses `.git` or `Cargo.toml` for root detection.
pub fn resolve_context(
    explicit_root: Option<&Path>,
    from_dir: Option<&Path>,
) -> Result<ProjectContext, RscopeError> {
    // 1. Explicit root argument
    if let Some(root) = explicit_root {
        let root = validate_root_dir(root.to_path_buf())?;
        let config = load_config(&root)?;
        return Ok(ProjectContext { root, config });
    }

    let cwd = match from_dir {
        Some(d) => d.to_path_buf(),
        None => std::env::current_dir().map_err(|e| RscopeError::IoError {
            path: ".".to_string(),
            message: format!("cannot determine CWD: {e}"),
        })?,
    };

    // 2. .env file in from_dir
    if let Some(root) = read_env_root(&cwd) {
        let root = validate_root_dir(PathBuf::from(root))?;
        let config = load_config(&root)?;
        return Ok(ProjectContext { root, config });
    }

    // 3. .rscope.toml walk-up from from_dir
    if let Some((root, config)) = find_config_walkup(&cwd)? {
        return Ok(ProjectContext {
            root,
            config: Some(config),
        });
    }

    // 4. from_dir as-is — no inference, no walk-up
    Ok(ProjectContext {
        root: validate_root_dir(cwd)?,
        config: None,
    })
}

/// Read `RSCOPE_PROJECT_ROOT` from a `.env` file in the given directory.
fn read_env_root(dir: &Path) -> Option<String> {
    let env_path = dir.join(ENV_FILE_NAME);
    if !env_path.is_file() {
        return None;
    }

    // Parse .env file looking for RSCOPE_PROJECT_ROOT=...
    let content = std::fs::read_to_string(&env_path).ok()?;
    for line in content.lines() {
        let line = line.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if let Some(value) = line.strip_prefix("RSCOPE_PROJECT_ROOT=") {
            let value = value.trim().trim_matches('"').trim_matches('\'');
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// Walk up from `start` looking for `.rscope.toml`. Returns (parent_dir, parsed_config).
fn find_config_walkup(start: &Path) -> Result<Option<(PathBuf, RscopeConfig)>, RscopeError> {
    let mut dir = start;
    loop {
        let config_path = dir.join(CONFIG_FILE_NAME);
        if config_path.is_file() {
            let config = parse_config_file(&config_path)?;
            return Ok(Some((dir.to_path_buf(), config)));
        }
        match dir.parent() {
            Some(parent) => dir = parent,
            None => return Ok(None),
        }
    }
}

/// Parse a `.rscope.toml` file into `RscopeConfig`.
fn parse_config_file(path: &Path) -> Result<RscopeConfig, RscopeError> {
    let content = std::fs::read_to_string(path).map_err(|e| RscopeError::IoError {
        path: path.display().to_string(),
        message: e.to_string(),
    })?;
    toml::from_str(&content).map_err(|e| RscopeError::ParseError {
        message: format!("invalid .rscope.toml at {}: {e}", path.display()),
    })
}

/// Load config from a directory if `.rscope.toml` exists there.
fn load_config(dir: &Path) -> Result<Option<RscopeConfig>, RscopeError> {
    let config_path = dir.join(CONFIG_FILE_NAME);
    if config_path.is_file() {
        parse_config_file(&config_path).map(Some)
    } else {
        Ok(None)
    }
}

fn validate_root_dir(root: PathBuf) -> Result<PathBuf, RscopeError> {
    if !root.exists() {
        return Err(RscopeError::FileNotFound {
            path: root.display().to_string(),
        });
    }

    if !root.is_dir() {
        return Err(RscopeError::InvalidRequest {
            message: format!(
                "resolved project root must be an existing directory: {}",
                root.display()
            ),
        });
    }

    Ok(root)
}

/// Resolve a depth parameter using explicit input, project config, then command fallback.
pub fn resolve_depth(
    explicit_depth: Option<usize>,
    config: Option<&RscopeConfig>,
    fallback: usize,
) -> usize {
    explicit_depth
        .or_else(|| config.and_then(|cfg| cfg.defaults.depth))
        .unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn resolve_with_explicit_root() {
        let dir = TempDir::new().expect("tempdir");
        let ctx = resolve_context(Some(dir.path()), None).expect("resolve");
        assert_eq!(ctx.root, dir.path());
        assert!(ctx.config.is_none());
    }

    #[test]
    fn resolve_with_explicit_root_loads_config() {
        let dir = TempDir::new().expect("tempdir");
        fs::write(dir.path().join(".rscope.toml"), "[defaults]\ndepth = 5\n").expect("write");

        let ctx = resolve_context(Some(dir.path()), None).expect("resolve");
        assert_eq!(ctx.root, dir.path());
        let config = ctx.config.expect("config should be loaded");
        assert_eq!(config.defaults.depth, Some(5));
    }

    #[test]
    fn resolve_with_dotenv() {
        let dir = TempDir::new().expect("tempdir");
        let target = TempDir::new().expect("target tempdir");

        fs::write(
            dir.path().join(".env"),
            format!("RSCOPE_PROJECT_ROOT={}\n", target.path().display()),
        )
        .expect("write .env");

        let ctx = resolve_context(None, Some(dir.path())).expect("resolve");
        assert_eq!(ctx.root, target.path().to_path_buf());
    }

    #[test]
    fn resolve_with_toml_walkup() {
        let dir = TempDir::new().expect("tempdir");
        let sub = dir.path().join("a").join("b").join("c");
        fs::create_dir_all(&sub).expect("mkdir");

        fs::write(
            dir.path().join(".rscope.toml"),
            "[project]\nlanguages = [\"rust\"]\n",
        )
        .expect("write config");

        let ctx = resolve_context(None, Some(&sub)).expect("resolve");
        assert_eq!(ctx.root, dir.path().to_path_buf());
        let config = ctx.config.expect("config from walkup");
        assert_eq!(config.project.languages, Some(vec!["rust".to_string()]));
    }

    #[test]
    fn resolve_cwd_fallback() {
        let dir = TempDir::new().expect("tempdir");

        let ctx = resolve_context(None, Some(dir.path())).expect("resolve");
        assert_eq!(ctx.root, dir.path().to_path_buf());
        assert!(ctx.config.is_none());
    }

    #[test]
    fn configured_depth_overrides_command_fallbacks() {
        let config = RscopeConfig {
            defaults: DefaultSettings { depth: Some(7) },
            ..RscopeConfig::default()
        };

        assert_eq!(resolve_depth(None, Some(&config), 3), 7);
        assert_eq!(resolve_depth(Some(9), Some(&config), 3), 9);
        assert_eq!(resolve_depth(None, None, 3), 3);
    }

    #[test]
    fn resolve_ignores_git() {
        let dir = TempDir::new().expect("tempdir");
        let sub = dir.path().join("sub");
        fs::create_dir_all(&sub).expect("mkdir");

        // Create .git + Cargo.toml in parent — both should be ignored
        fs::create_dir_all(dir.path().join(".git")).expect("mkdir .git");
        fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname = \"test\"\n",
        )
        .expect("write Cargo.toml");

        let ctx = resolve_context(None, Some(&sub)).expect("resolve");
        // Should be from_dir (sub), NOT the parent with .git
        assert_eq!(ctx.root, sub);
        assert!(ctx.config.is_none());
    }

    #[test]
    fn resolve_toml_parses_full_config() {
        let dir = TempDir::new().expect("tempdir");
        fs::write(
            dir.path().join(".rscope.toml"),
            r#"
[project]
languages = ["rust", "python"]
exclude = ["vendor", "generated"]

[filter]
noise = ["my_macro", "internal_helper"]

[defaults]
depth = 7
"#,
        )
        .expect("write");

        let ctx = resolve_context(Some(dir.path()), None).expect("resolve");
        let config = ctx.config.expect("should have config");

        assert_eq!(
            config.project.languages,
            Some(vec!["rust".to_string(), "python".to_string()])
        );
        assert_eq!(config.project.exclude, vec!["vendor", "generated"]);
        assert_eq!(config.filter.noise, vec!["my_macro", "internal_helper"]);
        assert_eq!(config.defaults.depth, Some(7));
    }

    #[test]
    fn resolve_env_overrides_toml_walkup() {
        let env_dir = TempDir::new().expect("tempdir");
        let cwd_dir = TempDir::new().expect("tempdir");

        // .env in cwd_dir pointing to env_dir
        fs::write(
            cwd_dir.path().join(".env"),
            format!("RSCOPE_PROJECT_ROOT={}\n", env_dir.path().display()),
        )
        .expect("write");

        let ctx = resolve_context(None, Some(cwd_dir.path())).expect("resolve");
        assert_eq!(ctx.root, env_dir.path().to_path_buf());
    }

    #[test]
    fn resolve_explicit_root_overrides_everything() {
        let explicit = TempDir::new().expect("tempdir");
        let env_dir = TempDir::new().expect("tempdir");
        let cwd_dir = TempDir::new().expect("tempdir");

        fs::write(
            cwd_dir.path().join(".env"),
            format!("RSCOPE_PROJECT_ROOT={}\n", env_dir.path().display()),
        )
        .expect("write");

        // Explicit root wins even when .env is present
        let ctx = resolve_context(Some(explicit.path()), Some(cwd_dir.path())).expect("resolve");
        assert_eq!(ctx.root, explicit.path().to_path_buf());
    }

    #[test]
    fn resolve_explicit_root_errors_on_invalid_config() {
        let dir = TempDir::new().expect("tempdir");
        fs::write(dir.path().join(".rscope.toml"), "[defaults\n").expect("write invalid config");

        let err = resolve_context(Some(dir.path()), None).expect_err("invalid config should fail");
        match err {
            RscopeError::ParseError { message } => {
                assert!(message.contains(".rscope.toml"));
                assert!(message.contains(&dir.path().join(".rscope.toml").display().to_string()));
            },
            other => panic!("expected parse error, got {other:?}"),
        }
    }

    #[test]
    fn resolve_walkup_errors_on_invalid_config() {
        let dir = TempDir::new().expect("tempdir");
        let sub = dir.path().join("a").join("b");
        fs::create_dir_all(&sub).expect("mkdir");
        fs::write(dir.path().join(".rscope.toml"), "[project\n").expect("write invalid config");

        let err = resolve_context(None, Some(&sub)).expect_err("invalid config should fail");
        match err {
            RscopeError::ParseError { message } => {
                assert!(message.contains(".rscope.toml"));
                assert!(message.contains(&dir.path().join(".rscope.toml").display().to_string()));
            },
            other => panic!("expected parse error, got {other:?}"),
        }
    }

    #[test]
    fn resolve_env_root_errors_on_invalid_config() {
        let root = TempDir::new().expect("tempdir");
        let cwd = TempDir::new().expect("tempdir");
        fs::write(root.path().join(".rscope.toml"), "[filter\n").expect("write invalid config");
        fs::write(
            cwd.path().join(".env"),
            format!("RSCOPE_PROJECT_ROOT={}\n", root.path().display()),
        )
        .expect("write env");

        let err = resolve_context(None, Some(cwd.path())).expect_err("invalid config should fail");
        match err {
            RscopeError::ParseError { message } => {
                assert!(message.contains(".rscope.toml"));
                assert!(message.contains(&root.path().join(".rscope.toml").display().to_string()));
            },
            other => panic!("expected parse error, got {other:?}"),
        }
    }

    #[test]
    fn resolve_explicit_root_errors_when_directory_is_missing() {
        let dir = TempDir::new().expect("tempdir");
        let missing = dir.path().join("missing-root");

        let err = resolve_context(Some(&missing), None).expect_err("missing root should fail");
        match err {
            RscopeError::FileNotFound { path } => {
                assert_eq!(path, missing.display().to_string());
            },
            other => panic!("expected file not found, got {other:?}"),
        }
    }

    #[test]
    fn resolve_env_root_errors_when_directory_is_missing() {
        let cwd = TempDir::new().expect("tempdir");
        let missing = cwd.path().join("missing-root");
        fs::write(
            cwd.path().join(".env"),
            format!("RSCOPE_PROJECT_ROOT={}\n", missing.display()),
        )
        .expect("write env");

        let err = resolve_context(None, Some(cwd.path())).expect_err("missing root should fail");
        match err {
            RscopeError::FileNotFound { path } => {
                assert_eq!(path, missing.display().to_string());
            },
            other => panic!("expected file not found, got {other:?}"),
        }
    }

    #[test]
    fn resolve_explicit_root_errors_when_path_is_a_file() {
        let dir = TempDir::new().expect("tempdir");
        let file_path = dir.path().join("root.txt");
        fs::write(&file_path, "not a directory").expect("write file");

        let err = resolve_context(Some(&file_path), None).expect_err("file root should fail");
        match err {
            RscopeError::InvalidRequest { message } => {
                assert!(message.contains("directory"));
                assert!(message.contains(&file_path.display().to_string()));
            },
            other => panic!("expected invalid request, got {other:?}"),
        }
    }
}
