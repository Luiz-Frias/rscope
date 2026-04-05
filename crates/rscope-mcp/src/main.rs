//! rscope-mcp — MCP server for AI-agent blast radius maps.
//!
//! Runs as a stdio transport MCP server. Exposes 6 tools:
//! blast_radius, callers, calls, map, impact, trace_data.

mod service;
mod state;
mod tools;
mod watcher;

use std::path::PathBuf;
use std::sync::Arc;

use rmcp::ServiceExt;

use rscope_core::context;

use service::RscopeService;
use state::GraphState;

fn main() {
    env_logger::init();

    let default_root = resolve_default_root();

    log::info!("rscope-mcp starting, root={}", default_root.display());

    let state = Arc::new(GraphState::new(default_root));
    let service = RscopeService::new(Arc::clone(&state));

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap_or_else(|e| {
            eprintln!("rscope-mcp: failed to create tokio runtime: {e}");
            std::process::exit(1);
        });

    rt.block_on(async {
        watcher::spawn(state);

        let transport = rmcp::transport::stdio();
        let server = service.serve(transport).await.unwrap_or_else(|e| {
            eprintln!("rscope-mcp: failed to start server: {e}");
            std::process::exit(1);
        });

        log::info!("rscope-mcp server running on stdio");

        if let Err(e) = server.waiting().await {
            log::error!("rscope-mcp server error: {e}");
        }
    });
}

/// Resolve the default project root at server startup.
///
/// Uses `context::resolve_context` with an explicit root from CLI args,
/// falling back to the standard context resolution chain (.env, .rscope.toml
/// walk-up, CWD). Never uses .git or Cargo.toml detection.
fn resolve_default_root() -> PathBuf {
    // Parse --root <path> from CLI args
    let explicit_root = parse_root_arg();

    match context::resolve_context(explicit_root.as_deref(), None) {
        Ok(ctx) => ctx.root,
        Err(e) => {
            eprintln!("rscope-mcp: failed to resolve project root: {e}");
            std::process::exit(1);
        },
    }
}

/// Parse `--root <path>` from CLI arguments.
fn parse_root_arg() -> Option<PathBuf> {
    let args: Vec<String> = std::env::args().collect();
    for (i, arg) in args.iter().enumerate() {
        if arg == "--root" {
            if let Some(path) = args.get(i + 1) {
                let p = PathBuf::from(path);
                if p.is_dir() {
                    return Some(p);
                }
                eprintln!(
                    "rscope-mcp: --root path is not a directory: {}",
                    p.display()
                );
                std::process::exit(1);
            }
            eprintln!("rscope-mcp: --root requires a path argument");
            std::process::exit(1);
        }
    }
    None
}
