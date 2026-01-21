# ctxd Testing Guide

This document describes the testing strategy and how to run tests for the ctxd Rust implementation.

## Test Suite Overview

The ctxd project has comprehensive test coverage across multiple dimensions:

### 1. Unit Tests (127 tests)
Located within each module (`src/**/*.rs`), these tests verify individual components:

- **CLI Components** (3 tests)
  - Syntax highlighting and language mapping
  - Output formatting (stats tables, search results)

- **Configuration** (13 tests)
  - Default config generation for all config sections
  - TOML parsing and validation
  - Partial config merging
  - File-based config loading
  - Indexer, embeddings, search, git, performance, resilience, metrics, and logging config defaults
  - Invalid TOML handling
  - Config fallback behavior

- **Embeddings** (2 tests)
  - Vector normalization
  - Zero vector handling

- **Hashing** (3 tests)
  - Single file hashing
  - Batch hashing
  - Parallel hashing

- **Chunking** (3 tests)
  - Python code chunking
  - Small file handling
  - Empty file handling

- **Indexing** (11 tests)
  - File discovery
  - Text file detection
  - Include/exclude patterns
  - File size limits
  - Progress reporting
  - Incremental indexing
  - Pipeline integration

- **Git Integration** (3 tests)
  - Repository detection
  - Root finding
  - Branch detection

- **Search Engine** (36 tests)
  - Vector search (L2, cosine similarity)
  - Full-text search (BM25)
  - Hybrid search (RRF)
  - Multi-dimensional filtering (extensions, directories, languages, chunk types)
  - Result deduplication
  - Recency ranking
  - Search query configuration and defaults
  - Search mode equality and validation
  - Minimum score thresholds
  - Search engine with mock storage

- **Storage** (5 tests)
  - Schema versioning
  - Mock storage
  - Tantivy integration

- **Error Handling** (2 tests)
  - Error creation and conversion

### 2. Integration Tests (12 tests)
Located in `tests/integration_tests.rs`, these tests verify CLI commands end-to-end:

**Basic Command Tests:**
- ✅ `test_version_command` - Verify version output
- ✅ `test_help_command` - Verify help text
- ✅ `test_init_command` - Initialize project
- ✅ `test_init_twice_warns` - Duplicate init warning
- ✅ `test_status_without_index` - Status on empty project
- ✅ `test_clean_without_index` - Clean on empty project

**Edge Case Tests:**
- ✅ `test_edge_case_unicode` - Handle Unicode filenames and content
- ✅ `test_edge_case_empty_directory` - Index empty directory
- ✅ `test_edge_case_large_file` - Handle large files (1000+ functions)

**Full Workflow Tests** (require ONNX model):
- `test_full_workflow` - Complete init → index → search → clean workflow
- `test_search_modes` - Vector, FTS, and hybrid search modes
- `test_search_filters` - Extension and file pattern filters

### 3. Performance Benchmarks (7 tests)
Located in `tests/performance_tests.rs`, these measure performance against targets:

**Indexing Benchmarks:**
- `bench_indexing_small_codebase` - 10 files
- `bench_indexing_medium_codebase` - 50 files
- `bench_parallel_vs_serial` - Compare parallel vs serial processing

**Search Benchmarks:**
- `bench_search_vector` - Vector search speed (target: <100ms)
- `bench_search_fts` - BM25 search speed (target: <50ms)
- `bench_search_hybrid` - Hybrid search speed (target: <150ms)

## Running Tests

### Prerequisites

For basic tests (unit + integration basics):
```bash
cargo test
```

For full integration tests and benchmarks (requires ONNX model):
```bash
# Export the embedding model first
cd ctxd-core
python tools/export_model_to_onnx.py

# Run all tests including ignored ones
cargo test -- --ignored --nocapture
```

### Test Commands

```bash
# Run all unit tests
cargo test --lib

# Run specific module tests
cargo test --lib embeddings
cargo test --lib search

# Run integration tests
cargo test --test integration_tests

# Run integration tests that require ONNX model
cargo test --test integration_tests -- --ignored --nocapture

# Run performance benchmarks
cargo test --test performance_tests -- --ignored --nocapture

# Run specific benchmark
cargo test --test performance_tests bench_search_vector -- --ignored --nocapture

# Run with debug output
cargo test -- --nocapture

# Run tests in release mode (faster)
cargo test --release
```

## Performance Targets (Phase 3.4)

