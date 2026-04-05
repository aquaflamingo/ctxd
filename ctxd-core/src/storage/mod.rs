//! Storage abstractions for vector database operations
//!
//! This module provides a trait-based abstraction over vector storage backends.
//! Current implementations:
//! - TantivyStorage: Tantivy-based FTS + vector storage (recommended)
//! - LanceDbStorage: JSON-based fallback (legacy)

pub mod schema;
pub mod lancedb;
pub mod tantivy_store;

// Re-export the recommended storage implementation
pub use tantivy_store::TantivyStorage;

// Re-export test utilities
#[cfg(test)]
pub use tests::MockStorage;

use crate::models::{CodeChunk, IndexStats};
use crate::error::CtxdResult;

/// Abstract interface for vector storage operations
///
/// This trait allows for different storage backends while maintaining
/// a consistent API for the indexing pipeline.
pub trait VectorStorage: Send + Sync {
    /// Add chunks to storage
    ///
    /// # Arguments
    /// * `chunks` - Vector of code chunks with embeddings to store
    ///
    /// # Returns
    /// * `CtxdResult<()>` - Success or error
    fn add_chunks(&mut self, chunks: Vec<CodeChunk>) -> CtxdResult<()>;

    /// Delete all chunks for a specific file path
    ///
    /// # Arguments
    /// * `path` - Relative file path to delete chunks for
    ///
    /// # Returns
    /// * `CtxdResult<usize>` - Number of chunks deleted
    fn delete_by_path(&mut self, path: &str) -> CtxdResult<usize>;

    /// Get the stored file hash for incremental indexing
    ///
    /// # Arguments
    /// * `path` - Relative file path
    ///
    /// # Returns
    /// * `CtxdResult<Option<String>>` - File hash if exists, None if not indexed
    fn get_file_hash(&self, path: &str) -> CtxdResult<Option<String>>;

    /// Get all indexed file paths
    ///
    /// # Returns
    /// * `CtxdResult<Vec<String>>` - List of all indexed file paths
    fn get_indexed_files(&self) -> CtxdResult<Vec<String>>;

    /// Get indexed files for a specific git branch
    ///
    /// # Arguments
    /// * `branch` - Git branch name
    ///
    /// # Returns
    /// * `CtxdResult<Vec<String>>` - List of file paths indexed for this branch
    fn get_indexed_files_by_branch(&self, branch: &str) -> CtxdResult<Vec<String>>;

    /// Get storage statistics
    ///
    /// # Returns
    /// * `CtxdResult<IndexStats>` - Statistics about indexed data
    fn get_stats(&self) -> CtxdResult<IndexStats>;

    /// Initialize/ensure the storage backend is ready
    ///
    /// This should be called before parallel operations to ensure
    /// the table exists and is properly initialized.
    fn ensure_initialized(&mut self) -> CtxdResult<()>;

    /// Get all chunks from storage
    ///
    /// This is used for search operations. Implementations should
    /// return all indexed chunks.
    ///
    /// # Returns
    /// * `CtxdResult<Vec<CodeChunk>>` - All chunks in storage
    fn get_all_chunks(&self) -> CtxdResult<Vec<CodeChunk>>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::CodeChunk;

    // Mock implementation for testing
    pub struct MockStorage {
        pub chunks: Vec<CodeChunk>,
    }

    impl MockStorage {
        pub fn new() -> Self {
            Self { chunks: Vec::new() }
        }
    }

    impl VectorStorage for MockStorage {
        fn add_chunks(&mut self, chunks: Vec<CodeChunk>) -> CtxdResult<()> {
            self.chunks.extend(chunks);
            Ok(())
        }

        fn delete_by_path(&mut self, path: &str) -> CtxdResult<usize> {
            let initial_len = self.chunks.len();
            self.chunks.retain(|c| c.path != path);
            Ok(initial_len - self.chunks.len())
        }

        fn get_file_hash(&self, path: &str) -> CtxdResult<Option<String>> {
            Ok(self.chunks.iter()
                .find(|c| c.path == path)
                .map(|c| c.file_hash.clone()))
        }

        fn get_indexed_files(&self) -> CtxdResult<Vec<String>> {
            let mut paths: Vec<String> = self.chunks.iter()
                .map(|c| c.path.clone())
                .collect();
            paths.sort();
            paths.dedup();
            Ok(paths)
        }

        fn get_indexed_files_by_branch(&self, branch: &str) -> CtxdResult<Vec<String>> {
            let mut paths: Vec<String> = self.chunks.iter()
                .filter(|c| c.branch.as_ref().map(|b| b.as_str()) == Some(branch))
                .map(|c| c.path.clone())
                .collect();
            paths.sort();
            paths.dedup();
            Ok(paths)
        }

        fn get_stats(&self) -> CtxdResult<IndexStats> {
            let mut stats = IndexStats::default();
            stats.total_chunks = self.chunks.len();
            Ok(stats)
        }

        fn ensure_initialized(&mut self) -> CtxdResult<()> {
            Ok(())
        }

        fn get_all_chunks(&self) -> CtxdResult<Vec<CodeChunk>> {
            Ok(self.chunks.clone())
        }
    }

    #[test]
    fn test_mock_storage() {
        let mut storage = MockStorage::new();

        let chunk = CodeChunk {
            vector: vec![0.1; 384],
            text: "test".to_string(),
            path: "test.py".to_string(),
            start_line: 1,
            end_line: 1,
            chunk_type: "function".to_string(),
            name: Some("test".to_string()),
            language: "python".to_string(),
            file_hash: "abc123".to_string(),
            indexed_at: 1234567890.0,
            branch: Some("main".to_string()),
        };

        storage.add_chunks(vec![chunk]).unwrap();

        let stats = storage.get_stats().unwrap();
        assert_eq!(stats.total_chunks, 1);

        let hash = storage.get_file_hash("test.py").unwrap();
        assert_eq!(hash, Some("abc123".to_string()));

        let files = storage.get_indexed_files().unwrap();
        assert_eq!(files, vec!["test.py"]);

        let deleted = storage.delete_by_path("test.py").unwrap();
        assert_eq!(deleted, 1);

        let stats2 = storage.get_stats().unwrap();
        assert_eq!(stats2.total_chunks, 0);
    }
}
