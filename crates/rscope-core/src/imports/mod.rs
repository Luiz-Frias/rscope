//! Import analysis engine: parsing, grouping, deduplication, and insertion.
//!
//! Provides per-language import handling dispatched by `LangId`. Each language
//! implementation extracts imports from tree-sitter ASTs, classifies them into
//! groups, and generates import text.
//!
//! Currently supports: TypeScript, TSX, JavaScript, Python, Rust, Go.
//!
//! Extracted from [aft](https://github.com/cortexkit/aft) (MIT license).

mod api;
mod python;
mod rust;
mod ts_js;
mod types;

#[cfg(test)]
mod tests;

// Re-export public API — preserves `crate::imports::*` surface unchanged.
pub use api::{
    classify_group, find_insertion_point, generate_import_line, is_duplicate, is_supported,
    parse_file_imports, parse_imports,
};
pub use python::classify_group_py;
pub use rust::classify_group_rs;
pub use ts_js::classify_group_ts;
pub use types::{ImportBlock, ImportGroup, ImportKind, ImportStatement};
