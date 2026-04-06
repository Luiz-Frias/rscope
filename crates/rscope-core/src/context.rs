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
        let root = root.to_path_buf();
        let config = load_config(&root);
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
        let root = PathBuf::from(root);
        let config = load_config(&root);
        return Ok(ProjectContext { root, config });
    }

    // 3. .rscope.toml walk-up from from_dir
    if let Some((root, config)) = find_config_walkup(&cwd) {
        return Ok(ProjectContext {
            root,
            config: Some(config),
        });
    }

    // 4. from_dir as-is — no inference, no walk-up
    Ok(ProjectContext {
        root: cwd,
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
fn find_config_walkup(start: &Path) -> Option<(PathBuf, RscopeConfig)> {
    let mut dir = start;
    loop {
        let config_path = dir.join(CONFIG_FILE_NAME);
        if config_path.is_file() {
            let config = parse_config_file(&config_path).ok()?;
            return Some((dir.to_path_buf(), config));
        }
        dir = dir.parent()?;
    }
}

/// Parse a `.rscope.toml` file into `RscopeConfig`.
fn parse_config_file(path: &Path) -> Result<RscopeConfig, RscopeError> {
    let content = std::fs::read_to_string(path).map_err(|e| RscopeError::IoError {
        path: path.display().to_string(),
        message: e.to_string(),
    })?;
    toml::from_str(&content).map_err(|e| RscopeError::ParseError {
        message: format!("invalid .rscope.toml: {e}"),
    })
}

/// Load config from a directory if `.rscope.toml` exists there.
fn load_config(dir: &Path) -> Option<RscopeConfig> {
    let config_path = dir.join(CONFIG_FILE_NAME);
    if config_path.is_file() {
        parse_config_file(&config_path).ok()
    } else {
        None
    }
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
    fn resolve_dotenv_with_double_quoted_value() {
        let dir = TempDir::new().expect("tempdir");
        let target = TempDir::new().expect("target tempdir");

        fs::write(
            dir.path().join(".env"),
            format!(
                "RSCOPE_PROJECT_ROOT=\"{}\"\n",
                target.path().display()
            ),
        )
        .expect("write .env");

        let ctx = resolve_context(None, Some(dir.path())).expect("resolve");
        assert_eq!(ctx.root, target.path().to_path_buf());
    }

    #[test]
    fn resolve_dotenv_with_single_quoted_value() {
        let dir = TempDir::new().expect("tempdir");
        let target = TempDir::new().expect("target tempdir");

        fs::write(
            dir.path().join(".env"),
            format!(
                "RSCOPE_PROJECT_ROOT='{}'\n",
                target.path().display()
            ),
        )
        .expect("write .env");

        let ctx = resolve_context(None, Some(dir.path())).expect("resolve");
        assert_eq!(ctx.root, target.path().to_path_buf());
    }

    #[test]
    fn resolve_dotenv_ignores_comment_lines_and_blank_lines() {
        let dir = TempDir::new().expect("tempdir");
        let target = TempDir::new().expect("target tempdir");

        fs::write(
            dir.path().join(".env"),
            format!(
                "# This is a comment\n\nOTHER_VAR=something\nRSCOPE_PROJECT_ROOT={}\n",
                target.path().display()
            ),
        )
        .expect("write .env");

        let ctx = resolve_context(None, Some(dir.path())).expect("resolve");
        assert_eq!(ctx.root, target.path().to_path_buf());
    }

    #[test]
    fn resolve_dotenv_empty_value_falls_through_to_toml_walkup() {
        let dir = TempDir::new().expect("tempdir");
        let sub = dir.path().join("project");
        fs::create_dir_all(&sub).expect("mkdir");

        // .env with empty value should not use it as root
        fs::write(sub.join(".env"), "RSCOPE_PROJECT_ROOT=\n").expect("write .env");

        // .rscope.toml in sub — should be found via walkup
        fs::write(sub.join(".rscope.toml"), "[defaults]\ndepth = 3\n").expect("write config");

        let ctx = resolve_context(None, Some(&sub)).expect("resolve");
        // Should find .rscope.toml in sub since .env value was empty
        assert_eq!(ctx.root, sub);
        let config = ctx.config.expect("config from toml");
        assert_eq!(config.defaults.depth, Some(3));
    }

    #[test]
    fn resolve_dotenv_missing_key_falls_through_to_toml_walkup() {
        let dir = TempDir::new().expect("tempdir");
        let sub = dir.path().join("project");
        fs::create_dir_all(&sub).expect("mkdir");

        // .env without RSCOPE_PROJECT_ROOT key
        fs::write(sub.join(".env"), "OTHER_VAR=foo\nANOTHER=bar\n").expect("write .env");
        fs::write(sub.join(".rscope.toml"), "[defaults]\ndepth = 2\n").expect("write config");

        let ctx = resolve_context(None, Some(&sub)).expect("resolve");
        assert_eq!(ctx.root, sub);
        let config = ctx.config.expect("config from toml");
        assert_eq!(config.defaults.depth, Some(2));
    }

    #[test]
    fn resolve_invalid_toml_in_walkup_falls_through_to_cwd() {
        let dir = TempDir::new().expect("tempdir");
        let sub = dir.path().join("deep").join("project");
        fs::create_dir_all(&sub).expect("mkdir");

        // Invalid TOML in parent — find_config_walkup returns None for this path
        // (parse_config_file returns Err, and ok()? propagates None)
        fs::write(
            dir.path().join(".rscope.toml"),
            "this is [ invalid toml !!! \n",
        )
        .expect("write invalid config");

        // No valid config found → should fall through to CWD (sub)
        let ctx = resolve_context(None, Some(&sub)).expect("resolve");
        assert_eq!(ctx.root, sub);
        assert!(ctx.config.is_none());
    }

    #[test]
    fn resolve_config_default_values_when_sections_absent() {
        let dir = TempDir::new().expect("tempdir");
        // Minimal TOML with no sections — all fields should default
        fs::write(dir.path().join(".rscope.toml"), "").expect("write empty config");

        let ctx = resolve_context(Some(dir.path()), None).expect("resolve");
        let config = ctx.config.expect("config loaded from empty toml");
        assert!(config.project.languages.is_none());
        assert!(config.project.exclude.is_empty());
        assert!(config.filter.noise.is_empty());
        assert!(config.defaults.depth.is_none());
    }

    #[test]
    fn resolve_toml_walkup_stops_at_first_config_found() {
        // If .rscope.toml exists at both a child and a parent dir, should find the one
        // closest to from_dir (i.e., child takes precedence over parent).
        let dir = TempDir::new().expect("tempdir");
        let sub = dir.path().join("sub");
        fs::create_dir_all(&sub).expect("mkdir");

        // Parent config with depth=10
        fs::write(
            dir.path().join(".rscope.toml"),
            "[defaults]\ndepth = 10\n",
        )
        .expect("write parent config");

        // Child config with depth=1 — should win when starting from sub
        fs::write(sub.join(".rscope.toml"), "[defaults]\ndepth = 1\n")
            .expect("write child config");

        let ctx = resolve_context(None, Some(&sub)).expect("resolve");
        assert_eq!(ctx.root, sub);
        let config = ctx.config.expect("config");
        assert_eq!(config.defaults.depth, Some(1));
    }
}