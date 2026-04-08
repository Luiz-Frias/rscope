//! CLI argument definitions using clap derive.

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(
    name = "rscope",
    about = "AI-agent blast radius maps for Rust/Python/TS codebases",
    version
)]
pub struct Cli {
    /// Project root (auto-detected via .git if omitted).
    #[arg(long, global = true)]
    pub root: Option<PathBuf>,

    /// Output format.
    #[arg(long, global = true, default_value = "text")]
    pub format: Format,

    /// Token budget for output truncation (approximate).
    #[arg(long, global = true)]
    pub budget: Option<usize>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Compute blast radius for a function.
    BlastRadius {
        /// Function name (e.g., "process_data" or "Foo::new").
        #[arg(long = "fn")]
        function: String,

        /// File path to disambiguate (optional).
        #[arg(long)]
        file: Option<PathBuf>,

        /// Max traversal depth. Uses project config when omitted.
        #[arg(long)]
        depth: Option<usize>,

        /// Direction: both, callers, callees.
        #[arg(long, default_value = "both")]
        direction: DirectionArg,
    },

    /// Generate module landscape map.
    Map {
        /// Directory to map (defaults to project root).
        path: Option<PathBuf>,

        /// Module depth to render. Uses project config when omitted.
        #[arg(long)]
        depth: Option<usize>,
    },

    /// Find callers of a function (reverse lookup).
    Callers {
        /// Function name.
        #[arg(long = "fn")]
        function: String,

        /// File path to disambiguate.
        #[arg(long)]
        file: Option<PathBuf>,

        /// Recursive depth (1 = direct callers only). Uses project config when omitted.
        #[arg(long)]
        depth: Option<usize>,

        /// Show nested call chain tree (entry point → ... → target).
        #[arg(long)]
        tree: bool,
    },

    /// Forward call tree from a function.
    Calls {
        /// Function name.
        #[arg(long = "fn")]
        function: String,

        /// File path to disambiguate.
        #[arg(long)]
        file: Option<PathBuf>,

        /// Max traversal depth. Uses project config when omitted.
        #[arg(long)]
        depth: Option<usize>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Format {
    Text,
    Json,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum DirectionArg {
    Both,
    Callers,
    Callees,
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::{Cli, Command};

    #[test]
    fn map_depth_is_none_when_flag_is_omitted() {
        let cli = Cli::parse_from(["rscope", "map"]);

        match cli.command {
            Command::Map { depth, .. } => assert_eq!(depth, None),
            _ => panic!("expected map command"),
        }
    }

    #[test]
    fn calls_depth_parses_explicit_flag() {
        let cli = Cli::parse_from(["rscope", "calls", "--fn", "main", "--depth", "8"]);

        match cli.command {
            Command::Calls { depth, .. } => assert_eq!(depth, Some(8)),
            _ => panic!("expected calls command"),
        }
    }
}
