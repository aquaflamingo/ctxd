//! Centralized error types for ctxd-core
//!
//! This module provides structured error handling using thiserror.

use thiserror::Error;

/// Main error type for ctxd operations
#[derive(Error, Debug)]
pub enum CtxdError {
    /// I/O error
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// Configuration error
    #[error("Configuration error: {0}")]
    Config(String),

    /// Storage/database error
    #[error("Storage error: {0}")]
    Storage(String),

    /// Indexing error
    #[error("Indexing error: {0}")]
    Indexing(String),

    /// Embedding generation error
    #[error("Embedding error: {0}")]
    Embedding(String),

    /// Git operation error
    #[error("Git error: {0}")]
    Git(String),

    /// Parse error
    #[error("Parse error: {0}")]
    Parse(String),
}

/// Result type alias for convenience
pub type CtxdResult<T> = Result<T, CtxdError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_creation() {
        let err = CtxdError::Config("test error".to_string());
        assert_eq!(err.to_string(), "Configuration error: test error");
    }

    #[test]
    fn test_io_error_conversion() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        let ctxd_err: CtxdError = io_err.into();
        assert!(ctxd_err.to_string().contains("IO error"));
    }
}
