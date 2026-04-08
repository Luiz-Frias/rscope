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

use service::RscopeService;
use state::GraphState;

fn main() {
    env_logger::init();

    let explicit_root = parse_root_arg();
    let ctx =
        rscope_core::context::resolve_context(explicit_root.as_deref(), None).unwrap_or_else(|e| {
            eprintln!("rscope-mcp: failed to resolve project root: {e}");
            std::process::exit(1);
        });

    log::info!("rscope-mcp starting, root={}", ctx.root.display());

    let state = Arc::new(GraphState::new(ctx.root, ctx.config));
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

/// Parse --root <path> from CLI args.
fn parse_root_arg() -> Option<PathBuf> {
    let args: Vec<String> = std::env::args().collect();
    for (i, arg) in args.iter().enumerate() {
        if arg == "--root" {
            if let Some(path) = args.get(i + 1) {
                return Some(PathBuf::from(path));
            }
            eprintln!("rscope-mcp: --root requires a path argument");
            std::process::exit(1);
        }
    }
    None
}
