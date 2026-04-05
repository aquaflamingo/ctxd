//! LanceDB storage implementation
//!
//! NOTE: This is currently a simplified implementation due to dependency conflicts
//! with the lancedb crate. The actual LanceDB integration will be completed once
//! upstream dependencies are resolved.
//!
//! For now, this provides a file-based storage using serde_json for persistence,
//! which maintains the same API but with reduced performance.

use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::sync::RwLock;

use crate::models::{CodeChunk, IndexStats};
use crate::error::{CtxdError, CtxdResult};
use crate::storage::VectorStorage;

/// Simplified LanceDB-compatible storage
///
/// This implementation uses JSON file storage instead of actual LanceDB
/// until dependency conflicts are resolved. It maintains the same API
/// for compatibility.
pub struct LanceDbStorage {
    db_path: PathBuf,
    table_name: String,
    chunks: RwLock<Vec<CodeChunk>>,
    initialized: bool,
}

impl LanceDbStorage {
    /// Create a new LanceDB storage instance
    ///
    /// # Arguments
    /// * `db_path` - Path to the database directory
    /// * `table_name` - Name of the table to use
    ///
    /// # Returns
    /// * `CtxdResult<Self>` - New storage instance
    pub fn new<P: AsRef<Path>>(db_path: P, table_name: &str) -> CtxdResult<Self> {
        let db_path = db_path.as_ref().to_path_buf();

        // Create database directory if it doesn't exist
        if !db_path.exists() {
            std::fs::create_dir_all(&db_path)
                .map_err(|e| CtxdError::Storage(format!("Failed to create db directory: {}", e)))?;
        }

        Ok(Self {
            db_path,
            table_name: table_name.to_string(),
            chunks: RwLock::new(Vec::new()),
            initialized: false,
        })
    }

    /// Get the path to the storage file
    fn storage_file_path(&self) -> PathBuf {
        self.db_path.join(format!("{}.json", self.table_name))
    }

    /// Load chunks from disk
    fn load_chunks(&self) -> CtxdResult<Vec<CodeChunk>> {
        let path = self.storage_file_path();

        if !path.exists() {
            return Ok(Vec::new());
        }

        let content = std::fs::read_to_string(&path)
            .map_err(|e| CtxdError::Storage(format!("Failed to read storage file: {}", e)))?;

        if content.trim().is_empty() {
            return Ok(Vec::new());
        }

        serde_json::from_str(&content)
            .map_err(|e| CtxdError::Storage(format!("Failed to parse storage file: {}", e)))
    }

    /// Save chunks to disk
    fn save_chunks(&self, chunks: &[CodeChunk]) -> CtxdResult<()> {
        let path = self.storage_file_path();

        let content = serde_json::to_string_pretty(chunks)
            .map_err(|e| CtxdError::Storage(format!("Failed to serialize chunks: {}", e)))?;

        std::fs::write(&path, content)
            .map_err(|e| CtxdError::Storage(format!("Failed to write storage file: {}", e)))?;

        Ok(())
    }
}

impl VectorStorage for LanceDbStorage {
    fn add_chunks(&mut self, new_chunks: Vec<CodeChunk>) -> CtxdResult<()> {
        let mut chunks = self.chunks.write().unwrap();
        chunks.extend(new_chunks);

        // Persist to disk
        self.save_chunks(&chunks)?;

        Ok(())
    }

    fn delete_by_path(&mut self, path: &str) -> CtxdResult<usize> {
        let mut chunks = self.chunks.write().unwrap();

        let initial_len = chunks.len();
        chunks.retain(|c| c.path != path);
        let deleted_count = initial_len - chunks.len();

        // Persist to disk
        if deleted_count > 0 {
            self.save_chunks(&chunks)?;
        }

        Ok(deleted_count)
    }

    fn get_file_hash(&self, path: &str) -> CtxdResult<Option<String>> {
        let chunks = self.chunks.read().unwrap();

        Ok(chunks.iter()
            .find(|c| c.path == path)
            .map(|c| c.file_hash.clone()))
    }

    fn get_indexed_files(&self) -> CtxdResult<Vec<String>> {
        let chunks = self.chunks.read().unwrap();

        let mut paths: Vec<String> = chunks.iter()
            .map(|c| c.path.clone())
            .collect();

        paths.sort();
        paths.dedup();

        Ok(paths)
    }

    fn get_indexed_files_by_branch(&self, branch: &str) -> CtxdResult<Vec<String>> {
        let chunks = self.chunks.read().unwrap();

        let mut paths: Vec<String> = chunks.iter()
            .filter(|c| c.branch.as_ref().map(|b| b.as_str()) == Some(branch))
            .map(|c| c.path.clone())
            .collect();

        paths.sort();
        paths.dedup();

        Ok(paths)
    }

