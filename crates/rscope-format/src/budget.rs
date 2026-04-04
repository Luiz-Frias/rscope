//! Token budget estimation and truncation.
//!
//! Uses a simple heuristic: ~4 characters per token (matches GPT/Claude
//! tokenizer behavior for English text with code annotations).

/// Estimate the token count for a string.
///
/// Heuristic: ~4 characters per token. This is a rough approximation
/// that works well for structured text with code-like content.
pub fn estimate_tokens(text: &str) -> usize {
    // ~4 chars per token, rounded up
    text.len().div_ceil(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimate_tokens_empty() {
        assert_eq!(estimate_tokens(""), 0);
    }

    #[test]
    fn estimate_tokens_short() {
        // "hello" = 5 chars → ~1-2 tokens
        let est = estimate_tokens("hello");
        assert!(est >= 1 && est <= 2);
    }

    #[test]
    fn estimate_tokens_block() {
        // 400 chars → ~100 tokens
        let text = "a".repeat(400);
        assert_eq!(estimate_tokens(&text), 100);
    }
}
