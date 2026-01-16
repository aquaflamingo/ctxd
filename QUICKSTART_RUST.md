# Quick Start: Rust Acceleration

This guide will help you get started with the Rust-accelerated ctxd modules for 5-50x performance improvement.

## Prerequisites

- Rust 1.68+ (install from https://rustup.rs/)
- Python 3.10+
- uv (Python package manager)

## Installation

### Option 1: Development Mode (Recommended for testing)

```bash
# Navigate to the Rust library
cd ctxd-core

# Install maturin if not already installed
pip install maturin

# Build and install in development mode
PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1 maturin develop

# Or use the Makefile
make dev
```

### Option 2: Build Wheel for Distribution

```bash
cd ctxd-core

# Build release wheel
make install

# Install the wheel
pip install target/wheels/ctxd_core-*.whl
```

## Quick Test

```python
from ctxd.rust_bridge import is_rust_available

if is_rust_available():
    print("✓ Rust acceleration is enabled!")
else:
    print("✗ Rust modules not available. Using Python fallback.")
```

## Usage Examples

### 1. File Hashing (5-10x faster)

```python
from pathlib import Path
from ctxd.rust_hasher import FileHasher

# Create hasher (automatically uses Rust if available)
hasher = FileHasher()

# Hash a single file
hash_value = hasher.hash_file(Path("myfile.py"))
print(f"Hash: {hash_value}")
print(f"Backend: {hasher.backend}")  # "rust" or "python"

# Hash multiple files in parallel (Rust-only optimization)
files = [Path(f"file{i}.py") for i in range(100)]
results = hasher.hash_files_parallel(files)

for path, hash_val in results:
    print(f"{path}: {hash_val}")
```

### 2. Code Chunking (2-5x faster)

```python
from ctxd.rust_chunker import RustTreeSitterChunker

# Create chunker for Python code
chunker = RustTreeSitterChunker(
    language="python",
    small_file_threshold=50,
    max_chunk_size=500
)

# Chunk code
code = """
def hello():
    print("Hello")

class Greeter:
    def greet(self):
        print("Hi")
"""

chunks = chunker.chunk(code, "example.py")

for text, metadata in chunks:
    print(f"{metadata['chunk_type']}: {metadata['name']}")
    print(f"Lines {metadata['start_line']}-{metadata['end_line']}")
    print(text[:100])  # First 100 chars
    print()

print(f"Backend: {chunker.backend}")
```

### 3. Embeddings (10-50x faster)

**Note**: Requires ONNX model. Export first:

```bash
cd ctxd-core
python export_model_to_onnx.py
```

Then use from Python:

```python
from ctxd_core import RustEmbeddings

# Load ONNX model
embeddings = RustEmbeddings("models/all-MiniLM-L6-v2.onnx")

# Generate embeddings
texts = [
    "def calculate_fibonacci(n):",
    "class MathUtils:",
    "import numpy as np"
]

vectors = embeddings.embed_batch(texts)

print(f"Generated {len(vectors)} embeddings")
print(f"Dimension: {len(vectors[0])}")
```

## Performance Benchmarking

### Run Rust Benchmarks

```bash
cd ctxd-core
cargo bench --no-default-features
```

### Compare Python vs Rust

```bash
cd /Users/robert/src/ctxd
python benchmarks/compare_performance.py
```

Expected output:
```
=== File Hashing Benchmark ===
Python implementation: 0.0234s
Rust implementation:   0.0032s
Speedup:               7.31x faster

=== Code Chunking Benchmark ===
Python implementation: 0.000123s
Rust implementation:   0.000041s
Speedup:               3.00x faster
```

## Running Tests

### Rust Tests

```bash
cd ctxd-core
cargo test --no-default-features
```

### Python Integration Tests

```bash
cd /Users/robert/src/ctxd
pytest tests/test_rust_integration.py -v
```

## Fallback Behavior

The Rust modules are designed to work with graceful fallback:

- If Rust modules are not installed, Python implementations are used automatically
- No code changes required
- Performance is simply slower (Python speed)

```python
from ctxd.rust_hasher import FileHasher

hasher = FileHasher()

# This works whether Rust is available or not
hash_value = hasher.hash_file(Path("file.py"))

# Check which backend is being used
if hasher.is_rust_accelerated:
    print("Using Rust (5-10x faster)")
else:
    print("Using Python (fallback)")
```

## Troubleshooting

### "Rust modules not available"

**Solution**: Install ctxd-core:
```bash
cd ctxd-core
make dev
```

### "Model file not found" (Embeddings)

**Solution**: Export the ONNX model:
```bash
cd ctxd-core
python export_model_to_onnx.py
```

### Build Errors on macOS

**Solution**: Use the compatibility flag:
```bash
PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1 maturin develop
```

Or use the Makefile which handles this automatically:
```bash
make dev
```

### Python 3.14 Compatibility

The Rust modules are built with forward compatibility for Python 3.14. If you encounter issues, ensure you're using:
```bash
PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1 cargo build
```

## Performance Expectations

Based on benchmarks:

| Module | Expected Speedup | Workload |
|--------|-----------------|----------|
| File Hashing | 5-10x | 100 files, 10KB each |
| Code Chunking | 2-5x | Typical Python file |
| Embeddings | 10-50x | Batch of 32 texts |

**Overall**: 5-20x faster indexing depending on workload composition.

## Next Steps

- Integrate Rust modules into your indexing pipeline
- Run benchmarks on your actual workload
- Monitor performance improvements
- Report any issues or performance observations

## Getting Help

- Documentation: `ctxd-core/README.md`
- Migration Plan: `agentcontext/proposal/performance-rust.md`
- Progress Tracker: `RUSTMIG.md`
- Issues: https://github.com/yourusername/ctxd/issues

---

**Happy accelerating!** 🚀
