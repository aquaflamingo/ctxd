//! Python bindings for ctxd-core using PyO3
//!
//! This module exposes the Rust implementations to Python for use in the
//! hybrid Python/Rust setup during Phase 1.

use pyo3::prelude::*;
use pyo3::types::{PyList, PyModule};
use pyo3::exceptions::PyValueError;

use crate::embeddings::EmbeddingModel as RustEmbeddingModel;
use crate::hasher::FileHasher as RustFileHasher;
use crate::chunker::{TreeSitterChunker as RustTreeSitterChunker, SupportedLanguage, CodeChunk as RustCodeChunk};
use crate::config::Config;
use crate::storage::lancedb::LanceDbStorage;
use crate::indexer::{IndexingPipeline, ProgressReporter};

use std::path::PathBuf;
use std::sync::Arc;

/// Python wrapper for EmbeddingModel
#[pyclass(name = "RustEmbeddings")]
struct PyEmbeddingModel {
    inner: RustEmbeddingModel,
}

#[pymethods]
impl PyEmbeddingModel {
    /// Create a new embedding model
    ///
    /// Args:
    ///     model_path: Path to the ONNX model file
    #[new]
    fn new(model_path: &str) -> PyResult<Self> {
        let inner = RustEmbeddingModel::new(model_path)
            .map_err(|e| PyValueError::new_err(format!("Failed to load model: {}", e)))?;

        Ok(Self { inner })
    }

    /// Get the embedding dimension
    fn dimension(&self) -> usize {
        self.inner.dimension()
    }

    /// Generate embedding for a single text
    ///
    /// Args:
    ///     text: Text to embed
    ///
    /// Returns:
    ///     List of floats representing the embedding vector
    fn embed_text(&self, text: &str) -> PyResult<Vec<f32>> {
        self.inner
            .embed_text(text)
            .map_err(|e| PyValueError::new_err(format!("Embedding failed: {}", e)))
    }

    /// Generate embeddings for multiple texts
    ///
    /// Args:
    ///     texts: List of texts to embed
    ///
    /// Returns:
    ///     List of embedding vectors (each is a list of floats)
    fn embed_batch(&self, texts: Vec<String>) -> PyResult<Vec<Vec<f32>>> {
        let text_refs: Vec<&str> = texts.iter().map(|s| s.as_str()).collect();
        self.inner
            .embed_batch(&text_refs)
            .map_err(|e| PyValueError::new_err(format!("Batch embedding failed: {}", e)))
    }
}

/// Python wrapper for FileHasher
#[pyclass(name = "RustFileHasher")]
struct PyFileHasher {
    inner: RustFileHasher,
}

#[pymethods]
impl PyFileHasher {
    /// Create a new file hasher
    #[new]
    fn new() -> Self {
        Self {
            inner: RustFileHasher::default(),
        }
    }

    /// Compute SHA256 hash of a file
    ///
    /// Args:
    ///     path: Path to the file
    ///
    /// Returns:
    ///     Hex-encoded SHA256 hash
    fn hash_file(&self, path: &str) -> PyResult<String> {
        self.inner
            .hash_file(path)
            .map_err(|e| PyValueError::new_err(format!("Hashing failed: {}", e)))
    }

    /// Compute SHA256 hash of bytes
    ///
    /// Args:
    ///     data: Bytes to hash
    ///
    /// Returns:
    ///     Hex-encoded SHA256 hash
    fn hash_bytes(&self, data: &[u8]) -> String {
        self.inner.hash_bytes(data)
    }

    /// Compute SHA256 hashes for multiple files in parallel
    ///
    /// Args:
    ///     paths: List of file paths
    ///
    /// Returns:
    ///     List of (path, hash) tuples
    fn hash_files_parallel(&self, paths: Vec<String>) -> PyResult<Vec<(String, String)>> {
        let pathbufs: Vec<_> = paths.iter().map(|p| std::path::PathBuf::from(p)).collect();

        self.inner
            .hash_files_parallel(&pathbufs)
            .map(|results| {
                results
                    .into_iter()
                    .map(|(path, hash)| (path.to_string_lossy().to_string(), hash))
                    .collect()
            })
            .map_err(|e| PyValueError::new_err(format!("Parallel hashing failed: {}", e)))
    }
}

