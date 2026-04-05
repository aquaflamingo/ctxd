# ctxd

**Local-first semantic code search for AI coding assistants**

`ctxd` is a high-performance semantic code search tool built in Rust that indexes your codebase into a local vector database, enabling AI assistants like Claude Code to query relevant code snippets without loading entire directory structures into context.

## Features

- **Hybrid Search:** Combines semantic (vector) and keyword (BM25) search for best results
- **Rich Filtering:** Filter by file extension, directory, chunk type, language, and branch
- **Result Enhancement:** De-duplication, context expansion, and recency ranking
- **Local-First:** All data stays on your machine - no cloud dependencies
- **Incremental Indexing:** Only re-indexes changed files for fast updates
- **Multi-Language Support:** AST-based chunking for Python, JavaScript, TypeScript, Go, and Markdown
- **MCP Integration:** Native integration with Claude Code via Model Context Protocol
- **CLI Interface:** Full-featured command-line interface
- **Production Ready:** Retry logic, fallback chunking, query caching, and health monitoring

## Installation

### Build from Source

```bash
# Clone the repository
git clone <repository-url>
cd ctxd

# Build release binary (pure Rust, no Python required)
cargo build --release

# Binary will be at: ctxd-core/target/release/ctxd
```

### ONNX Model Setup (Optional - Python only for one-time conversion)

The runtime is **pure Rust** with no Python dependencies. Python is only needed if you want to convert ML models to ONNX format yourself.

**Option 1: Use pre-converted models (recommended)**
- Download pre-converted ONNX models from releases
- No Python installation needed

**Option 2: Convert models yourself (requires Python)**
```bash
# Install Python dependencies (one-time only)
pip install sentence-transformers transformers torch

# Export model to ONNX format
python ctxd-core/tools/export_model_to_onnx.py
```

After conversion, the Python dependencies can be removed - the Rust runtime loads ONNX models directly.

## Quick Start

### 1. Initialize ctxd in your project

```bash
cd /path/to/your/project
ctxd init
```

This creates a `.ctxd/` directory with configuration and vector database.

### 2. Index your codebase

```bash
# Index current directory
ctxd index

# Index specific path
ctxd index src/

# Force re-index all files
ctxd index --force

# Tag with git branch
ctxd index --branch main
```

### 3. Search your code

```bash
# Semantic search
ctxd search "authentication function"

# Search with filters
ctxd search "database connection" --ext .py --dir src/

# Hybrid search (default)
ctxd search "error handling" --mode hybrid

# Get index statistics
ctxd status

# Health check
ctxd health
```

## MCP Integration with Claude Code

`ctxd` integrates with Claude Code through the Model Context Protocol (MCP), allowing Claude to search your indexed codebase directly.

### Setup

1. **Build the MCP server**:

```bash
cd ctxd-core
cargo build --release --features mcp
```

2. **Add to Claude Code**:

```bash
claude add mcp --transport stdio ctxd -- /path/to/ctxd-core/target/release/ctxd-mcp
```

3. **Restart Claude Code** to load the MCP server.

### Available Tools

Once configured, Claude Code will have access to these tools:

#### `ctx_search`

Search for code semantically across your indexed codebase with advanced filtering and hybrid search.

**Parameters:**

- `query` (string, required): Natural language search query
- `limit` (int, optional): Maximum results to return (default: 10)
- `file_filter` (string, optional): Glob pattern to filter files (e.g., "*.py", "src/**")
- `branch` (string, optional): Filter by git branch (e.g., "main", "develop")
- `extensions` (list[string], optional): Filter by file extensions (e.g., [".py", ".js"])
- `directories` (list[string], optional): Filter by directory prefixes (e.g., ["src/", "lib/"])
- `chunk_types` (list[string], optional): Filter by chunk type (e.g., ["function", "class"])
- `languages` (list[string], optional): Filter by programming language (e.g., ["python", "javascript"])
- `mode` (string, optional): Search mode - "vector", "fts", or "hybrid" (default: from config)
- `expand_context` (bool, optional): Include surrounding lines from source files (default: from config)
- `deduplicate` (bool, optional): Remove overlapping chunks (default: from config)

**Example usage by Claude:**

```
Search for "database connection pooling" in your codebase

Search for "authentication" only in Python functions in the src/ directory

Search for "error handling" using hybrid search mode
```

#### `ctx_status`

Get statistics about the indexed codebase.

**Returns:**

- Total files and chunks indexed
- Index size
- Languages detected
- Last indexed timestamp

#### `ctx_index`

Trigger indexing of files in the project.

**Parameters:**

- `path` (string, optional): Path to index relative to project root (default: ".")
- `force` (bool, optional): Force re-indexing of unchanged files (default: false)

### Usage Tips

- **Index regularly**: Run `ctxd index` after significant code changes
- **File filters**: Use glob patterns in `ctx_search` to narrow results to specific files
- **Token savings**: Claude can search thousands of files without loading them into context

