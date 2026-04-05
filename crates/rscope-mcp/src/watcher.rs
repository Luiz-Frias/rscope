//! File watcher: invalidates the CallGraph cache when source files change.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use notify::{Event, RecursiveMode, Watcher};
use tokio::sync::mpsc;

use crate::state::GraphState;

const DEBOUNCE: Duration = Duration::from_millis(200);

const SOURCE_EXTENSIONS: &[&str] = &["rs", "py", "ts", "tsx", "js", "jsx"];

fn is_source_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| SOURCE_EXTENSIONS.contains(&ext))
}

/// Spawn a background task that watches for source file changes
/// and invalidates the graph cache when they occur.
pub fn spawn(state: Arc<GraphState>) {
    let root = state.project_root().to_path_buf();

    // Bridge notify's sync callback -> tokio via mpsc
    let (tx, mut rx) = mpsc::channel::<()>(1);

    let watcher_result = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
        if let Ok(event) = res {
            let dominated = event.paths.iter().any(|p| is_source_file(p));
            if dominated {
                let _ = tx.try_send(());
            }
        }
    });

    let mut watcher = match watcher_result {
        Ok(w) => w,
        Err(e) => {
            log::warn!("file watcher failed to start: {e}");
            return;
        },
    };

    if let Err(e) = watcher.watch(&root, RecursiveMode::Recursive) {
        log::warn!("file watcher failed to watch {}: {e}", root.display());
        return;
    }

    tokio::spawn(async move {
        let _watcher = watcher; // keep alive
        loop {
            // Wait for a change notification
            if rx.recv().await.is_none() {
                break; // channel closed
            }
            // Debounce: drain any rapid-fire events
            tokio::time::sleep(DEBOUNCE).await;
            while rx.try_recv().is_ok() {}

            log::info!("source files changed, invalidating graph cache");
            if let Err(e) = state.invalidate_default().await {
                log::error!("failed to invalidate graph: {e}");
            }
        }
    });
}
