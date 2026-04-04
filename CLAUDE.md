# rscope

AI-agent-consumable blast radius maps for Rust/Python/TS codebases.
Built on tree-sitter call graph analysis extracted from [aft](https://github.com/cortexkit/aft).

## Architecture

Three-crate Rust workspace (Edition 2024, stable 1.94.1):

| Crate | Purpose |
|-------|---------|
| `rscope-core` | Call graph engine, tree-sitter parsing, cross-file resolution |
| `rscope-format` | AI-optimized output formatters (text tree, JSON) |
| `rscope-cli` | clap CLI binary |

### Key Concepts

- **Blast radius**: Given a function, what's the transitive closure of callers + callees? Output as structured text for LLM consumption.
- **Landscape map**: Module-level overview with cross-module dependency edges and hotspot annotations.
- **Token budget**: Output truncation to fit LLM context windows (~4K tokens default).

## Build

```bash
cargo build --release
```

## Quality Gates

- `cargo fmt --check`
- `cargo clippy -- -D warnings -D clippy::unwrap_used -D clippy::expect_used -D clippy::panic`
- `cargo nextest run`
- `cargo deny check`

## Provenance

Core engine files in `rscope-core` are extracted from [cortexkit/aft](https://github.com/cortexkit/aft) (MIT license).
See NOTICE for attribution details.
