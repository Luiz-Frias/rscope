//! rscope — AI-agent blast radius maps for Rust/Python/TS codebases.

mod cli;
mod commands;
mod project;

use clap::Parser;

use cli::{Cli, Command};
use project::detect_project_root;

fn main() {
    env_logger::init();

    let args = Cli::parse();

    let project_root = match detect_project_root(args.root.as_deref()) {
        Ok(root) => root,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        },
    };

    match &args.command {
        Command::BlastRadius {
            function,
            file,
            depth,
            direction,
        } => {
            commands::blast_radius::run(
                &project_root,
                function,
                file.as_deref(),
                *depth,
                *direction,
                args.format,
                args.budget,
            );
        },
        Command::Map { path, depth } => {
            commands::map::run(
                &project_root,
                path.as_deref(),
                *depth,
                args.format,
                args.budget,
            );
        },
        Command::Callers {
            function,
            file,
            depth,
            tree,
        } => {
            commands::callers::run(
                &project_root,
                function,
                file.as_deref(),
                *depth,
                *tree,
                args.format,
                args.budget,
            );
        },
        Command::Calls {
            function,
            file,
            depth,
        } => {
            commands::calls::run(
                &project_root,
                function,
                file.as_deref(),
                *depth,
                args.format,
                args.budget,
            );
        },
    }
}
