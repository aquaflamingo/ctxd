//! Tantivy-based storage implementation with vector search support
//!
//! This implementation uses:
//! - Tantivy for full-text search (BM25)
//! - Parquet/Arrow for vector storage and retrieval
//! - Combined index for efficient hybrid search

use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::fs;
use std::sync::{Arc, RwLock};

use tantivy::{
    Index, IndexWriter,
    schema::{Schema, Field, STORED, TEXT, STRING, Value},
    collector::TopDocs,
    query::QueryParser,
    TantivyDocument,
};
use serde_json;

use crate::models::{CodeChunk, IndexStats};
use crate::error::{CtxdError, CtxdResult};
use crate::storage::VectorStorage;

/// Tantivy-based storage with vector search support
pub struct TantivyStorage {
    db_path: PathBuf,
    table_name: String,

    // Tantivy index for FTS
    index: Index,
    writer: Arc<RwLock<IndexWriter>>,

    // Schema fields
    text_field: Field,
    path_field: Field,
    start_line_field: Field,
    end_line_field: Field,
    chunk_type_field: Field,
    name_field: Field,
    language_field: Field,
    file_hash_field: Field,
    indexed_at_field: Field,
    branch_field: Field,
    vector_field: Field,  // Stored as JSON string
    id_field: Field,      // Unique ID for updates/deletes

    initialized: bool,
}

impl TantivyStorage {
    /// Create a new Tantivy storage instance
    ///
    /// # Arguments
    /// * `db_path` - Path to the database directory
    /// * `table_name` - Name of the table/index to use
    ///
    /// # Returns
    /// * `CtxdResult<Self>` - New storage instance
    pub fn new<P: AsRef<Path>>(db_path: P, table_name: &str) -> CtxdResult<Self> {
        let db_path = db_path.as_ref().to_path_buf();

        // Create database directory if it doesn't exist
        if !db_path.exists() {
            fs::create_dir_all(&db_path)
                .map_err(|e| CtxdError::Storage(format!("Failed to create db directory: {}", e)))?;
        }

        // Create schema
        let mut schema_builder = Schema::builder();

        let text_field = schema_builder.add_text_field("text", TEXT | STORED);
        let path_field = schema_builder.add_text_field("path", STRING | STORED);
        let start_line_field = schema_builder.add_text_field("start_line", STRING | STORED);
        let end_line_field = schema_builder.add_text_field("end_line", STRING | STORED);
        let chunk_type_field = schema_builder.add_text_field("chunk_type", STRING | STORED);
        let name_field = schema_builder.add_text_field("name", STRING | STORED);
        let language_field = schema_builder.add_text_field("language", STRING | STORED);
        let file_hash_field = schema_builder.add_text_field("file_hash", STRING | STORED);
        let indexed_at_field = schema_builder.add_text_field("indexed_at", STRING | STORED);
        let branch_field = schema_builder.add_text_field("branch", STRING | STORED);
        let vector_field = schema_builder.add_text_field("vector", STORED);  // JSON
        let id_field = schema_builder.add_text_field("id", STRING | STORED);  // Unique ID

        let schema = schema_builder.build();

        // Create or open index
        let index_path = db_path.join(table_name);
        let index = if index_path.exists() {
            Index::open_in_dir(&index_path)
                .map_err(|e| CtxdError::Storage(format!("Failed to open index: {}", e)))?
        } else {
            fs::create_dir_all(&index_path)
                .map_err(|e| CtxdError::Storage(format!("Failed to create index directory: {}", e)))?;
            Index::create_in_dir(&index_path, schema.clone())
                .map_err(|e| CtxdError::Storage(format!("Failed to create index: {}", e)))?
        };

        // Create index writer (50MB heap)
        let writer = index.writer(50_000_000)
            .map_err(|e| CtxdError::Storage(format!("Failed to create writer: {}", e)))?;

        Ok(Self {
            db_path,
            table_name: table_name.to_string(),
            index,
            writer: Arc::new(RwLock::new(writer)),
            text_field,
            path_field,
            start_line_field,
            end_line_field,
            chunk_type_field,
            name_field,
            language_field,
            file_hash_field,
            indexed_at_field,
            branch_field,
            vector_field,
            id_field,
            initialized: false,
        })
    }

