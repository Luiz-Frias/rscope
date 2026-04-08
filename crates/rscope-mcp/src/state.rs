//! Persistent CallGraph state with TTL-based cache invalidation.
//!
//! Uses `tokio::sync::Mutex` so lock acquisition yields the async runtime
//! instead of blocking it. CPU/IO-heavy graph work runs inside
//! `spawn_blocking` to keep the async event loop responsive.
//!
//! **Cancellation safety:** The `spawn_blocking` closure always puts the
//! graph back via `Mutex::blocking_lock()`, even if the outer future is
//! dropped mid-await. This prevents cache loss on request cancellation.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

use rscope_core::callgraph::CallGraph;
use rscope_core::context::{ProjectSettings, RscopeConfig, resolve_depth};
use rscope_core::error::RscopeError;
use rscope_core::filter::NoiseFilter;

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
/// `with_graph` acquires the async mutex, takes the graph out, runs the
/// closure inside `spawn_blocking`, then the closure itself puts the graph
/// back (cancellation-safe).
pub struct GraphState {
    inner: Arc<Mutex<CacheEntry>>,
    project_root: PathBuf,
    config: Option<RscopeConfig>,
    noise_filter: NoiseFilter,
}

impl std::fmt::Debug for GraphState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let cached = match self.inner.try_lock() {
            Ok(entry) => Some(entry.graph.is_some()),
            Err(_) => None,
        };
        f.debug_struct("GraphState")
            .field("project_root", &self.project_root)
            .field("has_config", &self.config.is_some())
            .field("cached", &cached)
            .finish()
    }
}

impl GraphState {
    /// Create a new GraphState for a project root directory.
    pub fn new(project_root: PathBuf, config: Option<RscopeConfig>) -> Self {
        let noise_filter = NoiseFilter::from_config(config.as_ref());
        Self {
            inner: Arc::new(Mutex::new(CacheEntry {
                graph: None,
                created_at: None,
            })),
            project_root,
            config,
            noise_filter,
        }
    }

    /// The project root this state is bound to.
    pub fn project_root(&self) -> &Path {
        &self.project_root
    }

    pub fn project_settings(&self) -> Option<&ProjectSettings> {
        self.config.as_ref().map(|config| &config.project)
    }

    pub fn noise_filter(&self) -> &NoiseFilter {
        &self.noise_filter
    }

    pub fn resolve_depth(&self, requested_depth: Option<u32>, fallback: usize) -> usize {
        resolve_depth(
            requested_depth.map(|depth| depth as usize),
            self.config.as_ref(),
            fallback,
        )
    }

    /// Run a closure with mutable access to the CallGraph.
    ///
    /// 1. Acquires the async mutex (yields runtime while waiting)
    /// 2. Checks TTL, initializes graph if needed
    /// 3. Takes the graph out of the cache
    /// 4. Drops the lock (runtime is free)
    /// 5. Runs the closure in `spawn_blocking` (off the async thread)
    /// 6. The closure puts the graph back via `blocking_lock()` — this
    ///    happens even if the outer future is cancelled (cancellation-safe)
    pub async fn with_graph<F, R>(&self, f: F) -> Result<R, RscopeError>
    where
        F: FnOnce(&mut CallGraph) -> Result<R, RscopeError> + Send + 'static,
        R: Send + 'static,
    {
        // Phase 1: acquire lock, check TTL, take graph out
        let graph = {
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
                entry.graph = Some(CallGraph::new_with_settings(
                    self.project_root.clone(),
                    self.project_settings(),
                ));
                entry.created_at = Some(Instant::now());
            }

            entry
                .graph
                .take()
                .ok_or_else(|| RscopeError::InvalidRequest {
                    message: "graph unexpectedly None after initialization".to_string(),
                })?
        };
        // Lock is now released

        // Phase 2: run blocking work on the threadpool.
        // The closure captures `inner` Arc so it can put the graph back
        // even if the outer future is cancelled.
        let inner = Arc::clone(&self.inner);

        tokio::task::spawn_blocking(move || {
            let mut graph = graph;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut graph)));

            // ALWAYS put the graph back — this is the cancellation safety guarantee.
            // blocking_lock() is safe here: we're on a threadpool thread, not the
            // async runtime. The lock is typically uncontended since the outer
            // future already dropped its guard.
            let mut entry = inner.blocking_lock();
            entry.graph = Some(graph);

            match result {
                Ok(result) => result,
                Err(payload) => std::panic::resume_unwind(payload),
            }
        })
        .await
        .map_err(|e| RscopeError::InvalidRequest {
            message: format!("spawn_blocking panicked: {e}"),
        })?
    }

    /// Force-invalidate the cache. Next `with_graph` call will rebuild.
    ///
    /// Called by the file watcher when source files change during a session.
    pub async fn invalidate(&self) -> Result<(), RscopeError> {
        let mut entry = self.inner.lock().await;
        entry.graph = None;
        entry.created_at = None;
        log::info!("CallGraph cache invalidated");
        Ok(())
    }
}
