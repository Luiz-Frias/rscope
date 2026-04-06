//! Call site filtering — removes noise from call graph output.
//!
//! Filters out common stdlib/external calls that carry no architectural signal:
//! receiver methods (`.len()`, `.iter()`), constructors (`HashMap::new`),
//! enum variants (`Some`, `Err`), macros (`eprintln!`), and qualified
//! external paths (`std::fs::read`, `serde_json::from_slice`).

/// Returns `true` if the callee name should be filtered out as noise.
///
/// Handles three patterns:
/// 1. Simple names: `iter`, `clone`, `new`
/// 2. Qualified paths: `HashMap::new` → checks last segment `new`
/// 3. External prefixes: `std::`, `serde_json::`, `thread::` etc.
pub fn is_noise_callee(name: &str) -> bool {
    let base = name.trim_end_matches('!');

    // Check if it's a qualified path from an external crate/stdlib
    if is_external_qualified(base) {
        return true;
    }

    // Check if it's a known enum variant / constructor pattern
    if is_enum_variant_or_constructor(base) {
        return true;
    }

    // For qualified names like `HashMap::new`, extract the last segment
    let leaf = base.rsplit("::").next().unwrap_or(base);

    is_noise_leaf(leaf)
}

/// Check if a qualified path is from a known external crate/stdlib.
fn is_external_qualified(name: &str) -> bool {
    let first = name.split("::").next().unwrap_or(name);
    matches!(
        first,
        "std"
            | "core"
            | "alloc"
            | "serde"
            | "serde_json"
            | "serde_yaml"
            | "tokio"
            | "thread"
            | "Stdio"
            | "Command"
            | "Path"
            | "PathBuf"
            | "OsStr"
            | "OsString"
    )
}

/// Check if the name is an enum variant or common constructor pattern.
fn is_enum_variant_or_constructor(name: &str) -> bool {
    // Enum variants are PascalCase single words: Some, None, Ok, Err
    // Type::method patterns: HashMap::new, Vec::with_capacity
    if let Some(first_char) = name.chars().next()
        && first_char.is_uppercase()
        && !name.contains("::")
    {
        return matches!(
            name,
            "Some" | "None" | "Ok" | "Err" | "String" | "Vec" | "Box"
        );
    }

    // Qualified Type::method where Type is a stdlib/common container
    if let Some((type_part, _method)) = name.split_once("::") {
        return matches!(
            type_part,
            "HashMap"
                | "HashSet"
                | "BTreeMap"
                | "BTreeSet"
                | "Vec"
                | "VecDeque"
                | "String"
                | "Box"
                | "Rc"
                | "Arc"
                | "Path"
                | "PathBuf"
                | "OsStr"
                | "OsString"
                | "File"
                | "Stdio"
                | "Command"
                | "Duration"
                | "Instant"
                | "Mutex"
                | "RwLock"
                | "Cow"
                | "Cell"
                | "RefCell"
                | "Option"
                | "Result"
        );
    }

    false
}

