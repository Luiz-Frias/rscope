//! map tool — module landscape overview.

use rscope_core::error::RscopeError;

/// Execute module landscape map and return AI-optimized text.
///
/// TODO: Wire to parser for real symbol extraction.
pub fn execute(_root: &str, _depth: usize) -> Result<String, RscopeError> {
    Err(RscopeError::InvalidRequest {
        message: "map tool is not yet implemented".to_string(),
    })
}