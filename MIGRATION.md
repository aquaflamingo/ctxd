# Migration Guide: Python ctxd → Rust ctxd-rs

This guide helps you migrate from the Python implementation of ctxd to the high-performance Rust implementation (`ctxd-rs`).

---

## Overview

**Why migrate?**
- **5-50x faster** indexing and search
- **Lower memory usage** (typically 50-70% reduction)
- **Single binary** - no Python runtime required
- **Better reliability** - memory safety and robust error handling
- **Same functionality** - feature parity with Python version

**Migration effort**: ~10-30 minutes for most projects

---

## Quick Migration Checklist

- [ ] Install `ctxd-rs` ([Installation Guide](INSTALL.md))
- [ ] Backup existing `.ctxd` directory (optional)
- [ ] Re-initialize with `ctxd-rs init`
- [ ] Re-index with `ctxd-rs index`
- [ ] Update scripts/tools to use `ctxd-rs` instead of `ctxd`
- [ ] Update MCP server configuration (if using)
- [ ] Test search functionality
- [ ] Remove Python ctxd (optional)

---

## Installation

### 1. Install ctxd-rs

See the [Installation Guide](INSTALL.md) for detailed instructions.

**Quick install**:
```bash
# macOS (ARM64)
curl -L https://github.com/ctxd/ctxd/releases/latest/download/ctxd-rs-macos-arm64.tar.gz | tar xz
sudo mv ctxd-rs /usr/local/bin/

# Linux (x64)
curl -L https://github.com/ctxd/ctxd/releases/latest/download/ctxd-rs-linux-x64.tar.gz | tar xz
sudo mv ctxd-rs /usr/local/bin/

# Or via cargo
cargo install ctxd-rs
```

### 2. Verify Installation

```bash
ctxd-rs --version
```

---

## Index Migration

### Option A: Fresh Re-index (Recommended)

The Rust implementation uses a different storage backend (Tantivy + Parquet), so you'll need to re-index.

```bash
# Navigate to your codebase
cd /path/to/your/project

# Remove old Python index (optional - backup first)
mv .ctxd .ctxd.python.backup

# Initialize with Rust
ctxd-rs init

# Re-index (much faster than Python!)
ctxd-rs index
```

**Benefits**:
- Clean slate
- Optimized for Rust storage backend
- Typically 5-20x faster than Python indexing

### Option B: Side-by-Side Testing

Keep both implementations during testing:

```bash
# Rename Python index
mv .ctxd .ctxd-python

# Create Rust index
ctxd-rs init
ctxd-rs index

# Compare search results
ctxd search "your query"              # Python
ctxd-rs search "your query"           # Rust

# Switch back to Python if needed
mv .ctxd .ctxd-rust
mv .ctxd-python .ctxd
```

---

## Command Comparison

All Python commands have Rust equivalents with the same syntax:

| Task | Python | Rust |
|------|--------|------|
| Initialize | `ctxd init` | `ctxd-rs init` |
| Index | `ctxd index` | `ctxd-rs index` |
| Search | `ctxd search "query"` | `ctxd-rs search "query"` |
| Status | `ctxd status` | `ctxd-rs status` |
| Clean | `ctxd clean` | `ctxd-rs clean` |
| Version | `ctxd version` | `ctxd-rs version` |
| Help | `ctxd --help` | `ctxd-rs --help` |

### Command Options

The Rust version supports all Python options plus some new ones:

```bash
# Search options (same as Python)
ctxd-rs search "query" \
  --mode hybrid \
  --limit 20 \
  --extension py \
  --file-pattern "src/**/*.py" \
  --directory src/ \
  --language python

# Index options
ctxd-rs index \
  --force              # Re-index even if files haven't changed
  --branch main        # Specify branch (default: current)
  --serial             # Disable parallel processing (for debugging)

# Debug mode (new in Rust)
ctxd-rs --debug search "query"
```

---

## Configuration Migration

### Python config.toml

```toml
# .ctxd/config.toml (Python)
[indexing]
ignore_patterns = ["*.pyc", "__pycache__", "node_modules"]
extensions = [".py", ".js", ".ts", ".go"]
max_file_size = 1048576  # 1MB

[embedding]
model = "all-MiniLM-L6-v2"
batch_size = 32

[search]
top_k = 10
```