## Configuration

Configuration is stored in `.ctxd/config.toml`. You can customize:

### Indexer Settings

```toml
[indexer]
exclude = [
    "node_modules",
    "*.min.js",
    "dist",
    "build",
    ".venv",
    "venv",
    "__pycache__",
    "*.pyc",
    ".git",
    ".ctxd",
]
max_file_size = 1048576  # 1MB
max_chunk_size = 500
chunk_overlap = 50
```

### Embeddings Settings

```toml
[embeddings]
model = "all-MiniLM-L6-v2"  # sentence-transformers model
batch_size = 32
```

### Search Settings

```toml
[search]
default_limit = 10
min_score = 0.3  # Minimum similarity score (0-1)

# Hybrid search
mode = "hybrid"           # "vector", "fts", or "hybrid"
fts_weight = 0.5          # BM25 weight for hybrid mode (0.0-1.0)

# Result enhancement
deduplicate = true        # Remove overlapping chunks from same file
overlap_threshold = 0.5   # Overlap percentage threshold (0.0-1.0)
expand_context = false    # Include surrounding lines from source files
context_lines_before = 3  # Lines to include before chunk
context_lines_after = 3   # Lines to include after chunk
recency_weight = 0.1      # Recency boost for tie-breaking (0.0-1.0)
```

### Performance Settings

```toml
[performance]
max_workers = 8                # Parallel indexing threads
parallel_enabled = true
batch_embedding = true
query_cache_enabled = true     # LRU cache for search results
query_cache_size = 100
```

### Search Modes Explained

**Vector Mode** (`mode = "vector"`):

- Pure semantic search using embedding similarity
- Best for conceptual queries like "error handling" or "database connection"
- May miss exact keyword matches

**FTS Mode** (`mode = "fts"`):

- Full-text keyword search using BM25 ranking
- Best for exact terms like "authenticate_user" or specific identifiers
- May miss semantically similar but differently worded code

**Hybrid Mode** (`mode = "hybrid"`, recommended):

- Combines vector and FTS search using Reciprocal Rank Fusion (RRF)
- Best of both worlds: finds semantically similar code AND exact keyword matches
- Recommended for most use cases

## Supported Languages

- **AST-based chunking:** Python, JavaScript, TypeScript, Go
- **Paragraph-based chunking:** Rust, Java, C, C++, Markdown, JSON, YAML, TOML, and more

New language support can be added by implementing custom chunking strategies.

## Development

### Running Tests

```bash
# Run all tests
cargo test

# Run with coverage
cargo test -- --nocapture

# Run performance benchmarks (requires ONNX model)
cargo test --test performance_tests -- --ignored --nocapture

# Run criterion benchmarks
cargo bench
```

See [TESTING.md](./ctxd-core/TESTING.md) for detailed testing documentation.

### Project Structure

```
ctxd/
├── ctxd-core/              # Main Rust crate
│   ├── src/
│   │   ├── embeddings.rs   # ONNX embedding generation
│   │   ├── chunker.rs      # Tree-sitter code chunking
│   │   ├── indexer/        # Indexing pipeline
│   │   ├── storage/        # Tantivy + Parquet storage
│   │   ├── search/         # Hybrid search engine
│   │   ├── cli/            # Command-line interface
│   │   └── mcp/            # MCP server
│   ├── tools/              # Utilities
│   │   └── export_model_to_onnx.py  # ONNX model export
│   └── tests/              # Test suite
└── .ctxd/                  # Runtime data (created by init)
    ├── config.toml         # Project configuration
    └── data/               # Tantivy index + Parquet vectors
```

## How It Works

1. **File Discovery**: Scans project directory respecting `.gitignore`
2. **Language Detection**: Identifies programming language from file extension
3. **Chunking**: Splits files into semantic chunks (functions, classes, paragraphs)
4. **Embedding Generation**: Converts chunks to 384-dim vectors using ONNX Runtime
5. **Vector Storage**: Stores chunks with embeddings in Tantivy + Parquet
6. **Hybrid Search**: Combines vector similarity and BM25 keyword search
7. **MCP Integration**: Exposes search tools to Claude Code

## Performance

The Rust implementation provides significant performance improvements:

- **Parallel Processing**: Multi-threaded indexing and searching
- **Query Caching**: LRU cache for 50-70% speedup on repeated queries
- **Batch Embeddings**: Efficient batch processing of embeddings
- **Retry Logic**: Automatic retry with exponential backoff
- **Fallback Chunking**: 100% indexing success rate with line-based fallback

## Migration History

This project represents a complete Python → Rust migration completed in 6 phases. See [RUSTMIG.md](./RUSTMIG.md) for full migration details.

## License

GPLv3 - See [LICENSE.md](./LICENSE.md) for license information.

## Contributing

Contributions are welcome! Please open an issue or submit a pull request.
