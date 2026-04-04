# Changelog

All notable changes to rscope are documented here.

## [0.2.1] - 2026-04-04

### Added
- **File watcher**: auto-invalidates CallGraph cache when source files change (`.rs`, `.py`, `.ts`, `.tsx`, `.js`, `.jsx`) with 200ms debounce
- **`--tree` flag on `callers`**: opt-in hierarchical tree view via `trace_to` (entry point → ... → target) with shared-prefix collapsing

### Fixed
- **CLI `callers` + `calls` commands**: wired to core engine (were stubs printing "not yet implemented")
- **`files_touched`**: now counts target file + all files in caller/callee trees (was hardcoded 0)
- **Noise filter**: handles qualified paths (`HashMap::new`, `serde_json::from_slice`), enum variants (`Some`, `Err`), external crate prefixes (`std::`, `tokio::`), IO/process methods (`spawn`, `stdin`, `args`)
- **`map` depth**: `src/` and `lib/` directories don't consume depth levels, so `--depth 2` reaches source files in Rust workspace layouts
- **Version**: all crate versions bumped to match release tag

## [0.2.0] - 2026-04-04

### Added
- **MCP server** (`rscope-mcp`): 6 tools over stdio transport for direct AI agent integration
  - `blast_radius` — callers + callees + signature, AI-optimized text
  - `callers` — reverse lookup with file grouping
  - `calls` — forward call tree with noise filtering
  - `impact` — enriched callers with signatures, entry points, call expressions
  - `map` — module landscape with cross-module dependency edges
  - `trace_data` — data flow tracking with approximate hop markers
- **Landscape builder** (`landscape.rs`): walks directory trees, extracts symbols, counts pub functions/modules, detects cross-module import edges
- **AI-optimized text for all tools**: structured `#` headers, tree chars, `[file:line]` annotations
- **Graph-cached symbol lookup**: `CallGraph::find_symbol_file()` reuses parsed FileCallData instead of rescanning the project
- **Shared conversion utilities** (`rscope_format::convert`): `core_to_display`, `filter_noise`, `callers_to_display`, `count_files_in_tree` — single source of truth for CLI and MCP
- **Shared tree renderer** (`tree_render.rs`): `TreeRenderNode` trait deduplicates text/core_text rendering
- `From<LandscapeNode> for LandscapeEntry` conversion trait

### Changed
- **Async state management**: `tokio::sync::Mutex` + `spawn_blocking` for non-blocking graph operations
- **Cancellation safety**: `spawn_blocking` closure puts graph back via `blocking_lock()` even if outer future is cancelled
- **Panic safety**: `catch_unwind` in `spawn_blocking` preserves graph cache across closure panics
- **CallGraph::new** canonicalizes `project_root` for consistent path matching
- **Debug impl** for `GraphState` uses `try_lock()` to prevent deadlock
- `invalidate()` returns `Result<(), RscopeError>` consistent with `with_graph`

### Fixed
- `--root` without a value now errors instead of silently falling through
- Invalid `direction` values return explicit error instead of defaulting to `both`
- Non-UTF-8 project root paths return error instead of falling back to `.`
- `resolve_target_file` validates file exists and is inside project root
- `is_last` flag in call tree rendering was always `true` — now correctly tracks sibling position
- `DataFlowHopInfo` now includes `approximate` field for destructuring/spread/unresolved hops
- MCP `blast_radius` includes target file in `files_touched` count
- Removed invalid doc-tests on private `landscape.rs` functions
- `.mcp.json` removed from tracking, added to `.gitignore`

## [0.1.0] - 2026-04-04

### Added
- Initial release: 3-crate workspace extracted from [aft](https://github.com/cortexkit/aft) (MIT)
- `rscope-core`: call graph engine, tree-sitter parsing, Rust module resolver
- `rscope-format`: AI-optimized text + JSON formatters with token budgeting
- `rscope-cli`: clap CLI with `blast-radius`, `map`, `callers`, `calls` subcommands
- Stdlib noise filter (~130 receiver methods)
- Rust module resolution (`crate::`, `self::`, `super::`)
- Multi-line signature extraction
- 133 tests
