//! Tree-sitter based parsing, symbol extraction, and re-export resolution.
//!
//! Sub-modules:
//! - [`queries`] — compile-time tree-sitter query patterns per language
//! - [`lang`] — language detection and grammar mapping
//! - [`helpers`] — shared node utilities (ranges, text extraction, dedup)
//! - [`cache`] — `FileParser` with mtime-based parse tree caching
//! - [`extract_ts`] — TypeScript / JavaScript symbol extraction
//! - [`extract_py`] — Python symbol extraction
//! - [`extract_rs`] — Rust symbol extraction
//! - [`provider`] — `TreeSitterProvider` with re-export chain resolution

mod queries;

pub mod cache;
pub(crate) mod helpers;
pub mod lang;

mod extract_py;
mod extract_rs;
mod extract_ts;

pub mod provider;

#[cfg(test)]
mod tests;

// --- Public re-exports (preserves the original `crate::parser::*` API) ---

pub use cache::FileParser;
pub use lang::{LangId, detect_language, grammar_for};
pub use provider::TreeSitterProvider;
