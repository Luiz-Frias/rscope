//! Core types for the call graph engine.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;

use crate::imports::ImportBlock;
use crate::parser::LangId;
use crate::symbols::SymbolKind;

// ---------------------------------------------------------------------------
// Type aliases (crate-internal)
// ---------------------------------------------------------------------------

pub(crate) type SharedPath = Arc<PathBuf>;
pub(crate) type SharedStr = Arc<str>;
pub(crate) type ReverseIndex = HashMap<PathBuf, HashMap<String, Vec<IndexedCallerSite>>>;

// ---------------------------------------------------------------------------
// Core types
// ---------------------------------------------------------------------------

/// A single call site within a function body.
#[derive(Debug, Clone)]
pub struct CallSite {
    /// The short callee name (last segment, e.g. "foo" for `utils.foo()`).
    pub callee_name: String,
    /// The full callee expression (e.g. "utils.foo" for `utils.foo()`).
    pub full_callee: String,
    /// 1-based line number of the call.
    pub line: u32,
    /// Byte range of the call expression in the source.
    pub byte_start: usize,
    pub byte_end: usize,
}

/// Per-symbol metadata for entry point detection (avoids re-parsing).
#[derive(Debug, Clone, Serialize)]
pub struct SymbolMeta {
    /// The kind of symbol (function, class, method, etc).
    pub kind: SymbolKind,
    /// Whether this symbol is exported.
    pub exported: bool,
    /// Function/method signature if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

/// Per-file call data: call sites grouped by containing symbol, plus
/// exported symbol names and parsed imports.
#[derive(Debug, Clone)]
pub struct FileCallData {
    /// Map from symbol name → list of call sites within that symbol's body.
    pub calls_by_symbol: HashMap<String, Vec<CallSite>>,
    /// Names of exported symbols in this file.
    pub exported_symbols: Vec<String>,
    /// Per-symbol metadata (kind, exported, signature).
    pub symbol_metadata: HashMap<String, SymbolMeta>,
    /// Parsed import block for cross-file resolution.
    pub import_block: ImportBlock,
    /// Language of the file.
    pub lang: LangId,
}

/// Result of resolving a cross-file call edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EdgeResolution {
    /// Successfully resolved to a specific file and symbol.
    Resolved { file: PathBuf, symbol: String },
    /// Could not resolve — callee name preserved for diagnostics.
    Unresolved { callee_name: String },
}

