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

    let project_root = detect_project_root();

    log::info!("rscope-mcp starting, root={}", project_root.display());

    let state = Arc::new(GraphState::new(project_root));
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

/// Detect project root via CLI args, env var, or CWD walk-up.
fn detect_project_root() -> PathBuf {
    // 1. CLI arg: --root <path>
    let args: Vec<String> = std::env::args().collect();
    for (i, arg) in args.iter().enumerate() {
        if arg == "--root" {
            if let Some(path) = args.get(i + 1) {
                let p = PathBuf::from(path);
                if p.is_dir() {
                    return p;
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

    // 2. Env var
    if let Ok(root) = std::env::var("RSCOPE_PROJECT_ROOT") {
        let p = PathBuf::from(&root);
        if p.is_dir() {
            return p;
        }
        eprintln!("rscope-mcp: RSCOPE_PROJECT_ROOT is not a directory: {root}");
        std::process::exit(1);
    }

    // 3. CWD walk-up
    if let Ok(cwd) = std::env::current_dir() {
        let mut dir = cwd.as_path();
        loop {
            if dir.join(".git").exists() || dir.join("Cargo.toml").exists() {
                return dir.to_path_buf();
            }
            match dir.parent() {
                Some(parent) => dir = parent,
                None => break,
            }
        }
        return cwd;
    }

    PathBuf::from(".")
}
