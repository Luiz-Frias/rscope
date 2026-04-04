use thiserror::Error;

/// Core error type for the rscope engine.
///
/// Each variant maps to a structured error response with a `code` string
/// and a human-readable `message`.
#[derive(Debug, Error)]
pub enum RscopeError {
    #[error("symbol '{name}' not found in {file}")]
    SymbolNotFound { name: String, file: String },

    #[error("symbol '{name}' is ambiguous, candidates: [{candidates}]", candidates = candidates.join(", "))]
    AmbiguousSymbol {
        name: String,
        candidates: Vec<String>,
    },

    #[error("parse error: {message}")]
    ParseError { message: String },

    #[error("file not found: {path}")]
    FileNotFound { path: String },

    #[error("invalid request: {message}")]
    InvalidRequest { message: String },

    #[error("{}", format_scope_not_found(scope, available, file))]
    ScopeNotFound {
        scope: String,
        available: Vec<String>,
        file: String,
    },

    #[error("I/O error on {path}: {message}")]
    IoError { path: String, message: String },
}

/// Format the display string for `ScopeNotFound`.
fn format_scope_not_found(scope: &str, available: &[String], file: &str) -> String {
    if available.is_empty() {
        format!(
            "scope '{}' not found in {} (no scopes available)",
            scope, file
        )
    } else {
        format!(
            "scope '{}' not found in {}, available: [{}]",
            scope,
            file,
            available.join(", ")
        )
    }
}

impl RscopeError {
    /// Returns the error code string used in JSON error responses.
    pub fn code(&self) -> &'static str {
        match self {
            RscopeError::SymbolNotFound { .. } => "symbol_not_found",
            RscopeError::AmbiguousSymbol { .. } => "ambiguous_symbol",
            RscopeError::ParseError { .. } => "parse_error",
            RscopeError::FileNotFound { .. } => "file_not_found",
            RscopeError::InvalidRequest { .. } => "invalid_request",
            RscopeError::ScopeNotFound { .. } => "scope_not_found",
            RscopeError::IoError { .. } => "io_error",
        }
    }

    /// Produces a `serde_json::Value` suitable for the error portion of a response.
    ///
    /// Shape: `{ "code": "...", "message": "..." }`
    pub fn to_error_json(&self) -> serde_json::Value {
        serde_json::json!({
            "code": self.code(),
            "message": self.to_string(),
        })
    }
}