/// Python-compatible chunk metadata
#[pyclass(name = "ChunkMetadata")]
#[derive(Clone)]
struct PyChunkMetadata {
    #[pyo3(get)]
    start_line: usize,
    #[pyo3(get)]
    end_line: usize,
    #[pyo3(get)]
    chunk_type: String,
    #[pyo3(get)]
    name: Option<String>,
}

/// Python-compatible code chunk
#[pyclass(name = "CodeChunk")]
struct PyCodeChunk {
    #[pyo3(get)]
    text: String,
    #[pyo3(get)]
    metadata: PyChunkMetadata,
}

/// Python wrapper for TreeSitterChunker
#[pyclass(name = "RustTreeSitterChunker")]
struct PyTreeSitterChunker {
    inner: RustTreeSitterChunker,
}

#[pymethods]
impl PyTreeSitterChunker {
    /// Create a new tree-sitter chunker
    ///
    /// Args:
    ///     language: Programming language ("python", "javascript", "typescript", "go")
    ///     small_file_threshold: Files with fewer lines are kept as single chunk
    ///     max_chunk_size: Maximum chunk size for fallback
    #[new]
    fn new(language: &str, small_file_threshold: usize, max_chunk_size: usize) -> PyResult<Self> {
        let lang = match language.to_lowercase().as_str() {
            "python" => SupportedLanguage::Python,
            "javascript" => SupportedLanguage::JavaScript,
            "typescript" => SupportedLanguage::TypeScript,
            "go" => SupportedLanguage::Go,
            _ => {
                return Err(PyValueError::new_err(format!(
                    "Unsupported language: {}. Supported: python, javascript, typescript, go",
                    language
                )))
            }
        };

        let inner = RustTreeSitterChunker::new(lang, small_file_threshold, max_chunk_size)
            .map_err(|e| PyValueError::new_err(format!("Failed to create chunker: {}", e)))?;

        Ok(Self { inner })
    }

    /// Chunk code into semantic units
    ///
    /// Args:
    ///     content: Source code to chunk
    ///     path: File path for logging
    ///
    /// Returns:
    ///     List of CodeChunk objects
    fn chunk(&mut self, content: &str, path: &str) -> PyResult<Vec<PyCodeChunk>> {
        let chunks = self
            .inner
            .chunk(content, path)
            .map_err(|e| PyValueError::new_err(format!("Chunking failed: {}", e)))?;

        Ok(chunks
            .into_iter()
            .map(|chunk| PyCodeChunk {
                text: chunk.text,
                metadata: PyChunkMetadata {
                    start_line: chunk.metadata.start_line,
                    end_line: chunk.metadata.end_line,
                    chunk_type: chunk.metadata.chunk_type,
                    name: chunk.metadata.name,
                },
            })
            .collect())
    }
}

/// Python wrapper for the full indexing pipeline
#[pyclass(name = "RustIndexer")]
struct PyIndexingPipeline {
    config_path: Option<PathBuf>,
    db_path: PathBuf,
    model_path: PathBuf,
    pipeline: Option<IndexingPipeline>,
}

#[pymethods]
impl PyIndexingPipeline {
    /// Create a new indexer
    ///
    /// Args:
    ///     config_path: Path to TOML configuration file (optional)
    ///     db_path: Path to LanceDB storage directory
    ///     model_path: Path to the ONNX embedding model
    #[new]
    fn new(config_path: Option<String>, db_path: String, model_path: String) -> Self {
        Self {
            config_path: config_path.map(PathBuf::from),
            db_path: PathBuf::from(db_path),
            model_path: PathBuf::from(model_path),
            pipeline: None,
        }
    }

