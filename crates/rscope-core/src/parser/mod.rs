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

pub mod lang;
pub(crate) mod helpers;
pub mod cache;

mod extract_ts;
mod extract_py;
mod extract_rs;

pub mod provider;

#[cfg(test)]
mod tests;

// --- Public re-exports (preserves the original `crate::parser::*` API) ---

pub use lang::{LangId, detect_language, grammar_for};
pub use cache::FileParser;
pub use provider::TreeSitterProvider;
