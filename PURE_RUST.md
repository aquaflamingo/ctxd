# Pure Rust Setup

This project is now **100% pure Rust** with no Python runtime dependencies.

## What Changed

### 1. Root-Level Workspace
Created `/Cargo.toml` as a workspace root:
- Now you can build from the repository root: `cargo build`
- Tests work from root: `cargo test`
- All cargo commands work from root directory

### 2. Python Dependencies Clarified
The single Python script `ctxd-core/tools/export_model_to_onnx.py` is:
- **NOT a runtime dependency**
- Only used for one-time ML model conversion to ONNX format
- Optional if you use pre-converted models

## Build Instructions

```bash
# From repository root (recommended)
cargo build --release

# Or from ctxd-core directory
cd ctxd-core
cargo build --release
```

## Removing Python Completely

To make the project completely Python-free:

### Option 1: Use Pre-Converted Models
1. Download pre-converted ONNX models (if available from releases)
2. Delete the Python script: `rm ctxd-core/tools/export_model_to_onnx.py`
3. Project is now pure Rust!

### Option 2: Convert Models Then Remove Python
1. One-time setup with Python:
   ```bash
   pip install sentence-transformers transformers torch
   python ctxd-core/tools/export_model_to_onnx.py
   ```
2. Models are now in ONNX format
3. Uninstall Python dependencies:
   ```bash
   pip uninstall sentence-transformers transformers torch
   ```
4. Delete the conversion script:
   ```bash
   rm ctxd-core/tools/export_model_to_onnx.py
   ```
5. Project is now pure Rust!

## How ONNX Works in Pure Rust

The runtime uses:
- **tract-onnx**: Pure Rust ONNX inference engine
- **tokenizers**: Rust tokenization library
- **ndarray**: Rust numerical arrays

No Python, PyTorch, or TensorFlow needed at runtime!

## Architecture

```
ctxd/
├── Cargo.toml                      # Workspace root
└── ctxd-core/
    ├── Cargo.toml                  # Main crate
    ├── src/                        # Pure Rust code
    │   ├── embeddings.rs          # ONNX model loading via tract
    │   └── ...
    └── tools/
        └── export_model_to_onnx.py # Optional one-time tool
```

## Dependencies

All dependencies are Rust crates:
- `tract-onnx` - ONNX inference
- `tokenizers` - Text tokenization
- `tree-sitter` - Code parsing
- `tantivy` - Full-text search
- `arrow/parquet` - Vector storage

**Zero Python packages required at runtime!**
