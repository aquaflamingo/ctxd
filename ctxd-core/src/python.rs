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

/// Python module definition
#[pymodule]
fn ctxd_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyEmbeddingModel>()?;
    m.add_class::<PyFileHasher>()?;
    m.add_class::<PyTreeSitterChunker>()?;
    m.add_class::<PyCodeChunk>()?;
    m.add_class::<PyChunkMetadata>()?;
    Ok(())
}
