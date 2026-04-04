# TOOL.md — rscope

> Agent quick-reference: this is the authoritative contract for all commands,
> output schemas, and integration patterns. For architecture and installation,
> see [README.md](README.md).

## Commands

### `rscope blast-radius`

Compute the blast radius of a function: who calls it (callers) and what it calls (callees), transitively up to a configurable depth.

```bash
rscope blast-radius --fn <FUNCTION_NAME> [OPTIONS]
```

| Flag | Type | Default | Description |
|------|------|---------|-------------|
| `--fn` | string | **required** | Function name (e.g., `compute_recall`, `Foo::new`) |
| `--file` | path | auto-detect | Source file containing the function. Auto-scans project if omitted. |
| `--depth` | integer | `3` | Max traversal depth for callers/callees |
| `--direction` | `both\|callers\|callees` | `both` | Which direction to trace |

**Output (text format):**
```
# blast-radius: compute_recall
# depth: 3 | direction: both | files-touched: 3

## CALLERS ←
  └─ compute_algo_metrics [src/metrics.rs:241]
  └─ run_matched_hnsw_baselines [src/metrics.rs:84]

## CALLEES →
  └─ validate_input [src/validate.rs:15]

## SIGNATURE
  pub fn compute_recall(ground_truth: &[String], algo_results: &[String], at_k: usize) -> f64

## TOUCHED TYPES
  String, Vec
```

**Noise filtering:** Common stdlib receiver methods (`.iter()`, `.collect()`, `.clone()`, `.len()`, `.push()`, etc.) are filtered from callees output. This removes ~80% of noise while preserving domain-significant calls.

**Symbol resolution:** For Rust, `crate::`, `self::`, and `super::` paths are resolved through the module tree. TS/JS relative imports (`./utils`) are resolved with extension probing. Cross-file callers are discovered via reverse index construction.

---

### `rscope map`

Generate a module landscape map showing the structural overview of a directory.

```bash
rscope map [PATH] [OPTIONS]
```

| Flag | Type | Default | Description |
|------|------|---------|-------------|
| `path` | path | project root | Directory to map |
| `--depth` | integer | `3` | Module depth to render |

**Status:** Produces formatted output structure. Symbol extraction wiring is a follow-up.

---

### `rscope callers`

Reverse lookup: find all callers of a function.

```bash
rscope callers --fn <FUNCTION_NAME> [OPTIONS]
```

| Flag | Type | Default | Description |
|------|------|---------|-------------|
| `--fn` | string | **required** | Function name |
| `--file` | path | auto-detect | Source file |
| `--depth` | integer | `1` | Recursive depth (1 = direct callers only) |

**Status:** Placeholder — requires core engine wiring (follow-up).

---

### `rscope calls`

Forward call tree from a function.

```bash
rscope calls --fn <FUNCTION_NAME> [OPTIONS]
```

| Flag | Type | Default | Description |
|------|------|---------|-------------|
| `--fn` | string | **required** | Function name |
| `--file` | path | auto-detect | Source file |
| `--depth` | integer | `5` | Max traversal depth |

**Status:** Placeholder — requires core engine wiring (follow-up).

---

## Global Options

| Flag | Type | Default | Description |
|------|------|---------|-------------|
| `--root` | path | auto-detect | Project root directory. Auto-detects via `.git` or `Cargo.toml` walk-up. |
| `--format` | `text\|json` | `text` | Output format. `text` is AI-optimized structured text. |
| `--budget` | integer | none | Approximate token budget. Output truncated to fit when set. |

## Output Formats

### Text (default)

Structured text optimized for LLM context windows:
- `#` headers with query parameters (self-describing)
- `##` section headers: CALLERS, CALLEES, SIGNATURE, TOUCHED TYPES
- Tree characters (`├─`, `└─`, `│`) for hierarchy
- `[file:line]` annotations on every node
- `[unresolved]` marker for cross-file edges that couldn't be resolved

### JSON

`serde_json::to_string_pretty` of the result structs. Fields match the text sections.

## Languages

| Language | Parsing | Import Resolution | Call Graph |
|----------|---------|-------------------|------------|
| Rust | tree-sitter-rust | `crate::`, `self::`, `super::` | forward + reverse |
| TypeScript | tree-sitter-typescript | `./relative` with extension probing | forward + reverse |
| JavaScript | tree-sitter-javascript | `./relative` with extension probing | forward + reverse |
| Python | tree-sitter-python | `from . import` relative | forward + reverse |

## Integration with AI Agents

rscope is designed to be called by AI coding agents (Claude Code, Cursor, etc.) before refactoring:

```bash
# Agent workflow: scope blast radius before touching a function
rscope blast-radius --fn "process_data" --depth 3

# Budget output to fit context window
rscope --budget 2000 blast-radius --fn "process_data"

# JSON for programmatic parsing
rscope --format json blast-radius --fn "process_data"
```

The text format is designed to:
1. Fit in ~2-4K tokens for a typical function
2. Be self-describing (header includes query parameters)
3. Be truncatable at any depth level
4. Include file:line references the agent can navigate to
