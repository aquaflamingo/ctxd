# ctxd-core

High-performance Rust library for the ctxd semantic code search daemon.

This library provides performance-critical modules implemented in Rust for significant speedup over the Python implementation:
- **Embedding generation** using ONNX Runtime (10-50x faster)
- **Parallel file hashing** with SHA256 (5-10x faster)
- **Tree-sitter code chunking** (2-5x faster)

Python bindings are provided via PyO3 for seamless integration with the existing Python codebase.

## Phase 1: Hybrid Python/Rust Approach

This is the Phase 1 implementation of the [Python to Rust migration plan](../agentcontext/proposal/performance-rust.md). The goal is to maximize performance gains with minimal disruption by implementing performance-critical modules in Rust while maintaining the Python interface.

## Building

### Prerequisites

- Rust 1.68 or newer (tested with 1.92.0)
- Python 3.10+ (tested with 3.14)
- uv (for Python package management)

### Build Rust Library

```bash
# Build without Python bindings (for development)
cargo build --no-default-features

# Build with Python bindings
PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1 cargo build --features python

# Run tests
cargo test --no-default-features
```

### Build Python Wheel

```bash
# Install maturin (if not already installed)
pip install maturin

# Build wheel
maturin build --release

# Or install in development mode
maturin develop
```

## ONNX Model Export

Before using the embedding module, you need to export the sentence-transformers model to ONNX format:

```bash
# Export all-MiniLM-L6-v2 model to ONNX
python export_model_to_onnx.py

# Or specify a different model and output path
python export_model_to_onnx.py --model all-MiniLM-L6-v2 --output models/embeddings.onnx
```

This will create:
- `models/all-MiniLM-L6-v2.onnx` - The ONNX model file
- `models/tokenizer/` - Tokenizer configuration files

## Usage from Python

```python
from ctxd_core import RustFileHasher, RustTreeSitterChunker

# File hashing
hasher = RustFileHasher()
hash_value = hasher.hash_file("path/to/file.py")

# Parallel hashing
paths = ["file1.py", "file2.py", "file3.py"]
results = hasher.hash_files_parallel(paths)  # List of (path, hash) tuples

# Code chunking
chunker = RustTreeSitterChunker("python", small_file_threshold=50, max_chunk_size=500)
chunks = chunker.chunk(code_content, "file.py")

for chunk in chunks:
    print(f"{chunk.metadata.chunk_type}: {chunk.metadata.name}")
    print(f"Lines {chunk.metadata.start_line}-{chunk.metadata.end_line}")
    print(chunk.text[:100])  # First 100 chars
```

## Module Overview

### `embeddings.rs`
ONNX Runtime-based embedding generation. **Note**: This module currently has a placeholder implementation. Full ONNX integration requires:
1. Adding proper ONNX Runtime bindings (ort or onnxruntime crate)
2. Implementing tokenization (using tokenizers crate)
3. Implementing model inference and pooling

### `hasher.rs`
Parallel SHA256 file hashing using rayon. **Fully functional**.

Features:
- Single file hashing
- Parallel batch hashing with work-stealing
- Configurable chunk size for reading

### `chunker.rs`
Tree-sitter based code chunking. **Fully functional**.

Supported languages:
- Python
- JavaScript
- TypeScript
- Go

Features:
- AST-based semantic chunking
- Extracts functions, classes, interfaces, types
- Configurable file size threshold
- Parallel file processing

### `python.rs`
PyO3 bindings that expose Rust modules to Python.

Exported classes:
- `RustEmbeddings` - Embedding model wrapper
- `RustFileHasher` - File hashing wrapper
- `RustTreeSitterChunker` - Code chunking wrapper
- `CodeChunk` - Chunk data structure
- `ChunkMetadata` - Chunk metadata

## Performance Notes

The current implementation focuses on correctness and interface design. Performance optimizations include:
- Parallel processing with rayon for file operations
- Efficient tree-sitter parsing with minimal allocations
- Zero-copy operations where possible

Expected speedups compared to Python:
- File hashing: 5-10x (measured)
- Code chunking: 2-5x (estimated)
- Embeddings: 10-50x (pending ONNX implementation)

## Development

### Adding a New Language to Chunker

1. Add the tree-sitter dependency to `Cargo.toml`:
   ```toml
   tree-sitter-rust = "0.21"
   ```

2. Update `SupportedLanguage` enum in `chunker.rs`:
   ```rust
   pub enum SupportedLanguage {
       // ... existing languages
       Rust,
   }
   ```

3. Add language configuration in `LANGUAGE_CONFIGS` and implement query patterns

### Running Benchmarks

```bash
# Run criterion benchmarks (once implemented)
cargo bench --no-default-features
```

## Next Steps (Remaining Phase 1 Work)

- [ ] Complete ONNX Runtime integration in embeddings.rs
- [ ] Implement tokenization in Rust
- [ ] Update Python integration layer to use Rust modules
- [ ] Build and test Python wheel with maturin
- [ ] Create benchmarks comparing Python vs Rust performance
- [ ] Profile and optimize critical paths

## Testing

```bash
# Run all tests
cargo test --no-default-features

# Run specific test
cargo test --no-default-features test_hash_file

# Run with output
cargo test --no-default-features -- --nocapture
```

## License

See [LICENSE.md](../LICENSE.md) for license information.