/// A single caller site: who calls a given symbol and from where.
#[derive(Debug, Clone, Serialize)]
pub struct CallerSite {
    /// File containing the caller.
    pub caller_file: PathBuf,
    /// Symbol that makes the call.
    pub caller_symbol: String,
    /// 1-based line number of the call.
    pub line: u32,
    /// 0-based column (byte start within file, kept for future use).
    pub col: u32,
    /// Whether the edge was resolved via import chain.
    pub resolved: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct IndexedCallerSite {
    pub(crate) caller_file: SharedPath,
    pub(crate) caller_symbol: SharedStr,
    pub(crate) line: u32,
    pub(crate) col: u32,
    pub(crate) resolved: bool,
}

/// A group of callers from a single file.
#[derive(Debug, Clone, Serialize)]
pub struct CallerGroup {
    /// File path (relative to project root).
    pub file: String,
    /// Individual call sites in this file.
    pub callers: Vec<CallerEntry>,
}

/// A single caller entry within a CallerGroup.
#[derive(Debug, Clone, Serialize)]
pub struct CallerEntry {
    pub symbol: String,
    /// 1-based line number of the call.
    pub line: u32,
}

/// Result of a `callers_of` query.
#[derive(Debug, Clone, Serialize)]
pub struct CallersResult {
    /// Target symbol queried.
    pub symbol: String,
    /// Target file queried.
    pub file: String,
    /// Caller groups, one per calling file.
    pub callers: Vec<CallerGroup>,
    /// Total number of call sites found.
    pub total_callers: usize,
    /// Number of files scanned to build the reverse index.
    pub scanned_files: usize,
}

/// A node in the forward call tree.
#[derive(Debug, Clone, Serialize)]
pub struct CallTreeNode {
    /// Symbol name.
    pub name: String,
    /// File path (relative to project root when possible).
    pub file: String,
    /// 1-based line number.
    pub line: u32,
    /// Function signature if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    /// Whether this edge was resolved cross-file.
    pub resolved: bool,
    /// Child calls (recursive).
    pub children: Vec<CallTreeNode>,
}

// ---------------------------------------------------------------------------
// Entry point detection
// ---------------------------------------------------------------------------

/// Well-known main/init function names (case-insensitive exact match).
const MAIN_INIT_NAMES: &[&str] = &["main", "init", "setup", "bootstrap", "run"];

/// Determine whether a symbol is an entry point.
///
/// Entry points are:
/// - Exported standalone functions (not methods — methods are class members)
/// - Functions matching well-known main/init patterns (any language)
/// - Test functions matching language-specific patterns
pub fn is_entry_point(name: &str, kind: &SymbolKind, exported: bool, lang: LangId) -> bool {
    // Exported standalone functions
    if exported && *kind == SymbolKind::Function {
        return true;
    }

    // Main/init patterns (case-insensitive exact match, any kind)
    let lower = name.to_lowercase();
    if MAIN_INIT_NAMES.contains(&lower.as_str()) {
        return true;
    }

    // Test patterns by language
    match lang {
        LangId::TypeScript | LangId::JavaScript | LangId::Tsx => {
            // describe, it, test (exact), or starts with test/spec
            matches!(lower.as_str(), "describe" | "it" | "test")
                || lower.starts_with("test")
                || lower.starts_with("spec")
        },
        LangId::Python => {
            // starts with test_ or matches setUp/tearDown
            lower.starts_with("test_") || matches!(name, "setUp" | "tearDown")
        },
        LangId::Rust => {
            // starts with test_
            lower.starts_with("test_")
        },
    }
}

// ---------------------------------------------------------------------------
// Trace-to types
// ---------------------------------------------------------------------------

/// A single hop in a trace path.
#[derive(Debug, Clone, Serialize)]
pub struct TraceHop {
    /// Symbol name at this hop.
    pub symbol: String,
    /// File path (relative to project root).
    pub file: String,
    /// 1-based line number.
    pub line: u32,
    /// Function signature if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    /// Whether this hop is an entry point.
    pub is_entry_point: bool,
}

/// A complete path from an entry point to the target symbol (top-down).
#[derive(Debug, Clone, Serialize)]
pub struct TracePath {
    /// Hops from entry point (first) to target (last).
    pub hops: Vec<TraceHop>,
}

/// Result of a `trace_to` query.
#[derive(Debug, Clone, Serialize)]
pub struct TraceToResult {
    /// The target symbol that was traced.
    pub target_symbol: String,
    /// The target file (relative to project root).
    pub target_file: String,
    /// Complete paths from entry points to the target.
    pub paths: Vec<TracePath>,
    /// Total number of complete paths found.
    pub total_paths: usize,
    /// Number of distinct entry points found across all paths.
    pub entry_points_found: usize,
    /// Whether any path was cut short by the depth limit.
    pub max_depth_reached: bool,
    /// Number of paths that reached a dead end (no callers, not entry point).
    pub truncated_paths: usize,
}

// ---------------------------------------------------------------------------
// Impact analysis types
// ---------------------------------------------------------------------------

/// A single caller in an impact analysis result.
#[derive(Debug, Clone, Serialize)]
pub struct ImpactCaller {
    /// Symbol that calls the target.
    pub caller_symbol: String,
    /// File containing the caller (relative to project root).
    pub caller_file: String,
    /// 1-based line number of the call site.
    pub line: u32,
    /// Caller's function/method signature, if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    /// Whether the caller is an entry point.
    pub is_entry_point: bool,
    /// Source line at the call site (trimmed).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call_expression: Option<String>,
    /// Parameter names extracted from the caller's signature.
    pub parameters: Vec<String>,
}

/// Result of an `impact` query — enriched callers analysis.
#[derive(Debug, Clone, Serialize)]
pub struct ImpactResult {
    /// The target symbol being analyzed.
    pub symbol: String,
    /// The target file (relative to project root).
    pub file: String,
    /// Target symbol's signature, if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    /// Parameter names extracted from the target's signature.
    pub parameters: Vec<String>,
    /// Total number of affected call sites.
    pub total_affected: usize,
    /// Number of distinct files containing callers.
    pub affected_files: usize,
    /// Enriched caller details.
    pub callers: Vec<ImpactCaller>,
}

// ---------------------------------------------------------------------------
// Data flow tracking types
// ---------------------------------------------------------------------------

/// A single hop in a data flow trace.
#[derive(Debug, Clone, Serialize)]
pub struct DataFlowHop {
    /// File path (relative to project root).
    pub file: String,
    /// Symbol (function/method) containing this hop.
    pub symbol: String,
    /// Variable or parameter name being tracked at this hop.
    pub variable: String,
    /// 1-based line number.
    pub line: u32,
    /// Type of data flow: "assignment", "parameter", or "return".
    pub flow_type: String,
    /// Whether this hop is an approximation (destructuring, spread, unresolved).
    pub approximate: bool,
}

/// Result of a `trace_data` query — tracks how an expression flows through
/// variable assignments and function parameters.
#[derive(Debug, Clone, Serialize)]
pub struct TraceDataResult {
    /// The expression being tracked.
    pub expression: String,
    /// The file where tracking started.
    pub origin_file: String,
    /// The symbol where tracking started.
    pub origin_symbol: String,
    /// Hops through assignments and parameters.
    pub hops: Vec<DataFlowHop>,
    /// Whether tracking stopped due to depth limit.
    pub depth_limited: bool,
}

// ---------------------------------------------------------------------------
// Parameter extraction
// ---------------------------------------------------------------------------

/// Extract parameter names from a function signature string.
///
/// Strips language-specific receivers (`self`, `&self`, `&mut self` for Rust,
/// `self` for Python) and type annotations / default values. Returns just
/// the parameter names.
pub fn extract_parameters(signature: &str, lang: LangId) -> Vec<String> {
    // Find the parameter list between parentheses
    let start = match signature.find('(') {
        Some(i) => i + 1,
        None => return Vec::new(),
    };
    let end = match signature[start..].find(')') {
        Some(i) => start + i,
        None => return Vec::new(),
    };

    let params_str = &signature[start..end].trim();
    if params_str.is_empty() {
        return Vec::new();
    }

    // Split on commas, respecting nested generics/brackets
    let parts = split_params(params_str);

    let mut result = Vec::new();
    for part in parts {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }

        // Skip language-specific receivers
        match lang {
            LangId::Rust => {
                let normalized = trimmed.replace(' ', "");
                if normalized == "self"
                    || normalized == "&self"
                    || normalized == "&mutself"
                    || normalized == "mutself"
                {
                    continue;
                }
            },
            LangId::Python => {
                if trimmed == "self" || trimmed.starts_with("self:") {
                    continue;
                }
            },
            _ => {},
        }

        // Extract just the parameter name
        let name = extract_param_name(trimmed, lang);
        if !name.is_empty() {
            result.push(name);
        }
    }

