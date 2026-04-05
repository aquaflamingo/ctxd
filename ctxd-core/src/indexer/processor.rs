//! Single file processing for indexing
//!
//! Handles the complete processing of a single file: hashing, chunking,
//! embedding generation, and storage.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::fs;
use std::time::SystemTime;

use crate::config::Config;
use crate::embeddings::EmbeddingModel;
use crate::hasher::FileHasher;
use crate::chunker::{TreeSitterChunker, SupportedLanguage};
use crate::storage::VectorStorage;
use crate::models::CodeChunk;

/// Result of processing a single file
#[derive(Debug, Clone)]
pub enum FileProcessingResult {
    /// File was successfully indexed with the given number of chunks
    Indexed { chunks_count: usize },

    /// File was skipped because it hasn't changed (hash match)
    Skipped { reason: String },

    /// File processing failed
    Failed { error: String },
}

/// File processor for indexing individual files
pub struct FileProcessor {
    config: Arc<Config>,
    embeddings: Arc<Mutex<EmbeddingModel>>,
    hasher: FileHasher,
}

impl FileProcessor {
    /// Create a new file processor
    ///
    /// # Arguments
    /// * `config` - Configuration
    /// * `embeddings` - Embedding model (wrapped in Arc<Mutex<>> for thread safety)
    pub fn new(config: Arc<Config>, embeddings: Arc<Mutex<EmbeddingModel>>) -> Self {
        Self {
            hasher: FileHasher::new(8192), // 8KB chunks for hashing
            config,
            embeddings,
        }
    }

    /// Process a single file for indexing
    ///
    /// # Arguments
    /// * `file_path` - Path to the file to index
    /// * `root_path` - Root path of the repository (for relative paths)
    /// * `storage` - Storage backend
    /// * `branch` - Git branch name (optional)
    /// * `force` - Force reindexing even if hash matches
    ///
    /// # Returns
    /// * `FileProcessingResult` with processing outcome
    pub fn process_file<P: AsRef<Path>>(
        &self,
        file_path: P,
        root_path: P,
        storage: &mut dyn VectorStorage,
        branch: Option<String>,
        force: bool,
    ) -> FileProcessingResult {
        let file_path = file_path.as_ref();
        let root_path = root_path.as_ref();

        // Get relative path for storage
        let rel_path = match file_path.strip_prefix(root_path) {
            Ok(p) => p.to_string_lossy().to_string(),
            Err(_) => file_path.to_string_lossy().to_string(),
        };

        // Step 1: Read file content
        let content = match fs::read_to_string(file_path) {
            Ok(c) => c,
            Err(e) => {
                return FileProcessingResult::Failed {
                    error: format!("Failed to read file: {}", e),
                };
            }
        };

        // Step 2: Compute file hash
        let file_hash = match self.hasher.hash_file(file_path) {
            Ok(h) => h,
            Err(e) => {
                return FileProcessingResult::Failed {
                    error: format!("Failed to hash file: {}", e),
                };
            }
        };

        // Step 3: Check if file has changed (incremental indexing)
        if !force {
            match storage.get_file_hash(&rel_path) {
                Ok(Some(stored_hash)) if stored_hash == file_hash => {
                    return FileProcessingResult::Skipped {
                        reason: "Hash unchanged".to_string(),
                    };
                }
                _ => {}
            }
        }

        // Step 4: Detect language from file extension
        let language_opt = detect_language(file_path);

        // Step 5: Chunk the file content
        let chunks = if let Some(supported_lang) = language_opt {
            // Use tree-sitter for supported languages
            let mut chunker = match TreeSitterChunker::new(
                supported_lang,
                self.config.indexer.small_file_threshold,
                self.config.indexer.max_chunk_size,
            ) {
                Ok(c) => c,
                Err(e) => {
                    return FileProcessingResult::Failed {
                        error: format!("Failed to create chunker: {}", e),
                    };
                }
            };

            match chunker.chunk(&content, &rel_path) {
                Ok(c) => c,
                Err(e) => {
                    return FileProcessingResult::Failed {
                        error: format!("Failed to chunk file: {}", e),
                    };
                }
            }
        } else {
            // For unsupported languages, create a simple text chunk
            vec![crate::chunker::CodeChunk {
                text: content.clone(),
                metadata: crate::chunker::ChunkMetadata {
                    start_line: 1,
                    end_line: content.lines().count(),
                    chunk_type: "text".to_string(),
                    name: None,
                },
            }]
        };

        if chunks.is_empty() {
            return FileProcessingResult::Skipped {
                reason: "No chunks generated".to_string(),
            };
        }

        // Get language name for storage
        let language_name = get_language_name(file_path);

        // Step 6: Generate embeddings for all chunks (with retry logic)
        let texts: Vec<String> = chunks.iter().map(|c| c.text.clone()).collect();
        let text_refs: Vec<&str> = texts.iter().map(|s| s.as_str()).collect();

        let embeddings = {
            use crate::retry::{retry_with_backoff, RetryConfig};

            let retry_config = RetryConfig::default();
            let emb_lock = Arc::clone(&self.embeddings);

            // Retry embedding generation on transient failures
            let result = retry_with_backoff(retry_config, || {
                let emb = emb_lock.lock().unwrap();
                emb.embed_batch(&text_refs)
                    .map_err(|e| format!("Embedding error: {}", e))
            });

            match result {
                Ok(e) => e,
                Err(e) => {
                    return FileProcessingResult::Failed {
                        error: format!("Failed to generate embeddings after retries: {}", e),
                    };
                }
            }
        };

        // Step 7: Create CodeChunk objects
        let indexed_at = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();

        let mut code_chunks = Vec::new();
        for (chunk, vector) in chunks.iter().zip(embeddings.iter()) {
            code_chunks.push(CodeChunk {
                vector: vector.clone(),
                text: chunk.text.clone(),
                path: rel_path.clone(),
                start_line: chunk.metadata.start_line,
                end_line: chunk.metadata.end_line,
                chunk_type: chunk.metadata.chunk_type.clone(),
                name: chunk.metadata.name.clone(),
                language: language_name.clone(),
                file_hash: file_hash.clone(),
                indexed_at,
                branch: branch.clone(),
            });
        }

        let chunks_count = code_chunks.len();

        // Step 8: Delete old chunks for this file
        if let Err(e) = storage.delete_by_path(&rel_path) {
            return FileProcessingResult::Failed {
                error: format!("Failed to delete old chunks: {}", e),
            };
        }

        // Step 9: Add new chunks to storage
        if let Err(e) = storage.add_chunks(code_chunks) {
            return FileProcessingResult::Failed {
                error: format!("Failed to add chunks: {}", e),
            };
        }

        FileProcessingResult::Indexed { chunks_count }
    }
}

