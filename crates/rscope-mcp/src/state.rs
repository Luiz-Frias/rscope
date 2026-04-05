//! Persistent CallGraph state with TTL-based cache invalidation.
//!
//! Uses `tokio::sync::Mutex` so lock acquisition yields the async runtime
//! instead of blocking it. CPU/IO-heavy graph work runs inside
//! `spawn_blocking` to keep the async event loop responsive.
//!
//! **Cancellation safety:** The `spawn_blocking` closure always puts the
//! graph back via `Mutex::blocking_lock()`, even if the outer future is
//! dropped mid-await. This prevents cache loss on request cancellation.
//!
//! **Multi-root:** Each project root gets its own `CacheEntry`. Roots
//! unused for >5 minutes are evicted on the next access.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

use rscope_core::callgraph::CallGraph;
use rscope_core::error::RscopeError;

/// TTL for the project-level CallGraph cache.
///
/// 30s balances freshness (agent edits files between queries) with
/// performance (avoid re-scanning for rapid-fire queries). Individual
/// file contents are still mtime-checked by the parser cache.
const CACHE_TTL: Duration = Duration::from_secs(30);

/// Roots unused for longer than this are evicted on next access.
const EVICTION_TTL: Duration = Duration::from_secs(300);

struct CacheEntry {
    graph: Option<CallGraph>,
    created_at: Option<Instant>,
    last_accessed: Instant,
}

impl CacheEntry {
    fn new() -> Self {
        Self {
            graph: None,
            created_at: None,
            last_accessed: Instant::now(),
        }
    }
}

/// Thread-safe, TTL-cached CallGraph state with multi-root support.
///
/// `with_graph` acquires the async mutex, takes the graph out, runs the
/// closure inside `spawn_blocking`, then the closure itself puts the graph
/// back (cancellation-safe).
pub struct GraphState {
    inner: Arc<Mutex<HashMap<PathBuf, CacheEntry>>>,
    default_root: PathBuf,
}

impl std::fmt::Debug for GraphState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let root_count = match self.inner.try_lock() {
            Ok(map) => Some(map.len()),
            Err(_) => None,
        };
        f.debug_struct("GraphState")
            .field("default_root", &self.default_root)
            .field("root_count", &root_count)
            .finish()
    }
}

impl GraphState {
    /// Create a new `GraphState` with a default project root directory.
    pub fn new(default_root: PathBuf) -> Self {
        Self {
            inner: Arc::new(Mutex::new(HashMap::new())),
            default_root,
        }
    }

    /// The default project root this state is bound to.
    pub fn project_root(&self) -> &Path {
        &self.default_root
    }

    /// Run a closure with mutable access to the CallGraph for a given root.
    ///
    /// 1. Acquires the async mutex (yields runtime while waiting)
    /// 2. Evicts stale roots (unused >5 min)
    /// 3. Finds or creates CacheEntry for `root`, checks TTL
    /// 4. Takes the graph out of the cache
    /// 5. Drops the lock (runtime is free)
    /// 6. Runs the closure in `spawn_blocking` (off the async thread)
    /// 7. The closure puts the graph back via `blocking_lock()` — this
    ///    happens even if the outer future is cancelled (cancellation-safe)
    pub async fn with_graph<F, R>(&self, root: &Path, f: F) -> Result<R, RscopeError>
    where
        F: FnOnce(&mut CallGraph) -> Result<R, RscopeError> + Send + 'static,
        R: Send + 'static,
    {
        let root = root.to_path_buf();

        // Phase 1: acquire lock, evict stale roots, check TTL, take graph out
        let graph = {
            let mut map = self.inner.lock().await;

            // Evict roots unused for >5 minutes
            map.retain(|_, entry| entry.last_accessed.elapsed() < EVICTION_TTL);

            let entry = map.entry(root.clone()).or_insert_with(CacheEntry::new);
            entry.last_accessed = Instant::now();

            let stale = entry
                .created_at
                .map(|t| t.elapsed() > CACHE_TTL)
                .unwrap_or(true);

            if stale || entry.graph.is_none() {
                log::info!(
                    "initializing CallGraph for {} (stale={})",
                    root.display(),
                    stale
                );
                entry.graph = Some(CallGraph::new(root.clone()));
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
        // The closure captures `inner` Arc + root so it can put the graph back
        // even if the outer future is cancelled.
        let inner = Arc::clone(&self.inner);

        tokio::task::spawn_blocking(move || {
            let mut graph = graph;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut graph)));

            // ALWAYS put the graph back — this is the cancellation safety guarantee.
            // blocking_lock() is safe here: we're on a threadpool thread, not the
            // async runtime. The lock is typically uncontended since the outer
            // future already dropped its guard.
            let mut map = inner.blocking_lock();
            if let Some(entry) = map.get_mut(&root) {
                entry.graph = Some(graph);
            } else {
                // Root was evicted while we were running — re-insert.
                let mut entry = CacheEntry::new();
                entry.graph = Some(graph);
                entry.created_at = Some(Instant::now());
                map.insert(root, entry);
            }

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

    /// Force-invalidate the cache for a specific root. Next `with_graph`
    /// call for that root will rebuild.
    pub async fn invalidate(&self, root: &Path) -> Result<(), RscopeError> {
        let mut map = self.inner.lock().await;
        if let Some(entry) = map.get_mut(root) {
            entry.graph = None;
            entry.created_at = None;
            log::info!("CallGraph cache invalidated for {}", root.display());
        }
        Ok(())
    }

    /// Force-invalidate the cache for the default root.
    pub async fn invalidate_default(&self) -> Result<(), RscopeError> {
        self.invalidate(&self.default_root.clone()).await
    }
}