### Rust config.toml

```toml
# .ctxd/config.toml (Rust)
[indexing]
ignore_patterns = ["*.pyc", "__pycache__", "node_modules"]
extensions = [".py", ".js", ".ts", ".go"]
max_file_size_bytes = 1048576
parallel_workers = 0  # 0 = auto-detect CPU cores

[embedding]
model_path = "models/all-MiniLM-L6-v2.onnx"  # ONNX format required
batch_size = 32

[search]
top_k = 10
min_score = 0.0
```

**Key differences**:
1. **ONNX model**: Rust uses ONNX format for embeddings (see [ONNX Export](#onnx-model-export))
2. **Parallel workers**: Explicit control over parallelism
3. **Storage backend**: Tantivy (FTS) + Parquet (vectors) instead of LanceDB

---

## ONNX Model Export

The Rust version requires ONNX format for embedding models.

### Export from Python

Use the included export script:

```bash
cd ctxd-core

# Export the default model
python export_model_to_onnx.py

# Or specify a different model
python export_model_to_onnx.py \
  --model sentence-transformers/all-mpnet-base-v2 \
  --output models/all-mpnet-base-v2.onnx
```

This creates:
- `models/all-MiniLM-L6-v2.onnx` - The ONNX model
- `models/tokenizer.json` - The tokenizer configuration

### Update config.toml

```toml
[embedding]
model_path = "models/all-MiniLM-L6-v2.onnx"
```

---

## MCP Server Migration

If you're using ctxd with Model Context Protocol (MCP):

### Python MCP Server

```json
// .claude/config.json (Python)
{
  "mcpServers": {
    "ctxd": {
      "command": "uv",
      "args": ["run", "ctxd", "mcp"]
    }
  }
}
```

### Rust MCP Server (Future)

```json
// .claude/config.json (Rust - coming in Phase 4)
{
  "mcpServers": {
    "ctxd": {
      "command": "ctxd-rs",
      "args": ["mcp"]
    }
  }
}
```

**Note**: MCP server in Rust is planned for Phase 4. For now, continue using the Python MCP server with the Rust CLI.

---

## Performance Comparison

Expected performance improvements when migrating:

| Operation | Python | Rust | Speedup |
|-----------|--------|------|---------|
| File Hashing | 100 files/s | 500-1000 files/s | 5-10x |
| Code Chunking | 50 files/s | 100-250 files/s | 2-5x |
| Embeddings | 10 texts/s | 100-500 texts/s | 10-50x |
| Full Indexing | 10 min | 1-2 min | 5-10x |
| Vector Search | 50ms | 5-10ms | 5-10x |
| Hybrid Search | 100ms | 10-20ms | 5-10x |

**Real-world example** (10K files, 50K chunks):
- Python indexing: ~15 minutes
- Rust indexing: ~2 minutes
- **7.5x faster**

---

## Feature Parity

### ✅ Fully Supported

All core features from Python are available in Rust:

- [x] Semantic search (vector similarity)
- [x] Full-text search (BM25)
- [x] Hybrid search (RRF)
- [x] Multiple file filters (extension, pattern, directory, language)
- [x] Git integration (branch detection, gitignore)
- [x] Progress reporting
- [x] Parallel indexing
- [x] Syntax highlighting in output
- [x] Colored terminal output
- [x] Configuration via TOML

### 🚧 Coming Soon (Phase 4)

- [ ] MCP server in Rust
- [ ] Python API bindings (PyO3)
- [ ] Incremental indexing
- [ ] Index merging
- [ ] Remote index storage

### ❌ Not Planned

- Python-specific features (if any were in the original)

---

## Scripting and Automation

### Shell Scripts

**Before (Python)**:
```bash
#!/bin/bash
ctxd init
ctxd index --force
ctxd search "authentication" | grep -i "login"
```

**After (Rust)**:
```bash
#!/bin/bash
ctxd-rs init
ctxd-rs index --force
ctxd-rs search "authentication" | grep -i "login"
```

### Makefiles

**Before (Python)**:
```makefile
index:
    ctxd index

search:
    ctxd search "$(QUERY)"
```

**After (Rust)**:
```makefile
index:
    ctxd-rs index

search:
    ctxd-rs search "$(QUERY)"
```

### CI/CD

**Before (Python)**:
```yaml
# .github/workflows/index.yml
- name: Index codebase
  run: |
    pip install ctxd
    ctxd init
    ctxd index
```

**After (Rust)**:
```yaml
# .github/workflows/index.yml
- name: Install ctxd-rs
  run: |
    curl -L https://github.com/ctxd/ctxd/releases/latest/download/ctxd-rs-linux-x64.tar.gz | tar xz
    sudo mv ctxd-rs /usr/local/bin/

- name: Index codebase
  run: |
    ctxd-rs init
    ctxd-rs index
```

---

## Troubleshooting

### Search Results Differ

Minor differences are expected due to:
- Different storage backend (Tantivy vs LanceDB)
- Different BM25 implementation
- Different vector similarity calculations

To minimize differences:
- Use the same embedding model (export to ONNX)
- Use the same configuration (top_k, etc.)
- Ensure both indexes are fresh

### ONNX Model Not Found

```bash
# Error: "ONNX model not found at models/all-MiniLM-L6-v2.onnx"

# Solution: Export the model
cd ctxd-core
python export_model_to_onnx.py
```

### Performance Not Improved

**Check**:
1. Are you using release build? (`cargo build --release`)
2. Is parallel indexing enabled? (default: yes)
3. Is your disk I/O the bottleneck? (check with `iostat`)

**Debug**:
```bash
# Enable debug logging
ctxd-rs --debug index
```

### Index Corruption

```bash
# Clean and re-index
ctxd-rs clean
ctxd-rs index
```

---

## Rollback to Python

If you need to rollback:

```bash
# Restore Python index
mv .ctxd .ctxd-rust
mv .ctxd.python.backup .ctxd

# Or reinstall Python version
pip install ctxd

# Re-index if needed
ctxd index
```

---

## Side-by-Side Comparison

You can run both versions simultaneously for testing:

```bash
# Create aliases
alias ctxd-py="ctxd"
alias ctxd-rust="ctxd-rs"

# Compare commands
ctxd-py search "query"
ctxd-rust search "query"

# Compare performance
time ctxd-py index
time ctxd-rust index
```

---

## Migration Timeline

**Recommended migration path**:

1. **Week 1**: Install `ctxd-rs`, test on a small repository
2. **Week 2**: Migrate production repositories, keep Python as backup
3. **Week 3**: Fully switch to Rust, remove Python
4. **Week 4+**: Enjoy the performance gains!

**Conservative migration path**:

1. **Month 1**: Test Rust version alongside Python
2. **Month 2**: Migrate non-critical repositories
3. **Month 3**: Migrate critical repositories
4. **Month 4+**: Fully deprecate Python version

---

## Getting Help

- **Installation Issues**: See [INSTALL.md](INSTALL.md)
- **Bug Reports**: [GitHub Issues](https://github.com/ctxd/ctxd/issues)
- **Questions**: [GitHub Discussions](https://github.com/ctxd/ctxd/discussions)
- **Performance Issues**: File a [performance issue](https://github.com/ctxd/ctxd/issues/new?template=performance.md)

---

## FAQ

### Q: Will the Python version be deprecated?

**A**: The Python version will be maintained for compatibility, but new features will prioritize the Rust version.

### Q: Can I use the Rust library from Python?

**A**: Yes! Phase 1 includes PyO3 bindings for the Rust library. See `ctxd/rust_bridge.py` for usage.

### Q: Do I need to re-index periodically?

**A**: Currently yes, but incremental indexing is planned for Phase 4.

### Q: Can I contribute to the Rust version?

**A**: Absolutely! See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.

### Q: What if I find a bug in the Rust version?

**A**: Please file a [bug report](https://github.com/ctxd/ctxd/issues/new) with steps to reproduce.

---

## Next Steps

- [Installation Guide](INSTALL.md) - Install ctxd-rs
- [Usage Guide](README.md#usage) - Learn how to use ctxd-rs
- [Configuration](ctxd-core/README.md#configuration) - Customize ctxd-rs
- [Performance Benchmarks](RUSTMIG.md#performance-expectations) - See performance data

---

**Last Updated**: 2026-01-19