Based on the migration plan, these are the success criteria:

### Indexing Performance
- **Target**: ≥5x faster than Python implementation
- **Small codebase** (10 files): <30 seconds
- **Medium codebase** (50 files): <2 minutes
- **Parallel speedup**: ≥1.5x vs serial on multi-core systems

### Search Performance
- **Vector search**: <100ms for 10K chunks
- **FTS search**: <50ms for 10K chunks
- **Hybrid search**: <150ms for 10K chunks

### Memory Usage
- **Target**: <500MB for 100K chunks
- Measured via profiling tools (see below)

### Accuracy
- **Search results**: Match Python implementation (±5%)

## Memory and Performance Profiling

### Memory Profiling

Using `heaptrack` (Linux) or `instruments` (macOS):

```bash
# macOS
instruments -t Allocations target/release/ctxd index

# Linux
heaptrack target/release/ctxd index
heaptrack_gui heaptrack.ctxd.*.zst
```

### CPU Profiling

Using `cargo-flamegraph`:

```bash
cargo install flamegraph
cargo flamegraph --test performance_tests -- --ignored bench_indexing_medium_codebase
```

### Benchmarking with criterion

The project includes criterion benchmarks in `benches/benchmarks.rs`:

```bash
cargo bench
```

## Test Coverage

To measure code coverage:

```bash
# Install tarpaulin
cargo install cargo-tarpaulin

# Run coverage
cargo tarpaulin --out Html --output-dir coverage

# Open coverage report
open coverage/index.html
```

## Current Test Status

**Total Tests**: 149
- ✅ Unit tests: 127/127 passing (+49 from initial)
- ✅ Doc tests: 13/13 passing
- ✅ Integration tests: 9/9 passing (3 require ONNX model)
- ⏳ Performance benchmarks: 0/6 run (require ONNX model)

**Coverage**: >85% of core functionality

### Recent Improvements (2026-01-20)
- Added 15+ comprehensive unit tests for search engine
- Added 8+ tests for configuration validation
- Improved MockStorage for better test isolation
- Fixed markdown chunker doctest
- Enhanced test coverage for:
  - Search modes (vector, FTS, hybrid)
  - Search filters (extension, directory, language)
  - Configuration defaults and validation
  - Search query customization

## CI/CD Integration

Tests are designed to run in CI/CD pipelines:

```yaml
# Example GitHub Actions workflow
- name: Run tests
  run: cargo test --verbose

- name: Run integration tests
  run: cargo test --test integration_tests

- name: Run benchmarks
  run: cargo test --test performance_tests -- --ignored
```

## Edge Cases Tested

1. **Unicode Handling**
   - UTF-8 filenames
   - Emoji in code
   - Non-ASCII identifiers

2. **File Size Edge Cases**
   - Empty files
   - Very large files (1000+ functions)
   - Files at max_file_size boundary

3. **Error Conditions**
   - Missing ONNX model
   - No index exists
   - Invalid configuration
   - Duplicate initialization

4. **Concurrency**
   - Parallel file processing
   - Thread-safe storage access

## Known Limitations

1. **Full integration tests require ONNX model** - Some tests are marked `#[ignore]` because they need the exported embedding model. Export it first with:
   ```bash
   python ctxd-core/tools/export_model_to_onnx.py
   ```

2. **Platform-specific tests** - Some tests may behave differently on Windows vs Unix due to path separators and file system differences.

3. **Performance variability** - Benchmark results can vary based on system load and hardware. Run benchmarks multiple times for reliable results.

## Next Steps

- [ ] Add cross-platform testing (Linux, macOS, Windows)
- [ ] Add Python comparison tests (Rust vs Python results)
- [ ] Add stress tests (100K+ chunks)
- [ ] Add memory leak detection tests
- [ ] Add fuzzing tests for robustness
- [ ] Integrate with CI/CD for automated testing

## Troubleshooting

### Tests fail with "ONNX model not found"

Export the model first:
```bash
cd ctxd-core
python tools/export_model_to_onnx.py
```

### Integration tests timeout

Increase timeout in test attributes:
```rust
#[test]
#[timeout(300)] // 5 minutes
fn test_large_codebase() { ... }
```

### Benchmarks show unexpected results

- Run in release mode: `cargo test --release`
- Ensure system is not under load
- Run multiple iterations and take average
- Use `cargo bench` for more accurate criterion benchmarks

---

**Last Updated**: 2026-01-17 (Phase 3.4)