/// Detect programming language from file extension for tree-sitter
///
/// Returns the SupportedLanguage if tree-sitter parsing is available.
///
/// # Arguments
/// * `path` - File path
///
/// # Returns
/// * Some(SupportedLanguage) if tree-sitter supports the language
/// * None if tree-sitter doesn't support the language
fn detect_language<P: AsRef<Path>>(path: P) -> Option<SupportedLanguage> {
    let path = path.as_ref();

    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    match extension {
        "py" | "pyw" | "pyi" => Some(SupportedLanguage::Python),
        "js" | "mjs" | "cjs" | "jsx" => Some(SupportedLanguage::JavaScript),
        "ts" => Some(SupportedLanguage::TypeScript),
        "tsx" => Some(SupportedLanguage::TypeScript), // TSX uses TypeScript parser
        "go" => Some(SupportedLanguage::Go),
        _ => None,
    }
}

/// Get language name string from file extension for storage
///
/// Maps file extensions to human-readable language names.
///
/// # Arguments
/// * `path` - File path
///
/// # Returns
/// * Language name (e.g., "python", "javascript", "rust")
/// * "text" for unknown extensions
fn get_language_name<P: AsRef<Path>>(path: P) -> String {
    let path = path.as_ref();

    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    match extension {
        "py" | "pyw" | "pyi" => "python",
        "js" | "mjs" | "cjs" => "javascript",
        "ts" => "typescript",
        "tsx" => "tsx",
        "jsx" => "javascript",
        "go" => "go",
        "rs" => "rust",
        "c" | "h" => "c",
        "cpp" | "cc" | "cxx" | "hpp" | "hxx" => "cpp",
        "java" => "java",
        "rb" => "ruby",
        "php" => "php",
        "swift" => "swift",
        "kt" | "kts" => "kotlin",
        "scala" => "scala",
        "sh" | "bash" => "bash",
        "sql" => "sql",
        "html" | "htm" => "html",
        "css" => "css",
        "json" => "json",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "xml" => "xml",
        "md" | "markdown" => "markdown",
        _ => "text",
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use crate::storage::lancedb::LanceDbStorage;

    #[test]
    fn test_detect_language() {
        // Test tree-sitter supported languages
        assert!(matches!(detect_language("test.py"), Some(SupportedLanguage::Python)));
        assert!(matches!(detect_language("test.js"), Some(SupportedLanguage::JavaScript)));
        assert!(matches!(detect_language("test.ts"), Some(SupportedLanguage::TypeScript)));
        assert!(matches!(detect_language("test.go"), Some(SupportedLanguage::Go)));

        // Unsupported languages
        assert!(detect_language("test.rs").is_none());
        assert!(detect_language("test.java").is_none());
    }

    #[test]
    fn test_get_language_name() {
        assert_eq!(get_language_name("test.py"), "python");
        assert_eq!(get_language_name("test.js"), "javascript");
        assert_eq!(get_language_name("test.ts"), "typescript");
        assert_eq!(get_language_name("test.tsx"), "tsx");
        assert_eq!(get_language_name("test.go"), "go");
        assert_eq!(get_language_name("test.rs"), "rust");
        assert_eq!(get_language_name("test.java"), "java");
        assert_eq!(get_language_name("test.rb"), "ruby");
        assert_eq!(get_language_name("test.unknown"), "text");
    }

    #[test]
    fn test_process_file_python() {
        let temp = TempDir::new().unwrap();
        let db_temp = TempDir::new().unwrap();

        // Create a Python test file
        let file_path = temp.path().join("test.py");
        fs::write(&file_path, "def hello():\n    print('world')\n").unwrap();

        // Setup
        let config = Arc::new(Config::default());
        let model_path = std::env::var("MODEL_PATH")
            .unwrap_or_else(|_| "models/all-MiniLM-L6-v2.onnx".to_string());

        // Skip test if model not available
        if !Path::new(&model_path).exists() {
            eprintln!("Skipping test - model not found at {}", model_path);
            return;
        }

        let embeddings = match EmbeddingModel::new(&model_path) {
            Ok(e) => Arc::new(Mutex::new(e)),
            Err(_) => {
                eprintln!("Skipping test - failed to load model");
                return;
            }
        };

        let mut storage = LanceDbStorage::new(db_temp.path(), "test_chunks").unwrap();
        storage.ensure_initialized().unwrap();

        let processor = FileProcessor::new(config, embeddings);

        // Process the file
        let root = temp.path().to_path_buf();
        let result = processor.process_file(
            &file_path,
            &root,
            &mut storage,
            Some("main".to_string()),
            false,
        );

        match result {
            FileProcessingResult::Indexed { chunks_count } => {
                assert!(chunks_count > 0);

                // Verify chunks were stored
                let stats = storage.get_stats().unwrap();
                assert_eq!(stats.total_chunks, chunks_count);
            }
            FileProcessingResult::Failed { error } => {
                panic!("Processing failed: {}", error);
            }
            FileProcessingResult::Skipped { reason } => {
                panic!("Processing was skipped: {}", reason);
            }
        }
    }

    #[test]
    fn test_incremental_indexing() {
        let temp = TempDir::new().unwrap();
        let db_temp = TempDir::new().unwrap();

        let file_path = temp.path().join("test.py");
        fs::write(&file_path, "def hello():\n    pass\n").unwrap();

        let config = Arc::new(Config::default());
        let model_path = std::env::var("MODEL_PATH")
            .unwrap_or_else(|_| "models/all-MiniLM-L6-v2.onnx".to_string());

        if !Path::new(&model_path).exists() {
            eprintln!("Skipping test - model not found");
            return;
        }

        let embeddings = match EmbeddingModel::new(&model_path) {
            Ok(e) => Arc::new(Mutex::new(e)),
            Err(_) => {
                eprintln!("Skipping test - failed to load model");
                return;
            }
        };

        let mut storage = LanceDbStorage::new(db_temp.path(), "test_chunks").unwrap();
        storage.ensure_initialized().unwrap();

        let processor = FileProcessor::new(config, embeddings);
        let root = temp.path().to_path_buf();

        // First indexing
        let result1 = processor.process_file(
            &file_path,
            &root,
            &mut storage,
            None,
            false,
        );

        assert!(matches!(
            result1,
            FileProcessingResult::Indexed { chunks_count: _ }
        ));

        // Second indexing without changes - should be skipped
        let result2 = processor.process_file(
            &file_path,
            &root,
            &mut storage,
            None,
            false,
        );

        assert!(matches!(
            result2,
            FileProcessingResult::Skipped { reason: _ }
        ));

        // Force reindexing
        let result3 = processor.process_file(
            &file_path,
            &root,
            &mut storage,
            None,
            true, // force = true
        );

        assert!(matches!(
            result3,
            FileProcessingResult::Indexed { chunks_count: _ }
        ));
    }
}
