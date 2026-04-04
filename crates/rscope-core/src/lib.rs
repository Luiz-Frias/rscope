//! rscope-core — Call graph engine and tree-sitter parsing.
//!
//! Extracted from [aft](https://github.com/cortexkit/aft) (MIT license)
//! and adapted for AI-agent-consumable blast radius analysis.

pub mod callgraph;
pub mod calls;
pub mod context;
pub mod error;
pub mod filter;
pub mod fuzzy_match;
pub mod imports;
pub mod landscape;
pub mod language;
pub mod parser;
pub mod rust_resolve;
pub mod symbols;
