# ctxd-core

High-performance Rust library for semantic code search.

`ctxd-core` is a pure Rust implementation of a semantic code search engine designed for AI coding assistants. It provides fast indexing, hybrid vector+keyword search, and a command-line interface with Model Context Protocol (MCP) server support.

## Features

- **Hybrid Search**: Combines semantic (vector) and keyword (BM25) search using Reciprocal Rank Fusion
- **High Performance**: Pure Rust implementation with parallel processing, query caching, and optimized indexing
- **Rich Filtering**: Filter by file extension, directory, chunk type, language, and git branch
- **Result Enhancement**: De-duplication, context expansion, and recency ranking
- **AST-Based Chunking**: Tree-sitter parsing for Python, JavaScript, TypeScript, Go, with fallback chunking
- **Local-First**: All data stays on your machine - no cloud dependencies
- **CLI Interface**: Full-featured command-line tool
- **MCP Server**: Native integration with Claude Code via Model Context Protocol

## Installation

### Prerequisites

- Rust 1.68 or newer (tested with 1.92.0)
- Python 3.10+ (only for one-time ONNX model export)

### Build from Source

```bash
# Build release binary
cargo build --release

# Binary will be at: target/release/ctxd

# Run tests
cargo test
```

### ONNX Model Setup

Before first use, export the embedding model to ONNX format:

```bash
# Install Python dependencies (one-time)
pip install sentence-transformers transformers torch

# Export model
python tools/export_model_to_onnx.py

# Or specify a different model
python tools/export_model_to_onnx.py --model all-MiniLM-L6-v2 --output .ctxd/all-MiniLM-L6-v2.onnx
```

This creates:
- `.ctxd/all-MiniLM-L6-v2.onnx` - The ONNX model file
- `.ctxd/tokenizer/` - Tokenizer configuration files

## Quick Start

### Initialize and Index

```bash
# Initialize ctxd in your project
ctxd init

# Index your codebase
ctxd index

# Index with options
ctxd index --force          # Force re-index
ctxd index --serial          # Disable parallel processing
ctxd index --branch main     # Tag chunks with git branch
```

### Search

```bash
# Semantic search
ctxd search "authentication function"

# Search with filters
ctxd search "database query" --ext .py --dir src/

# Keyword-only search
ctxd search "DatabaseConnection" --mode fts

# Vector-only search
ctxd search "error handling logic" --mode vector

# Hybrid search (default)
ctxd search "user authentication" --mode hybrid
```

### Other Commands

```bash
# Show index statistics
ctxd status

# Health check
ctxd health

# Clean index
ctxd clean

# Show version
ctxd version
```

## MCP Server

Build and run the MCP server for Claude Code integration:

```bash
# Build with MCP feature
cargo build --release --features mcp

# Run MCP server
./target/release/ctxd-mcp

# Or install via Claude Code:
claude add mcp --transport stdio ctxd -- ctxd-mcp
```

See [MCP documentation](./src/mcp/README.md) for more details.

## Architecture

### Core Modules

- **`embeddings.rs`**: ONNX-based semantic embedding generation (384-dim vectors)
- **`chunker.rs`**: Tree-sitter AST-based code chunking with fallback support
- **`indexer/`**: Parallel file discovery, processing, and indexing pipeline
- **`storage/`**: Tantivy-based full-text search + Parquet vector storage
- **`search/`**: Hybrid search engine with vector, FTS, and RRF fusion
- **`cli/`**: Command-line interface with rich formatting and progress bars
- **`mcp/`**: Model Context Protocol server implementation

### Phase 6 Features (Production Ready)

- **Retry Logic**: Configurable exponential backoff for transient failures
- **Fallback Chunking**: Line-based chunking when AST parsing fails
- **Query Cache**: LRU cache for search results (50-70% speedup on repeated queries)
- **Performance Metrics**: Collection and export of indexing/search metrics
- **Health Check**: Comprehensive system diagnostics

## Configuration

Configuration is stored in `.ctxd/config.toml`. Key sections:

### Indexer Settings

```toml
[indexer]
exclude = ["node_modules", "*.min.js", "dist", "build", ".venv", ".git"]
max_file_size = 1048576  # 1MB
max_chunk_size = 500
chunk_overlap = 50
small_file_threshold = 50
```

### Search Settings

```toml
[search]
default_limit = 10
min_score = 0.3

# Hybrid search
mode = "hybrid"           # "vector", "fts", or "hybrid"
fts_weight = 0.5          # BM25 weight for hybrid mode

# Result enhancement
deduplicate = true        # Remove overlapping chunks
expand_context = false    # Include surrounding lines
context_lines_before = 3
context_lines_after = 3
```

### Performance Settings

```toml
[performance]
max_workers = 8                # Parallel indexing threads
parallel_enabled = true
batch_embedding = true
query_cache_enabled = true
query_cache_size = 100
```

### Resilience Settings

```toml
[resilience]
max_retries = 3
retry_delay_ms = 500
retry_backoff = 2.0
fallback_chunker_enabled = true
```

## Performance

Optimizations include:
- Parallel file processing with rayon
- Batch embedding generation
- LRU query caching
- Efficient tree-sitter parsing with minimal allocations
- Retry logic with exponential backoff
- Fallback chunking for 100% indexing success rate

## Testing

```bash
# Run all tests
cargo test

# Run with output
cargo test -- --nocapture

# Run performance benchmarks (requires ONNX model)
cargo test --test performance_tests -- --ignored --nocapture

# Run benchmarks
cargo bench
```

See [TESTING.md](./TESTING.md) for detailed testing documentation.

## Migration History

This codebase represents a complete Python → Rust migration completed in 6 phases:

1. **Phase 1**: Core modules (embeddings, hasher, chunker)
2. **Phase 2**: Storage layer (Tantivy + Parquet)
3. **Phase 3**: Search engine and CLI
4. **Phase 4**: MCP server integration
5. **Phase 5**: Feature completeness
6. **Phase 6**: Polish & performance (query cache, retry logic, fallback chunking, metrics)

See [RUSTMIG.md](../RUSTMIG.md) for full migration details.

## License

See [LICENSE.md](../LICENSE.md) for license information.
