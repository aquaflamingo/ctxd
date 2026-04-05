//! ctxd-core: High-performance Rust library for ctxd
//!
//! This library provides core modules for the ctxd semantic code search daemon:
//! - Embedding generation using ONNX Runtime
//! - Parallel file hashing with SHA256
//! - Tree-sitter based code chunking
//! - Hybrid vector and full-text search
//! - Command-line interface and MCP server

// Phase 1 modules
pub mod embeddings;
pub mod hasher;
pub mod chunker;
pub mod markdown_chunker;

// Phase 2 modules
pub mod error;
pub mod models;
pub mod config;
pub mod storage;
pub mod git;
pub mod indexer;

// Phase 3 modules
pub mod search;
pub mod cli;

// Phase 4 modules
#[cfg(feature = "mcp")]
pub mod mcp;

// Phase 6 modules - Polish & Performance
pub mod retry;
pub mod fallback_chunker;
pub mod metrics;

// Re-export main types
pub use embeddings::EmbeddingModel;
pub use hasher::FileHasher;
pub use chunker::TreeSitterChunker;
pub use markdown_chunker::MarkdownChunker;
pub use fallback_chunker::FallbackChunker;
pub use error::{CtxdError, CtxdResult};
pub use models::{CodeChunk, IndexStats, ChunkMetadata};
pub use config::Config;
pub use indexer::IndexingPipeline;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic() {
        // Basic smoke test
        assert_eq!(2 + 2, 4);
    }
}