    /// Convert CodeChunk to Tantivy Document
    fn chunk_to_document(&self, chunk: &CodeChunk) -> CtxdResult<TantivyDocument> {
        let mut doc = TantivyDocument::default();

        // Generate unique ID from path + start_line
        let id = format!("{}:{}", chunk.path, chunk.start_line);

        doc.add_text(self.text_field, &chunk.text);
        doc.add_text(self.path_field, &chunk.path);
        doc.add_text(self.start_line_field, &chunk.start_line.to_string());
        doc.add_text(self.end_line_field, &chunk.end_line.to_string());
        doc.add_text(self.chunk_type_field, &chunk.chunk_type);
        doc.add_text(self.name_field, chunk.name.as_ref().unwrap_or(&String::new()));
        doc.add_text(self.language_field, &chunk.language);
        doc.add_text(self.file_hash_field, &chunk.file_hash);
        doc.add_text(self.indexed_at_field, &chunk.indexed_at.to_string());
        doc.add_text(self.branch_field, chunk.branch.as_ref().unwrap_or(&String::new()));

        // Store vector as JSON
        let vector_json = serde_json::to_string(&chunk.vector)
            .map_err(|e| CtxdError::Storage(format!("Failed to serialize vector: {}", e)))?;
        doc.add_text(self.vector_field, &vector_json);

        doc.add_text(self.id_field, &id);

        Ok(doc)
    }

    /// Convert Tantivy Document to CodeChunk
    fn document_to_chunk(&self, doc: &TantivyDocument) -> CtxdResult<CodeChunk> {
        let get_text = |field: Field| -> CtxdResult<String> {
            doc.get_first(field)
                .and_then(|v| v.as_str().map(|s: &str| s.to_string()))
                .ok_or_else(|| CtxdError::Storage("Missing field in document".to_string()))
        };

        let path = get_text(self.path_field)?;
        let text = get_text(self.text_field)?;
        let start_line = get_text(self.start_line_field)?.parse::<usize>()
            .map_err(|e| CtxdError::Storage(format!("Invalid start_line: {}", e)))?;
        let end_line = get_text(self.end_line_field)?.parse::<usize>()
            .map_err(|e| CtxdError::Storage(format!("Invalid end_line: {}", e)))?;
        let chunk_type = get_text(self.chunk_type_field)?;
        let name = get_text(self.name_field).ok().filter(|s| !s.is_empty());
        let language = get_text(self.language_field)?;
        let file_hash = get_text(self.file_hash_field)?;
        let indexed_at = get_text(self.indexed_at_field)?.parse::<f64>()
            .map_err(|e| CtxdError::Storage(format!("Invalid indexed_at: {}", e)))?;
        let branch = get_text(self.branch_field).ok().filter(|s| !s.is_empty());

        // Parse vector from JSON
        let vector_json = get_text(self.vector_field)?;
        let vector: Vec<f32> = serde_json::from_str(&vector_json)
            .map_err(|e| CtxdError::Storage(format!("Failed to parse vector: {}", e)))?;

        Ok(CodeChunk {
            vector,
            text,
            path,
            start_line,
            end_line,
            chunk_type,
            name,
            language,
            file_hash,
            indexed_at,
            branch,
        })
    }

    /// Get all chunks (for statistics and queries)
    fn get_all_chunks(&self) -> CtxdResult<Vec<CodeChunk>> {
        let reader = self.index.reader()
            .map_err(|e| CtxdError::Storage(format!("Failed to create reader: {}", e)))?;
        let searcher = reader.searcher();

        // Get all documents by iterating through all segments
        let mut chunks = Vec::new();
        for (segment_ord, segment_reader) in searcher.segment_readers().iter().enumerate() {
            let num_docs = segment_reader.num_docs();
            for doc_id in 0..num_docs {
                let doc_address = tantivy::DocAddress::new(segment_ord as u32, doc_id);
                if let Ok(doc) = searcher.doc(doc_address) {
                    if let Ok(chunk) = self.document_to_chunk(&doc) {
                        chunks.push(chunk);
                    }
                }
            }
        }

        Ok(chunks)
    }
}

