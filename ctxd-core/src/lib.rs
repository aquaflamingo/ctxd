//! ctxd-core: High-performance Rust library for ctxd
//!
//! This library provides performance-critical modules for the ctxd semantic code search daemon:
//! - Embedding generation using ONNX Runtime
//! - Parallel file hashing with SHA256
//! - Tree-sitter based code chunking
//!
//! Python bindings are provided via PyO3.

// Phase 1 modules
pub mod embeddings;
pub mod hasher;
pub mod chunker;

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

// Python bindings module - exports PyO3 functions
#[cfg(feature = "python")]
mod python;

// Re-export main types
pub use embeddings::EmbeddingModel;
pub use hasher::FileHasher;
pub use chunker::TreeSitterChunker;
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
