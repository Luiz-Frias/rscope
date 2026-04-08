use rscope_core::context::RscopeConfig;

pub const BLAST_RADIUS_DEPTH: usize = 3;
pub const MAP_DEPTH: usize = 3;
pub const CALLERS_DEPTH: usize = 1;
pub const CALLS_DEPTH: usize = 5;

pub fn resolve_depth(
    cli_depth: Option<usize>,
    config: Option<&RscopeConfig>,
    fallback: usize,
) -> usize {
    cli_depth
        .or_else(|| config.and_then(|cfg| cfg.defaults.depth))
        .unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    use super::{BLAST_RADIUS_DEPTH, CALLERS_DEPTH, CALLS_DEPTH, MAP_DEPTH, resolve_depth};
    use rscope_core::context::{DefaultSettings, RscopeConfig};

    fn config_with_depth(depth: usize) -> RscopeConfig {
        RscopeConfig {
            defaults: DefaultSettings { depth: Some(depth) },
            ..RscopeConfig::default()
        }
    }

    #[test]
    fn explicit_cli_depth_wins_over_project_config() {
        let config = config_with_depth(7);
        assert_eq!(resolve_depth(Some(9), Some(&config), MAP_DEPTH), 9);
    }

    #[test]
    fn project_config_depth_fills_all_command_defaults() {
        let config = config_with_depth(7);

        assert_eq!(resolve_depth(None, Some(&config), BLAST_RADIUS_DEPTH), 7);
        assert_eq!(resolve_depth(None, Some(&config), MAP_DEPTH), 7);
        assert_eq!(resolve_depth(None, Some(&config), CALLERS_DEPTH), 7);
        assert_eq!(resolve_depth(None, Some(&config), CALLS_DEPTH), 7);
    }

    #[test]
    fn command_fallbacks_are_preserved_when_config_is_absent() {
        assert_eq!(resolve_depth(None, None, BLAST_RADIUS_DEPTH), 3);
        assert_eq!(resolve_depth(None, None, MAP_DEPTH), 3);
        assert_eq!(resolve_depth(None, None, CALLERS_DEPTH), 1);
        assert_eq!(resolve_depth(None, None, CALLS_DEPTH), 5);
    }
}