    fn get_stats(&self) -> CtxdResult<IndexStats> {
        let chunks = self.chunks.read().unwrap();

        let mut stats = IndexStats::default();
        stats.total_chunks = chunks.len();

        // Count unique files
        let mut file_paths: Vec<&str> = chunks.iter().map(|c| c.path.as_str()).collect();
        file_paths.sort();
        file_paths.dedup();
        stats.total_files = file_paths.len();

        // Count by language
        let mut languages: HashMap<String, usize> = HashMap::new();
        for chunk in chunks.iter() {
            *languages.entry(chunk.language.clone()).or_insert(0) += 1;
        }
        stats.languages = languages;

        // Find latest indexed_at
        stats.last_indexed = chunks.iter()
            .map(|c| c.indexed_at)
            .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

        Ok(stats)
    }

    fn ensure_initialized(&mut self) -> CtxdResult<()> {
        if !self.initialized {
            // Load existing chunks from disk
            let loaded_chunks = self.load_chunks()?;
            let mut chunks = self.chunks.write().unwrap();
            *chunks = loaded_chunks;
            self.initialized = true;
        }

        Ok(())
    }

    fn get_all_chunks(&self) -> CtxdResult<Vec<CodeChunk>> {
        let chunks = self.chunks.read().unwrap();
        Ok(chunks.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_lancedb_storage_basic() {
        let temp = TempDir::new().unwrap();
        let mut storage = LanceDbStorage::new(temp.path(), "test_chunks").unwrap();

        storage.ensure_initialized().unwrap();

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
        assert_eq!(stats.total_files, 1);

        let hash = storage.get_file_hash("test.py").unwrap();
        assert_eq!(hash, Some("abc123".to_string()));

        let files = storage.get_indexed_files().unwrap();
        assert_eq!(files, vec!["test.py"]);

        let deleted = storage.delete_by_path("test.py").unwrap();
        assert_eq!(deleted, 1);

        let stats2 = storage.get_stats().unwrap();
        assert_eq!(stats2.total_chunks, 0);
    }

    #[test]
    fn test_persistence() {
        let temp = TempDir::new().unwrap();

        // Create storage and add chunks
        {
            let mut storage = LanceDbStorage::new(temp.path(), "test_chunks").unwrap();
            storage.ensure_initialized().unwrap();

            let chunk = CodeChunk {
                vector: vec![0.1; 384],
                text: "test".to_string(),
                path: "test.py".to_string(),
                start_line: 1,
                end_line: 1,
                chunk_type: "function".to_string(),
                name: None,
                language: "python".to_string(),
                file_hash: "abc123".to_string(),
                indexed_at: 1234567890.0,
                branch: None,
            };

            storage.add_chunks(vec![chunk]).unwrap();
        }

        // Create new storage instance and verify chunks were persisted
        {
            let mut storage = LanceDbStorage::new(temp.path(), "test_chunks").unwrap();
            storage.ensure_initialized().unwrap();

            let stats = storage.get_stats().unwrap();
            assert_eq!(stats.total_chunks, 1);
        }
    }

    #[test]
    fn test_get_indexed_files_by_branch() {
        let temp = TempDir::new().unwrap();
        let mut storage = LanceDbStorage::new(temp.path(), "test_chunks").unwrap();
        storage.ensure_initialized().unwrap();

        let chunk1 = CodeChunk {
            vector: vec![0.1; 384],
            text: "test".to_string(),
            path: "test1.py".to_string(),
            start_line: 1,
            end_line: 1,
            chunk_type: "function".to_string(),
            name: None,
            language: "python".to_string(),
            file_hash: "abc".to_string(),
            indexed_at: 1234567890.0,
            branch: Some("main".to_string()),
        };

        let chunk2 = CodeChunk {
            vector: vec![0.2; 384],
            text: "test2".to_string(),
            path: "test2.py".to_string(),
            start_line: 1,
            end_line: 1,
            chunk_type: "function".to_string(),
            name: None,
            language: "python".to_string(),
            file_hash: "def".to_string(),
            indexed_at: 1234567890.0,
            branch: Some("feature".to_string()),
        };

        storage.add_chunks(vec![chunk1, chunk2]).unwrap();

        let main_files = storage.get_indexed_files_by_branch("main").unwrap();
        assert_eq!(main_files, vec!["test1.py"]);

        let feature_files = storage.get_indexed_files_by_branch("feature").unwrap();
        assert_eq!(feature_files, vec!["test2.py"]);
    }
}
