//! rscope-core — Call graph engine and tree-sitter parsing.
//!
//! Extracted from [aft](https://github.com/cortexkit/aft) (MIT license)
//! and adapted for AI-agent-consumable blast radius analysis.

pub mod calls;
pub mod error;
pub mod fuzzy_match;
pub mod language;
pub mod parser;
pub mod symbols;
