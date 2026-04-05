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
    /// Project root (auto-detected via .rscope.toml or .env if omitted).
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

        /// Max traversal depth.
        #[arg(long, default_value = "3")]
        depth: usize,

        /// Direction: both, callers, callees.
        #[arg(long, default_value = "both")]
        direction: DirectionArg,
    },

    /// Generate module landscape map.
    Map {
        /// Directory to map (defaults to project root).
        path: Option<PathBuf>,

        /// Module depth to render.
        #[arg(long, default_value = "3")]
        depth: usize,
    },

    /// Find callers of a function (reverse lookup).
    Callers {
        /// Function name.
        #[arg(long = "fn")]
        function: String,

        /// File path to disambiguate.
        #[arg(long)]
        file: Option<PathBuf>,

        /// Recursive depth (1 = direct callers only).
        #[arg(long, default_value = "1")]
        depth: usize,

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

        /// Max traversal depth.
        #[arg(long, default_value = "5")]
        depth: usize,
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