/// Check if a leaf name (last segment) is a known noise method.
fn is_noise_leaf(leaf: &str) -> bool {
    matches!(
        leaf,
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
            | "as_bytes" | "as_slice" | "as_deref" | "as_object_mut"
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
            | "read" | "write_all" | "read_to_string"
        // Path / fs
            | "exists" | "is_file" | "is_dir" | "extension" | "file_name"
            | "parent" | "canonicalize"
        // IO / process
            | "spawn" | "stdin" | "stdout" | "stderr" | "args" | "arg"
            | "piped" | "wait" | "kill"
        // Misc ubiquitous
            | "default" | "new" | "with_capacity" | "sort" | "sort_by"
            | "sort_by_key" | "reverse"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_simple_methods() {
        assert!(is_noise_callee("iter"));
        assert!(is_noise_callee("collect"));
        assert!(is_noise_callee("new"));
    }

    #[test]
    fn filters_qualified_stdlib() {
        assert!(is_noise_callee("HashMap::new"));
        assert!(is_noise_callee("Vec::with_capacity"));
        assert!(is_noise_callee("String::new"));
        assert!(is_noise_callee("std::fs::read"));
        assert!(is_noise_callee("serde_json::from_slice"));
        assert!(is_noise_callee("serde_json::json!"));
    }

    #[test]
    fn filters_enum_variants() {
        assert!(is_noise_callee("Some"));
        assert!(is_noise_callee("Err"));
        assert!(is_noise_callee("None"));
        assert!(is_noise_callee("Ok"));
    }

    #[test]
    fn filters_macros() {
        assert!(is_noise_callee("eprintln!"));
        assert!(is_noise_callee("format!"));
        assert!(is_noise_callee("serde_json::json!"));
    }

    #[test]
    fn filters_io_process() {
        assert!(is_noise_callee("Stdio::piped"));
        assert!(is_noise_callee("Command::new"));
        assert!(is_noise_callee("thread::spawn"));
    }

    #[test]
    fn filters_option_result() {
        assert!(is_noise_callee("unwrap_or_else"));
        assert!(is_noise_callee("ok_or"));
        assert!(is_noise_callee("map_err"));
    }

    #[test]
    fn keeps_domain_functions() {
        assert!(!is_noise_callee("compute_recall"));
        assert!(!is_noise_callee("run_search_phase"));
        assert!(!is_noise_callee("build_file_data"));
        assert!(!is_noise_callee("run_sca_search_batch"));
        assert!(!is_noise_callee("load_chunk_provenance_map"));
        assert!(!is_noise_callee("search_output_to_run"));
        assert!(!is_noise_callee("collect_batch_results"));
    }

    // --- Additional tests for changed logic in is_enum_variant_or_constructor ---

    #[test]
    fn filters_all_listed_enum_variants() {
        // All variants in the match list must be filtered
        for name in &["Some", "None", "Ok", "Err", "String", "Vec", "Box"] {
            assert!(
                is_noise_callee(name),
                "{name} should be filtered as enum variant/constructor"
            );
        }
    }

    #[test]
    fn keeps_unknown_uppercase_single_word() {
        // PascalCase single word NOT in the match list should pass through
        assert!(!is_noise_callee("MyStruct"));
        assert!(!is_noise_callee("AppError"));
        assert!(!is_noise_callee("UserConfig"));
    }

    #[test]
    fn keeps_lowercase_words() {
        // Lowercase words that happen to match PascalCase guard should not match
        assert!(!is_noise_callee("some_fn"));
        assert!(!is_noise_callee("none_of_these"));
    }

    #[test]
    fn filters_all_listed_type_constructors() {
        let qualified = [
            "HashMap::new",
            "HashSet::new",
            "BTreeMap::new",
            "BTreeSet::new",
            "Vec::new",
            "VecDeque::new",
            "String::new",
            "Box::new",
            "Rc::new",
            "Arc::new",
            "Path::new",
            "PathBuf::new",
            "File::open",
            "Stdio::piped",
            "Command::new",
            "Duration::from_secs",
            "Instant::now",
            "Mutex::new",
            "RwLock::new",
            "Cow::Borrowed",
            "Cell::new",
            "RefCell::new",
            "Option::None",
            "Result::Ok",
        ];
        for name in &qualified {
            assert!(
                is_noise_callee(name),
                "{name} should be filtered as constructor"
            );
        }
    }

    #[test]
    fn keeps_unknown_qualified_type() {
        // Type not in the constructor list → should NOT be filtered
        assert!(!is_noise_callee("MyConfig::new"));
        assert!(!is_noise_callee("AppState::init"));
        assert!(!is_noise_callee("UserRepo::find_by_id"));
    }

    #[test]
    fn filters_external_qualified_paths() {
        // Paths with known external crate prefixes are always noise
        assert!(is_noise_callee("core::mem::drop"));
        assert!(is_noise_callee("alloc::vec::Vec::new"));
        assert!(is_noise_callee("tokio::spawn"));
        assert!(is_noise_callee("thread::sleep"));
        assert!(is_noise_callee("OsStr::new"));
        assert!(is_noise_callee("OsString::from"));
    }

    #[test]
    fn filters_macro_bang_suffix() {
        // Macros written with ! should be filtered if their base is a noise name
        assert!(is_noise_callee("println!"));
        assert!(is_noise_callee("eprintln!"));
        assert!(is_noise_callee("format!"));
        assert!(is_noise_callee("vec!"));
        assert!(is_noise_callee("assert!"));
        assert!(is_noise_callee("assert_eq!"));
        assert!(is_noise_callee("panic!"));
    }

    #[test]
    fn keeps_domain_macros() {
        // Domain-specific macros should not be filtered
        assert!(!is_noise_callee("query!"));
        assert!(!is_noise_callee("parse_macro!"));
    }
}