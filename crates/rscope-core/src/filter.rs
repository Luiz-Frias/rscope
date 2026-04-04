//! Call site filtering — removes noise from call graph output.
//!
//! Filters out common receiver methods (`.len()`, `.iter()`, `.clone()`)
//! that appear in every function body but carry no architectural signal.

/// Returns `true` if the callee name should be filtered out as a
/// common receiver/stdlib method that adds noise without signal.
///
/// These are methods found on nearly every Rust type via std traits
/// (Iterator, Clone, Display, etc.) or built-in container operations.
pub fn is_noise_callee(name: &str) -> bool {
    let base = name.trim_end_matches('!');

    matches!(
        base,
        // Iterator / collection
        "iter" | "into_iter" | "map" | "filter" | "filter_map" | "flat_map"
            | "collect" | "for_each" | "enumerate" | "zip" | "chain"
            | "take" | "skip" | "fold" | "reduce" | "any" | "all"
            | "find" | "position" | "count" | "sum" | "min" | "max"
            | "last" | "next" | "peek" | "cloned" | "copied" | "flatten"
            | "unzip" | "partition" | "scan" | "inspect"
        // Container access
            | "len" | "is_empty" | "contains" | "get" | "get_mut"
            | "first" | "push" | "pop" | "insert" | "remove" | "extend"
            | "retain" | "truncate" | "clear" | "drain" | "entry"
            | "or_default" | "or_insert" | "or_insert_with"
            | "keys" | "values" | "intersection"
        // Clone / conversion
            | "clone" | "to_owned" | "to_string" | "to_string_lossy"
            | "into" | "from" | "as_ref" | "as_mut" | "as_str"
            | "as_bytes" | "as_slice" | "as_deref"
        // Option / Result
            | "unwrap" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default"
            | "expect" | "ok" | "err" | "is_some" | "is_none"
            | "is_ok" | "is_err" | "map_err" | "and_then" | "or_else"
            | "ok_or" | "ok_or_else"
        // String ops
            | "trim" | "trim_start" | "trim_end" | "starts_with" | "ends_with"
            | "replace" | "split" | "splitn" | "rsplit" | "join"
            | "to_lowercase" | "to_uppercase" | "chars" | "bytes" | "lines"
            | "trim_matches" | "trim_start_matches" | "trim_end_matches"
        // Formatting / display
            | "display" | "fmt"
        // Comparison
            | "eq" | "ne" | "cmp" | "partial_cmp" | "hash"
        // Common macros (base name without !)
            | "println" | "eprintln" | "print" | "eprint" | "format"
            | "write" | "writeln" | "dbg" | "log" | "debug" | "info"
            | "warn" | "error" | "trace" | "todo" | "unimplemented"
            | "unreachable" | "panic" | "assert" | "assert_eq" | "assert_ne" | "vec"
        // Smart pointer / sync
            | "borrow" | "borrow_mut" | "deref" | "deref_mut" | "lock"
        // Path / fs
            | "exists" | "is_file" | "is_dir" | "extension" | "file_name"
            | "parent" | "canonicalize"
        // Misc ubiquitous
            | "default" | "new" | "with_capacity" | "sort" | "sort_by"
            | "sort_by_key" | "reverse"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_iterator_methods() {
        assert!(is_noise_callee("iter"));
        assert!(is_noise_callee("collect"));
        assert!(is_noise_callee("map"));
    }

    #[test]
    fn filters_macros_with_bang() {
        assert!(is_noise_callee("eprintln!"));
        assert!(is_noise_callee("println!"));
        assert!(is_noise_callee("format!"));
    }

    #[test]
    fn keeps_domain_functions() {
        assert!(!is_noise_callee("compute_recall"));
        assert!(!is_noise_callee("run_search_phase"));
        assert!(!is_noise_callee("build_file_data"));
    }

    #[test]
    fn filters_option_result() {
        assert!(is_noise_callee("unwrap_or_else"));
        assert!(is_noise_callee("ok_or"));
        assert!(is_noise_callee("map_err"));
    }
}