    result
}

/// Split parameter string on commas, respecting nested brackets/generics.
fn split_params(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;

    for ch in s.chars() {
        match ch {
            '<' | '[' | '{' | '(' => {
                depth += 1;
                current.push(ch);
            },
            '>' | ']' | '}' | ')' => {
                depth -= 1;
                current.push(ch);
            },
            ',' if depth == 0 => {
                parts.push(current.clone());
                current.clear();
            },
            _ => {
                current.push(ch);
            },
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

/// Extract the parameter name from a single parameter declaration.
///
/// Handles:
/// - TS/JS: `name: Type`, `name = default`, `...name`, `name?: Type`
/// - Python: `name: Type`, `name=default`, `*args`, `**kwargs`
/// - Rust: `name: Type`, `mut name: Type`
/// - Go: `name Type`, `name, name2 Type`
fn extract_param_name(param: &str, lang: LangId) -> String {
    let trimmed = param.trim();

    // Handle rest/spread params
    let working = if let Some(rest) = trimmed.strip_prefix("...") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("**") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix('*') {
        if lang == LangId::Python {
            rest
        } else {
            trimmed
        }
    } else {
        trimmed
    };

    // Rust: `mut name: Type` → strip `mut `
    let working = if lang == LangId::Rust && working.starts_with("mut ") {
        &working[4..]
    } else {
        working
    };

    // Strip type annotation (`: Type`) and default values (`= default`)
    // Take only the name part — everything before `:`, `=`, or `?`
    let name = working.split([':', '=']).next().unwrap_or("").trim();

    // Strip trailing `?` (optional params in TS)
    let name = name.trim_end_matches('?');

    name.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::LangId;

    // --- extract_param_name ---

    #[test]
    fn param_name_spread_rest_js() {
        // ...rest → rest
        let result = extract_param_name("...rest", LangId::TypeScript);
        assert_eq!(result, "rest");
    }

    #[test]
    fn param_name_spread_rest_with_type() {
        // ...args: string[] → args
        let result = extract_param_name("...args: string[]", LangId::TypeScript);
        assert_eq!(result, "args");
    }

    #[test]
    fn param_name_double_star_python_kwargs() {
        // **kwargs → kwargs
        let result = extract_param_name("**kwargs", LangId::Python);
        assert_eq!(result, "kwargs");
    }

    #[test]
    fn param_name_single_star_python_args() {
        // *args (Python) → args
        let result = extract_param_name("*args", LangId::Python);
        assert_eq!(result, "args");
    }

    #[test]
    fn param_name_single_star_non_python_kept() {
        // *name in non-Python lang should NOT strip the star (Rust pointer, not vararg)
        let result = extract_param_name("*name", LangId::Rust);
        assert_eq!(result, "*name");
    }

    #[test]
    fn param_name_rust_mut_prefix() {
        // mut value: i32 → value
        let result = extract_param_name("mut value: i32", LangId::Rust);
        assert_eq!(result, "value");
    }

    #[test]
    fn param_name_ts_optional() {
        // name?: string → name
        let result = extract_param_name("name?: string", LangId::TypeScript);
        assert_eq!(result, "name");
    }

    #[test]
    fn param_name_ts_with_default() {
        // count = 0 → count
        let result = extract_param_name("count = 0", LangId::TypeScript);
        assert_eq!(result, "count");
    }

    #[test]
    fn param_name_py_with_type_annotation() {
        // x: int → x
        let result = extract_param_name("x: int", LangId::Python);
        assert_eq!(result, "x");
    }

    #[test]
    fn param_name_py_with_default() {
        // x=None → x
        let result = extract_param_name("x=None", LangId::Python);
        assert_eq!(result, "x");
    }

    #[test]
    fn param_name_plain_identifier() {
        let result = extract_param_name("count", LangId::TypeScript);
        assert_eq!(result, "count");
    }

    // --- extract_parameters ---

    #[test]
    fn extract_params_empty_parens() {
        let params = extract_parameters("fn foo()", LangId::Rust);
        assert!(params.is_empty());
    }

    #[test]
    fn extract_params_no_parens() {
        let params = extract_parameters("fn foo", LangId::Rust);
        assert!(params.is_empty());
    }

    #[test]
    fn extract_params_rust_skips_self() {
        let params = extract_parameters("fn method(&self, x: i32)", LangId::Rust);
        assert_eq!(params, vec!["x"]);
    }

    #[test]
    fn extract_params_rust_skips_mut_self() {
        let params = extract_parameters("fn method(&mut self, x: i32, y: i32)", LangId::Rust);
        assert_eq!(params, vec!["x", "y"]);
    }

    #[test]
    fn extract_params_python_skips_self() {
        let params = extract_parameters("def method(self, a, b)", LangId::Python);
        assert_eq!(params, vec!["a", "b"]);
    }

    #[test]
    fn extract_params_python_star_args_kwargs() {
        let params = extract_parameters("def fn(*args, **kwargs)", LangId::Python);
        assert_eq!(params, vec!["args", "kwargs"]);
    }

    #[test]
    fn extract_params_ts_complex() {
        let params = extract_parameters(
            "function foo(name: string, count?: number, ...rest: string[])",
            LangId::TypeScript,
        );
        assert_eq!(params, vec!["name", "count", "rest"]);
    }

    #[test]
    fn extract_params_nested_generics_not_split() {
        // HashMap<String, Vec<i32>> should not be split at the inner commas
        let params = extract_parameters(
            "fn foo(map: HashMap<String, Vec<i32>>, x: i32)",
            LangId::Rust,
        );
        assert_eq!(params, vec!["map", "x"]);
    }

    // --- is_entry_point ---

    #[test]
    fn entry_point_exported_function() {
        assert!(is_entry_point(
            "compute",
            &SymbolKind::Function,
            true,
            LangId::Rust
        ));
    }

    #[test]
    fn entry_point_unexported_function_is_not() {
        assert!(!is_entry_point(
            "helper",
            &SymbolKind::Function,
            false,
            LangId::Rust
        ));
    }

    #[test]
    fn entry_point_main_always_is() {
        assert!(is_entry_point(
            "main",
            &SymbolKind::Function,
            false,
            LangId::Rust
        ));
    }

    #[test]
    fn entry_point_setup_bootstrap_run() {
        for name in &["setup", "bootstrap", "run", "init"] {
            assert!(
                is_entry_point(name, &SymbolKind::Function, false, LangId::Python),
                "{name} should be entry point"
            );
        }
    }

    #[test]
    fn entry_point_rust_test_prefix() {
        assert!(is_entry_point(
            "test_my_function",
            &SymbolKind::Function,
            false,
            LangId::Rust
        ));
        // No prefix → not entry point (unless exported)
        assert!(!is_entry_point(
            "my_test",
            &SymbolKind::Function,
            false,
            LangId::Rust
        ));
    }

    #[test]
    fn entry_point_python_test_prefix_and_fixtures() {
        assert!(is_entry_point(
            "test_something",
            &SymbolKind::Function,
            false,
            LangId::Python
        ));
        assert!(is_entry_point(
            "setUp",
            &SymbolKind::Function,
            false,
            LangId::Python
        ));
        assert!(is_entry_point(
            "tearDown",
            &SymbolKind::Function,
            false,
            LangId::Python
        ));
    }

    #[test]
    fn entry_point_js_test_names() {
        for name in &["describe", "it", "test"] {
            assert!(
                is_entry_point(name, &SymbolKind::Function, false, LangId::JavaScript),
                "{name} should be entry point"
            );
        }
        assert!(is_entry_point(
            "testSomething",
            &SymbolKind::Function,
            false,
            LangId::TypeScript
        ));
        assert!(is_entry_point(
            "specFoo",
            &SymbolKind::Function,
            false,
            LangId::Tsx
        ));
    }

    #[test]
    fn entry_point_exported_method_is_not() {
        // Exported methods (class members) should not be entry points
        assert!(!is_entry_point(
            "render",
            &SymbolKind::Method,
            true,
            LangId::TypeScript
        ));
    }
}