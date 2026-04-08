//! rscope — AI-agent blast radius maps for Rust/Python/TS codebases.

mod cli;
mod commands;
mod defaults;
mod project;

use clap::Parser;

use cli::{Cli, Command};
use defaults::{BLAST_RADIUS_DEPTH, CALLERS_DEPTH, CALLS_DEPTH, MAP_DEPTH, resolve_depth};
use project::resolve_project_context;

fn main() {
    env_logger::init();

    let args = Cli::parse();

    let ctx = match resolve_project_context(args.root.as_deref()) {
        Ok(ctx) => ctx,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        },
    };
    let project_root = ctx.root;
    let project_config = ctx.config;
    let project_config_ref = project_config.as_ref();

    match &args.command {
        Command::BlastRadius {
            function,
            file,
            depth,
            direction,
        } => {
            commands::blast_radius::run(
                &project_root,
                project_config_ref,
                function,
                file.as_deref(),
                resolve_depth(*depth, project_config_ref, BLAST_RADIUS_DEPTH),
                *direction,
                args.format,
                args.budget,
            );
        },
        Command::Map { path, depth } => {
            commands::map::run(
                &project_root,
                project_config_ref,
                path.as_deref(),
                resolve_depth(*depth, project_config_ref, MAP_DEPTH),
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
                project_config_ref,
                function,
                file.as_deref(),
                resolve_depth(*depth, project_config_ref, CALLERS_DEPTH),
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
                project_config_ref,
                function,
                file.as_deref(),
                resolve_depth(*depth, project_config_ref, CALLS_DEPTH),
                args.format,
                args.budget,
            );
        },
    }
}
