//! Persistent CallGraph state with TTL-based cache invalidation.
//!
//! The graph is lazily initialized on first tool call and reused across
//! subsequent calls within the TTL window. Individual files are still
//! validated by mtime inside the CallGraph's FileParser cache.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rscope_core::callgraph::CallGraph;
use rscope_core::error::RscopeError;
use tokio::sync::Mutex;

/// TTL for the project-level CallGraph cache.
///
/// 30s balances freshness (agent edits files between queries) with
/// performance (avoid re-scanning for rapid-fire queries). Individual
/// file contents are still mtime-checked by the parser cache.
const CACHE_TTL: Duration = Duration::from_secs(30);

struct CacheEntry {
    graph: Option<CallGraph>,
    created_at: Option<Instant>,
}

/// Thread-safe, TTL-cached CallGraph state.
///
/// Provides `with_graph` for closure-based mutable access that handles
/// lazy initialization and TTL expiry automatically.
pub struct GraphState {
    inner: Mutex<CacheEntry>,
    project_root: PathBuf,
}

impl std::fmt::Debug for GraphState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let cached_status = match self.inner.try_lock() {
            Ok(entry) => format!("{}", entry.graph.is_some()),
            Err(_) => "<locked>".to_string(),
        };
        f.debug_struct("GraphState")
            .field("project_root", &self.project_root)
            .field("cached", &cached_status)
            .finish()
    }
}

impl GraphState {
    /// Create a new GraphState for a project root directory.
    pub fn new(project_root: PathBuf) -> Self {
        Self {
            inner: Mutex::new(CacheEntry {
                graph: None,
                created_at: None,
            }),
            project_root,
        }
    }

    /// The project root this state is bound to.
    pub fn project_root(&self) -> &Path {
        &self.project_root
    }

    /// Run a closure with mutable access to the CallGraph.
    ///
    /// Lazily initializes the graph on first call. Rebuilds if TTL expired.
    /// Blocking I/O (CallGraph initialization) is performed outside the mutex
    /// via tokio::task::spawn_blocking.
    pub async fn with_graph<F, R>(&self, f: F) -> Result<R, RscopeError>
    where
        F: FnOnce(&mut CallGraph) -> Result<R, RscopeError>,
    {
        let mut entry = self.inner.lock().await;

        let stale = entry
            .created_at
            .map(|t| t.elapsed() > CACHE_TTL)
            .unwrap_or(true);

        if stale || entry.graph.is_none() {
            log::info!(
                "initializing CallGraph for {} (stale={})",
                self.project_root.display(),
                stale
            );
            let project_root = self.project_root.clone();
            drop(entry); // Release lock before blocking I/O

            let graph = tokio::task::spawn_blocking(move || {
                CallGraph::new(project_root)
            })
            .await
            .map_err(|e| RscopeError::InvalidRequest {
                message: format!("failed to spawn blocking task: {e}"),
            })?;

            // Re-acquire lock to store the graph
            let mut entry = self.inner.lock().await;
            entry.graph = Some(graph);
            entry.created_at = Some(Instant::now());
        }

        let graph = entry.graph.as_mut().ok_or_else(|| RscopeError::InvalidRequest {
            message: "graph unexpectedly None after initialization".to_string(),
        })?;

        f(graph)
    }

    /// Force-invalidate the cache. Next `with_graph` call will rebuild.
    pub async fn invalidate(&self) -> Result<(), RscopeError> {
        let mut entry = self.inner.lock().await;
        entry.graph = None;
        entry.created_at = None;
        log::info!("CallGraph cache invalidated");
        Ok(())
    }
}