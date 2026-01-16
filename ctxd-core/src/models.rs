//! Data models for ctxd
//!
//! This module defines the core data structures used throughout the indexing pipeline.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Code chunk with embedding vector
///
/// This struct matches the Python LanceDB schema exactly to ensure compatibility.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeChunk {
    /// 384-dimensional embedding vector (for all-MiniLM-L6-v2)
    pub vector: Vec<f32>,

    /// Code/text content of the chunk
    pub text: String,

    /// Relative file path
    pub path: String,

    /// Starting line number (1-indexed)
    pub start_line: usize,

    /// Ending line number (1-indexed, inclusive)
    pub end_line: usize,

    /// Type of chunk: "function", "class", "block", "paragraph"
    pub chunk_type: String,

    /// Name of the function/class if applicable
    pub name: Option<String>,

    /// Programming language
    pub language: String,

    /// SHA256 hash of the file (for incremental indexing)
    pub file_hash: String,

    /// Unix timestamp when indexed
    pub indexed_at: f64,

    /// Git branch when indexed
    pub branch: Option<String>,
}

/// Chunk metadata (without text/vector for lightweight operations)
#[derive(Debug, Clone)]
pub struct ChunkMetadata {
    pub start_line: usize,
    pub end_line: usize,
    pub chunk_type: String,
    pub name: Option<String>,
}

/// Indexing statistics
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IndexStats {
    /// Total number of files indexed
    pub total_files: usize,

    /// Total number of chunks created
    pub total_chunks: usize,

    /// Total size in bytes
    pub total_size_bytes: usize,

    /// Count of files by language
    pub languages: HashMap<String, usize>,

    /// Last indexing timestamp
    pub last_indexed: Option<f64>,
}

impl IndexStats {
    /// Increment file count and update language statistics
    pub fn increment_file(&mut self, language: &str) {
        self.total_files += 1;
        *self.languages.entry(language.to_string()).or_insert(0) += 1;
    }

    /// Increment chunk count
    pub fn increment_chunks(&mut self, count: usize) {
        self.total_chunks += count;
    }

    /// Add to total size
    pub fn add_size(&mut self, bytes: usize) {
        self.total_size_bytes += bytes;
    }

    /// Update last indexed timestamp to now
    pub fn update_timestamp(&mut self) {
        use std::time::{SystemTime, UNIX_EPOCH};
        self.last_indexed = Some(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs_f64()
        );
    }
}

impl std::fmt::Display for IndexStats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "Indexed {} files ({} chunks)", self.total_files, self.total_chunks)?;
        writeln!(f, "Total size: {:.2} MB", self.total_size_bytes as f64 / 1024.0 / 1024.0)?;

        if !self.languages.is_empty() {
            writeln!(f, "\nLanguages:")?;
            let mut lang_vec: Vec<_> = self.languages.iter().collect();
            lang_vec.sort_by_key(|(_, count)| std::cmp::Reverse(**count));

            for (lang, count) in lang_vec {
                writeln!(f, "  {}: {}", lang, count)?;
            }
        }

        Ok(())
    }
}

/// Result of processing a single file
#[derive(Debug, Clone)]
pub struct FileProcessingResult {
    /// Status of the processing
    pub status: ProcessingStatus,

    /// Number of chunks added (if indexed)
    pub chunks_added: usize,

    /// Error message if processing failed
    pub error: Option<String>,
}

/// Status of file processing
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessingStatus {
    /// File was successfully indexed
    Indexed,

    /// File was skipped (unchanged, empty, etc.)
    Skipped,

    /// Error occurred during processing
    Error,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_index_stats_increment() {
        let mut stats = IndexStats::default();

        stats.increment_file("python");
        stats.increment_file("python");
        stats.increment_file("javascript");
        stats.increment_chunks(10);
        stats.add_size(1024);

        assert_eq!(stats.total_files, 3);
        assert_eq!(stats.total_chunks, 10);
        assert_eq!(stats.total_size_bytes, 1024);
        assert_eq!(*stats.languages.get("python").unwrap(), 2);
        assert_eq!(*stats.languages.get("javascript").unwrap(), 1);
    }

    #[test]
    fn test_code_chunk_creation() {
        let chunk = CodeChunk {
            vector: vec![0.1; 384],
            text: "def hello(): pass".to_string(),
            path: "test.py".to_string(),
            start_line: 1,
            end_line: 1,
            chunk_type: "function".to_string(),
            name: Some("hello".to_string()),
            language: "python".to_string(),
            file_hash: "abc123".to_string(),
            indexed_at: 1234567890.0,
            branch: Some("main".to_string()),
        };

        assert_eq!(chunk.vector.len(), 384);
        assert_eq!(chunk.name.as_ref().unwrap(), "hello");
    }

    #[test]
    fn test_processing_result() {
        let result = FileProcessingResult {
            status: ProcessingStatus::Indexed,
            chunks_added: 5,
            error: None,
        };

        assert_eq!(result.status, ProcessingStatus::Indexed);
        assert_eq!(result.chunks_added, 5);
        assert!(result.error.is_none());
    }
}
