# rscope

AI-agent-consumable blast radius maps for Rust/Python/TypeScript codebases.

Built on [tree-sitter](https://tree-sitter.github.io/) call graph analysis. Core engine extracted from [aft](https://github.com/cortexkit/aft) (MIT).

## Why

Before refactoring, an AI coding agent needs to know: *"If I change function X, what breaks?"*

Existing tools produce Graphviz graphs or IDE popups — neither fits in an LLM context window. rscope outputs structured text optimized for AI consumption: compact, hierarchical, self-describing.

## Install

```bash
# From source
./scripts/install.sh

# Or via cargo
cargo install --path crates/rscope-cli
```

## Usage

```bash
# Blast radius — who calls this, what does it call?
rscope blast-radius --fn "process_data" --depth 3

# Module landscape map
rscope map src/

# Reverse lookup — who calls this function?
rscope callers --fn "validate_input" --file src/validate.rs

# Forward call tree
rscope calls --fn "main" --depth 5

# JSON output
rscope --format json blast-radius --fn "process_data"

# Token-budgeted output (truncates to fit context windows)
rscope --budget 2000 blast-radius --fn "process_data"
```

## Output format

```
# blast-radius: process_data
# depth: 3 | direction: both | files-touched: 4

## CALLERS <-
  handle_request [src/server.rs:42]
    └─ main [src/main.rs:10]

## CALLEES ->
  ├─ validate_input [src/validate.rs:15]
  └─ transform [src/transform.rs:88] [unresolved]

## SIGNATURE
  pub fn process_data(input: &[u8]) -> Result<Output>

## TOUCHED TYPES
  Output, Input
```

## Architecture

Three-crate workspace:

| Crate | Purpose |
|-------|---------|
| `rscope-core` | Call graph engine, tree-sitter parsing, cross-file resolution |
| `rscope-format` | AI-optimized output formatters (text, JSON) |
| `rscope-cli` | clap CLI binary |

Languages: Rust, Python, TypeScript/JavaScript.

## Documentation

- **[TOOL.md](TOOL.md)** — Full command reference, output schemas, integration patterns
- **[CLAUDE.md](CLAUDE.md)** — Project rules for AI agents
- **[NOTICE](NOTICE)** — Attribution for extracted code

## License

MIT. See [NOTICE](NOTICE) for attribution.
