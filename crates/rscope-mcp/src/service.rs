//! RscopeService — MCP server with persistent CallGraph state.

use std::sync::Arc;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{ServerCapabilities, ServerInfo};
use rmcp::{ServerHandler, schemars, tool, tool_handler, tool_router};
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
    #[tool(
        description = "Compute the blast radius of a function: who calls it (callers) and what it calls (callees), transitively. Returns structured text showing callers, callees, signature, and files touched. Use this before refactoring to understand scope of impact."
    )]
    async fn blast_radius(&self, Parameters(params): Parameters<BlastRadiusParams>) -> String {
        let depth = self.state.resolve_depth(params.depth, 3);
        let dir = match params.direction.as_deref() {
            Some("callers") => Direction::CallersOnly,
            Some("callees") => Direction::CalleesOnly,
            Some("both") | None => Direction::Both,
            Some(other) => {
                return format!(
                    "rscope error: invalid direction '{other}', expected 'both', 'callers', or 'callees'"
                );
            },
        };

        // Clone into owned values for the 'static + Send closure
        let function = params.function.clone();
        let file = params.file.clone();
        let noise_filter = self.state.noise_filter().clone();

        match self
            .state
            .with_graph(move |graph| {
                let target = tools::resolve_target_file(graph, &function, file.as_deref())?;
                tools::blast_radius::execute(graph, &function, &target, depth, dir, &noise_filter)
            })
            .await
        {
            Ok(text) => text,
            Err(e) => format!("rscope error [{}]: {e}", e.code()),
        }
    }

    #[tool(
        description = "Find all callers of a function (reverse lookup). Returns AI-optimized text with callers grouped by file."
    )]
    async fn callers(&self, Parameters(params): Parameters<SymbolQueryParams>) -> String {
        let depth = self.state.resolve_depth(params.depth, 1);
        let function = params.function.clone();
        let file = params.file.clone();

        match self
            .state
            .with_graph(move |graph| {
                let target = tools::resolve_target_file(graph, &function, file.as_deref())?;
                tools::callers::execute(graph, &function, &target, depth)
            })
            .await
        {
            Ok(text) => text,
            Err(e) => format!("rscope error [{}]: {e}", e.code()),
        }
    }

    #[tool(
        description = "Forward call tree: what does this function call? Returns AI-optimized text with recursive call hierarchy."
    )]
    async fn calls(&self, Parameters(params): Parameters<SymbolQueryParams>) -> String {
        let depth = self.state.resolve_depth(params.depth, 5);
        let function = params.function.clone();
        let file = params.file.clone();
        let noise_filter = self.state.noise_filter().clone();

        match self
            .state
            .with_graph(move |graph| {
                let target = tools::resolve_target_file(graph, &function, file.as_deref())?;
                tools::calls::execute(graph, &function, &target, depth, &noise_filter)
            })
            .await
        {
            Ok(text) => text,
            Err(e) => format!("rscope error [{}]: {e}", e.code()),
        }
    }

    #[tool(
        description = "Generate module landscape map showing structural overview with public functions, modules, and cross-module dependency edges."
    )]
    fn map(&self, Parameters(params): Parameters<MapParams>) -> String {
        let root = match params.path.as_deref() {
            Some(p) => p,
            None => match self.state.project_root().to_str() {
                Some(s) => s,
                None => return "rscope error: project root path is not valid UTF-8".to_string(),
            },
        };
        let depth = self.state.resolve_depth(params.depth, 3);

        match tools::map::execute(root, depth, self.state.project_settings()) {
            Ok(text) => text,
            Err(e) => format!("rscope error [{}]: {e}", e.code()),
        }
    }

    #[tool(
        description = "Impact analysis: enriched callers with signatures, entry point status, call site source lines, and parameter names. More detailed than 'callers'."
    )]
    async fn impact(&self, Parameters(params): Parameters<SymbolQueryParams>) -> String {
        let depth = self.state.resolve_depth(params.depth, 5);
        let function = params.function.clone();
        let file = params.file.clone();

        match self
            .state
            .with_graph(move |graph| {
                let target = tools::resolve_target_file(graph, &function, file.as_deref())?;
                tools::impact::execute(graph, &function, &target, depth)
            })
            .await
        {
            Ok(text) => text,
            Err(e) => format!("rscope error [{}]: {e}", e.code()),
        }
    }

    #[tool(
        description = "Trace how a variable/expression flows through assignments and function calls across files. Useful for understanding data dependencies."
    )]
    async fn trace_data(&self, Parameters(params): Parameters<TraceDataParams>) -> String {
        let depth = self.state.resolve_depth(params.depth, 5);
        let function = params.function.clone();
        let expression = params.expression.clone();
        let file = params.file.clone();

        match self
            .state
            .with_graph(move |graph| {
                let target = tools::resolve_target_file(graph, &function, file.as_deref())?;
                tools::trace_data::execute(graph, &function, &expression, &target, depth)
            })
            .await
        {
            Ok(text) => text,
            Err(e) => format!("rscope error [{}]: {e}", e.code()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use rmcp::handler::server::wrapper::Parameters;
    use tempfile::tempdir;

    use super::{MapParams, RscopeService};
    use crate::state::GraphState;

    #[test]
    fn map_uses_project_config_depth_when_param_is_omitted() {
        let dir = tempdir().expect("tempdir");
        fs::create_dir_all(dir.path().join("src")).expect("mkdir");
        fs::write(dir.path().join("src/lib.rs"), "pub fn top() {}\n").expect("write source");

        let config = rscope_core::context::RscopeConfig {
            defaults: rscope_core::context::DefaultSettings { depth: Some(7) },
            ..rscope_core::context::RscopeConfig::default()
        };
        let state = Arc::new(GraphState::new(dir.path().to_path_buf(), Some(config)));
        let service = RscopeService::new(state);

        let output = service.map(Parameters(MapParams {
            path: None,
            depth: None,
        }));

        assert!(
            output.contains("depth: 7"),
            "stdout did not contain configured depth:\n{output}"
        );
    }
}

#[tool_handler]
impl ServerHandler for RscopeService {
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions("rscope: AI-agent blast radius maps for Rust/Python/TS codebases. Use blast_radius as the primary tool before refactoring.")
    }
}
