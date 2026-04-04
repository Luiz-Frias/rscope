//! RscopeService — MCP server with persistent CallGraph state.

use std::sync::Arc;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{ServerCapabilities, ServerInfo};
use rmcp::{schemars, tool, tool_handler, tool_router, ServerHandler};
use serde::Deserialize;

use rscope_format::types::Direction;

use crate::state::GraphState;
use crate::tools;

// ---------------------------------------------------------------------------
// Parameter structs (schemars + serde for MCP schema generation)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BlastRadiusParams {
    #[schemars(description = "Function name (e.g. 'compute_recall' or 'Foo::new')")]
    pub function: String,
    #[schemars(description = "Source file path to disambiguate. Auto-scans project if omitted.")]
    pub file: Option<String>,
    #[schemars(description = "Max traversal depth (default: 3)")]
    pub depth: Option<u32>,
    #[schemars(description = "Direction: 'both', 'callers', or 'callees' (default: 'both')")]
    pub direction: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SymbolQueryParams {
    #[schemars(description = "Function name")]
    pub function: String,
    #[schemars(description = "Source file path to disambiguate")]
    pub file: Option<String>,
    #[schemars(description = "Max traversal depth")]
    pub depth: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct MapParams {
    #[schemars(description = "Directory path to map (defaults to project root)")]
    pub path: Option<String>,
    #[schemars(description = "Module depth to render (default: 3)")]
    pub depth: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TraceDataParams {
    #[schemars(description = "Function containing the expression to trace")]
    pub function: String,
    #[schemars(description = "Expression or variable name to track")]
    pub expression: String,
    #[schemars(description = "Source file path to disambiguate")]
    pub file: Option<String>,
    #[schemars(description = "Max cross-file hop depth (default: 5)")]
    pub depth: Option<u32>,
}

// ---------------------------------------------------------------------------
// Service
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct RscopeService {
    state: Arc<GraphState>,
    tool_router: ToolRouter<Self>,
}

impl RscopeService {
    pub fn new(state: Arc<GraphState>) -> Self {
        Self {
            state,
            tool_router: Self::tool_router(),
        }
    }
}

#[tool_router]
impl RscopeService {
    #[tool(description = "Compute the blast radius of a function: who calls it (callers) and what it calls (callees), transitively. Returns structured text showing callers, callees, signature, and files touched. Use this before refactoring to understand scope of impact.")]
    fn blast_radius(
        &self,
        Parameters(params): Parameters<BlastRadiusParams>,
    ) -> String {
        let depth = params.depth.unwrap_or(3) as usize;
        let dir = match params.direction.as_deref() {
            Some("callers") => Direction::CallersOnly,
            Some("callees") => Direction::CalleesOnly,
            _ => Direction::Both,
        };

        // Phase 1: resolve file OUTSIDE the mutex (expensive I/O)
        let target_file = match tools::resolve_target_file(
            self.state.project_root(),
            &params.function,
            params.file.as_deref(),
        ) {
            Ok(f) => f,
            Err(e) => return format!("rscope error [{}]: {e}", e.code()),
        };

        // Phase 2: graph operations INSIDE the mutex (fast, CPU-bound)
        match self.state.with_graph(|graph| {
            tools::blast_radius::execute(graph, &params.function, &target_file, depth, dir)
        }) {
            Ok(text) => text,
            Err(e) => format!("rscope error [{}]: {e}", e.code()),
        }
    }

    #[tool(description = "Find all callers of a function (reverse lookup). Returns AI-optimized text with callers grouped by file.")]
    fn callers(
        &self,
        Parameters(params): Parameters<SymbolQueryParams>,
    ) -> String {
        let depth = params.depth.unwrap_or(1) as usize;

        let target_file = match tools::resolve_target_file(
            self.state.project_root(),
            &params.function,
            params.file.as_deref(),
        ) {
            Ok(f) => f,
            Err(e) => return format!("rscope error [{}]: {e}", e.code()),
        };

        match self.state.with_graph(|graph| {
            tools::callers::execute(graph, &params.function, &target_file, depth)
        }) {
            Ok(text) => text,
            Err(e) => format!("rscope error [{}]: {e}", e.code()),
        }
    }

    #[tool(description = "Forward call tree: what does this function call? Returns AI-optimized text with recursive call hierarchy.")]
    fn calls(
        &self,
        Parameters(params): Parameters<SymbolQueryParams>,
    ) -> String {
        let depth = params.depth.unwrap_or(5) as usize;

        let target_file = match tools::resolve_target_file(
            self.state.project_root(),
            &params.function,
            params.file.as_deref(),
        ) {
            Ok(f) => f,
            Err(e) => return format!("rscope error [{}]: {e}", e.code()),
        };

        match self.state.with_graph(|graph| {
            tools::calls::execute(graph, &params.function, &target_file, depth)
        }) {
            Ok(text) => text,
            Err(e) => format!("rscope error [{}]: {e}", e.code()),
        }
    }

    #[tool(description = "Generate module landscape map showing structural overview with public functions, modules, and cross-module dependency edges.")]
    fn map(
        &self,
        Parameters(params): Parameters<MapParams>,
    ) -> String {
        let root = params.path
            .as_deref()
            .unwrap_or_else(|| self.state.project_root().to_str().unwrap_or("."));
        let depth = params.depth.unwrap_or(3) as usize;

        match tools::map::execute(root, depth) {
            Ok(text) => text,
            Err(e) => format!("rscope error [{}]: {e}", e.code()),
        }
    }

    #[tool(description = "Impact analysis: enriched callers with signatures, entry point status, call site source lines, and parameter names. More detailed than 'callers'.")]
    fn impact(
        &self,
        Parameters(params): Parameters<SymbolQueryParams>,
    ) -> String {
        let depth = params.depth.unwrap_or(5) as usize;

        let target_file = match tools::resolve_target_file(
            self.state.project_root(),
            &params.function,
            params.file.as_deref(),
        ) {
            Ok(f) => f,
            Err(e) => return format!("rscope error [{}]: {e}", e.code()),
        };

        match self.state.with_graph(|graph| {
            tools::impact::execute(graph, &params.function, &target_file, depth)
        }) {
            Ok(text) => text,
            Err(e) => format!("rscope error [{}]: {e}", e.code()),
        }
    }

    #[tool(description = "Trace how a variable/expression flows through assignments and function calls across files. Useful for understanding data dependencies.")]
    fn trace_data(
        &self,
        Parameters(params): Parameters<TraceDataParams>,
    ) -> String {
        let depth = params.depth.unwrap_or(5) as usize;

        let target_file = match tools::resolve_target_file(
            self.state.project_root(),
            &params.function,
            params.file.as_deref(),
        ) {
            Ok(f) => f,
            Err(e) => return format!("rscope error [{}]: {e}", e.code()),
        };

        match self.state.with_graph(|graph| {
            tools::trace_data::execute(
                graph,
                &params.function,
                &params.expression,
                &target_file,
                depth,
            )
        }) {
            Ok(text) => text,
            Err(e) => format!("rscope error [{}]: {e}", e.code()),
        }
    }
}

#[tool_handler]
impl ServerHandler for RscopeService {
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions("rscope: AI-agent blast radius maps for Rust/Python/TS codebases. Use blast_radius as the primary tool before refactoring.")
    }
}