    /// Initialize the pipeline (lazy initialization)
    fn initialize(&mut self) -> PyResult<()> {
        if self.pipeline.is_some() {
            return Ok(()); // Already initialized
        }

        // Load configuration
        let config = if let Some(ref config_path) = self.config_path {
            Config::from_file(config_path)
                .map_err(|e| PyValueError::new_err(format!("Failed to load config: {}", e)))?
        } else {
            Config::default()
        };

        // Create storage
        let storage = Box::new(
            LanceDbStorage::new(&self.db_path, "code_chunks")
                .map_err(|e| PyValueError::new_err(format!("Failed to create storage: {}", e)))?
        );

        // Load embedding model
        let embeddings = RustEmbeddingModel::new(self.model_path.to_str().unwrap())
            .map_err(|e| PyValueError::new_err(format!("Failed to load embeddings: {}", e)))?;

        // Create pipeline
        let pipeline = IndexingPipeline::new(config, storage, embeddings);

        self.pipeline = Some(pipeline);
        Ok(())
    }

    /// Index a path
    ///
    /// Args:
    ///     path: Path to index (file or directory)
    ///     force: Force reindexing even if files haven't changed
    ///     branch: Git branch name (optional, auto-detected)
    ///     progress_callback: Optional Python callback function for progress updates
    ///
    /// Returns:
    ///     Dictionary with indexing stats:
    ///     - total_files: Number of files indexed
    ///     - total_chunks: Number of chunks created
    ///     - total_size_bytes: Total size of indexed content
    ///     - languages: Dictionary of language -> chunk count
    fn index_path(
        &mut self,
        path: String,
        force: bool,
        branch: Option<String>,
        progress_callback: Option<PyObject>,
    ) -> PyResult<pyo3::Py<pyo3::types::PyDict>> {
        // Ensure initialized
        if self.pipeline.is_none() {
            self.initialize()?;
        }

        let pipeline = self.pipeline.as_mut().unwrap();

        // Set up progress reporter if callback provided
        if let Some(callback) = progress_callback {
            // We need to know total files first - do a quick discovery
            let config = Config::default(); // Use same config
            let discovery = crate::indexer::FileDiscovery::new(config);
            let files = discovery.discover_files(&path)
                .map_err(|e| PyValueError::new_err(format!("File discovery failed: {}", e)))?;

            let mut reporter = ProgressReporter::new(files.len());
            reporter.set_callback(callback);
            pipeline.set_progress_reporter(reporter);
        }

        // Run indexing
        let stats = pipeline
            .index_path(&path, force, branch)
            .map_err(|e| PyValueError::new_err(format!("Indexing failed: {}", e)))?;

        // Convert stats to Python dict
        Python::with_gil(|py| {
            let dict = pyo3::types::PyDict::new_bound(py);
            dict.set_item("total_files", stats.total_files)?;
            dict.set_item("total_chunks", stats.total_chunks)?;
            dict.set_item("total_size_bytes", stats.total_size_bytes)?;

            // Convert languages HashMap to dict
            let lang_dict = pyo3::types::PyDict::new_bound(py);
            for (lang, count) in stats.languages {
                lang_dict.set_item(lang, count)?;
            }
            dict.set_item("languages", lang_dict)?;

            if let Some(last_indexed) = stats.last_indexed {
                dict.set_item("last_indexed", last_indexed)?;
            }

            Ok(dict.unbind())
        })
    }
}

/// Python module definition
#[pymodule]
fn ctxd_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyEmbeddingModel>()?;
    m.add_class::<PyFileHasher>()?;
    m.add_class::<PyTreeSitterChunker>()?;
    m.add_class::<PyCodeChunk>()?;
    m.add_class::<PyChunkMetadata>()?;
    m.add_class::<PyIndexingPipeline>()?;
    Ok(())
}
