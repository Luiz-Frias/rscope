//! Parse tree caching and symbol extraction dispatch.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use tree_sitter::{Parser, Query, Tree};

use super::extract_py::extract_py_symbols;
use super::extract_rs::extract_rs_symbols;
use super::extract_ts::{extract_js_symbols, extract_ts_symbols};
use super::lang::{detect_language, grammar_for, LangId};
use super::queries::query_for;
use crate::error::RscopeError;
use crate::symbols::Symbol;

/// Cached parse result: mtime at parse time + the tree.
struct CachedTree {
    mtime: SystemTime,
    tree: Tree,
}

/// Core parsing engine. Handles language detection, parse tree caching,
/// and query pattern execution via tree-sitter.
pub struct FileParser {
    cache: HashMap<PathBuf, CachedTree>,
}

impl FileParser {
    /// Create a new `FileParser` with an empty parse cache.
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
        }
    }

    /// Parse a file, returning the tree and detected language. Uses cache if
    /// the file hasn't been modified since last parse.
    pub fn parse(&mut self, path: &Path) -> Result<(&Tree, LangId), RscopeError> {
        let lang = detect_language(path).ok_or_else(|| RscopeError::InvalidRequest {
            message: format!(
                "unsupported file extension: {}",
                path.extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("<none>")
            ),
        })?;

        let canon = path.to_path_buf();
        let current_mtime = std::fs::metadata(path)
            .and_then(|m| m.modified())
            .map_err(|e| RscopeError::FileNotFound {
                path: format!("{}: {}", path.display(), e),
            })?;

        // Check cache validity
        let needs_reparse = match self.cache.get(&canon) {
            Some(cached) => cached.mtime != current_mtime,
            None => true,
        };

        if needs_reparse {
            let source = std::fs::read_to_string(path).map_err(|e| RscopeError::FileNotFound {
                path: format!("{}: {}", path.display(), e),
            })?;

            let grammar = grammar_for(lang);
            let mut parser = Parser::new();
            parser.set_language(&grammar).map_err(|e| {
                log::error!("grammar init failed for {:?}: {}", lang, e);
                RscopeError::ParseError {
                    message: format!("grammar init failed for {:?}: {}", lang, e),
                }
            })?;

            let tree = parser.parse(&source, None).ok_or_else(|| {
                log::error!("parse failed for {}", path.display());
                RscopeError::ParseError {
                    message: format!("tree-sitter parse returned None for {}", path.display()),
                }
            })?;

            self.cache.insert(
                canon.clone(),
                CachedTree {
                    mtime: current_mtime,
                    tree,
                },
            );
        }

        let cached = self
            .cache
            .get(&canon)
            .ok_or_else(|| RscopeError::ParseError {
                message: format!("parser cache missing entry for {}", path.display()),
            })?;
        Ok((&cached.tree, lang))
    }

    /// Like [`FileParser::parse`] but returns an owned `Tree` clone.
    ///
    /// Useful when the caller needs to hold the tree while also calling
    /// other mutable methods on this parser.
    pub fn parse_cloned(&mut self, path: &Path) -> Result<(Tree, LangId), RscopeError> {
        let (tree, lang) = self.parse(path)?;
        Ok((tree.clone(), lang))
    }

    /// Extract symbols from a file using language-specific query patterns.
    pub fn extract_symbols(&mut self, path: &Path) -> Result<Vec<Symbol>, RscopeError> {
        let source =
            std::fs::read_to_string(path).map_err(|e| RscopeError::FileNotFound {
                path: format!("{}: {}", path.display(), e),
            })?;

        let (tree, lang) = self.parse(path)?;
        let root = tree.root_node();

        let query_src = query_for(lang).ok_or_else(|| RscopeError::InvalidRequest {
            message: format!("no query patterns implemented for {:?} yet", lang),
        })?;

        let grammar = grammar_for(lang);
        let query = Query::new(&grammar, query_src).map_err(|e| {
            log::error!("query compile failed for {:?}: {}", lang, e);
            RscopeError::ParseError {
                message: format!("query compile error for {:?}: {}", lang, e),
            }
        })?;

        match lang {
            LangId::TypeScript | LangId::Tsx => extract_ts_symbols(&source, &root, &query),
            LangId::JavaScript => extract_js_symbols(&source, &root, &query),
            LangId::Python => extract_py_symbols(&source, &root, &query),
            LangId::Rust => extract_rs_symbols(&source, &root, &query),
        }
    }
}
