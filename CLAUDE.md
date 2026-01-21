# CLAUDE

This is a **pure Rust** project. The main codebase is in `ctxd-core/`.

- Use `cargo` for all builds and tests from the **repository root**
- Working directory is the repository root
- Rust code is in `ctxd-core/src/`
- Tests are in `ctxd-core/tests/`

## Python Dependencies
- **Python is NOT a runtime dependency**
- The single Python script (`ctxd-core/tools/export_model_to_onnx.py`) is only for one-time ML model conversion
- After model conversion, Python can be completely removed
- The runtime is pure Rust using ONNX models via the `tract` crate