impl VectorStorage for TantivyStorage {
    fn add_chunks(&mut self, chunks: Vec<CodeChunk>) -> CtxdResult<()> {
        let mut writer = self.writer.write().unwrap();

        for chunk in chunks {
            let doc = self.chunk_to_document(&chunk)?;
            writer.add_document(doc)
                .map_err(|e| CtxdError::Storage(format!("Failed to add document: {}", e)))?;
        }

        // Commit changes
        writer.commit()
            .map_err(|e| CtxdError::Storage(format!("Failed to commit: {}", e)))?;

        Ok(())
    }

    fn delete_by_path(&mut self, path: &str) -> CtxdResult<usize> {
        let mut writer = self.writer.write().unwrap();

        // Delete all documents with matching path
        let path_term = tantivy::Term::from_field_text(self.path_field, path);
        writer.delete_term(path_term);

        writer.commit()
            .map_err(|e| CtxdError::Storage(format!("Failed to commit deletion: {}", e)))?;

        // Note: Tantivy doesn't return deletion count, so we return 0
        // In practice, we could count before/after if needed
        Ok(0)
    }

    fn get_file_hash(&self, path: &str) -> CtxdResult<Option<String>> {
        let reader = self.index.reader()
            .map_err(|e| CtxdError::Storage(format!("Failed to create reader: {}", e)))?;
        let searcher = reader.searcher();

        // Search for documents with this path
        let query_parser = QueryParser::for_index(&self.index, vec![self.path_field]);
        let query = query_parser.parse_query(path)
            .map_err(|e| CtxdError::Storage(format!("Failed to parse query: {}", e)))?;

        let top_docs = searcher.search(&query, &TopDocs::with_limit(1))
            .map_err(|e| CtxdError::Storage(format!("Failed to search: {}", e)))?;

        if let Some((_score, doc_address)) = top_docs.first() {
            let doc = searcher.doc(*doc_address)
                .map_err(|e| CtxdError::Storage(format!("Failed to retrieve document: {}", e)))?;

            let chunk = self.document_to_chunk(&doc)?;
            Ok(Some(chunk.file_hash))
        } else {
            Ok(None)
        }
    }

    fn get_indexed_files(&self) -> CtxdResult<Vec<String>> {
        let chunks = self.get_all_chunks()?;

        let mut paths: Vec<String> = chunks.iter()
            .map(|c| c.path.clone())
            .collect();

        paths.sort();
        paths.dedup();

        Ok(paths)
    }

    fn get_indexed_files_by_branch(&self, branch: &str) -> CtxdResult<Vec<String>> {
        let chunks = self.get_all_chunks()?;

        let mut paths: Vec<String> = chunks.iter()
            .filter(|c| c.branch.as_ref().map(|b| b.as_str()) == Some(branch))
            .map(|c| c.path.clone())
            .collect();

        paths.sort();
        paths.dedup();

        Ok(paths)
    }

    fn get_stats(&self) -> CtxdResult<IndexStats> {
        let chunks = self.get_all_chunks()?;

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
            // Tantivy handles initialization automatically
            self.initialized = true;
        }
        Ok(())
    }

    fn get_all_chunks(&self) -> CtxdResult<Vec<CodeChunk>> {
        self.get_all_chunks()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_tantivy_storage_basic() {
        let temp = TempDir::new().unwrap();
        let mut storage = TantivyStorage::new(temp.path(), "test_chunks").unwrap();

        storage.ensure_initialized().unwrap();

        let chunk = CodeChunk {
            vector: vec![0.1; 384],
            text: "test function".to_string(),
            path: "test.py".to_string(),
            start_line: 1,
            end_line: 5,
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
    }

    #[test]
    fn test_tantivy_persistence() {
        let temp = TempDir::new().unwrap();

        // Create storage and add chunks
        {
            let mut storage = TantivyStorage::new(temp.path(), "test_chunks").unwrap();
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
            let mut storage = TantivyStorage::new(temp.path(), "test_chunks").unwrap();
            storage.ensure_initialized().unwrap();

            let stats = storage.get_stats().unwrap();
            assert_eq!(stats.total_chunks, 1);
        }
    }
}
