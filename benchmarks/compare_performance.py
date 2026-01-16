#!/usr/bin/env python3
"""
Benchmark script to compare Python vs Rust performance.

Measures the performance improvement from using Rust implementations.
"""

import hashlib
import time
import tempfile
from pathlib import Path
from typing import List, Callable, Any
import sys

# Add parent directory to path
sys.path.insert(0, str(Path(__file__).parent.parent))

from ctxd.rust_bridge import is_rust_available
from ctxd.rust_hasher import FileHasher


def create_test_files(count: int, size: int) -> List[Path]:
    """Create temporary test files."""
    temp_dir = Path(tempfile.mkdtemp())
    files = []

    for i in range(count):
        file_path = temp_dir / f"test_{i}.txt"
        with open(file_path, "wb") as f:
            f.write(b"x" * size)
        files.append(file_path)

    return files


def benchmark(name: str, func: Callable, *args, iterations: int = 10, **kwargs) -> float:
    """Benchmark a function and return average time."""
    times = []

    # Warmup
    func(*args, **kwargs)

    for _ in range(iterations):
        start = time.perf_counter()
        func(*args, **kwargs)
        end = time.perf_counter()
        times.append(end - start)

    avg_time = sum(times) / len(times)
    return avg_time


def benchmark_file_hashing():
    """Benchmark file hashing."""
    print("\n=== File Hashing Benchmark ===")

    # Create test files
    files = create_test_files(count=100, size=10 * 1024)  # 100 files, 10KB each

    # Benchmark Python implementation
    def python_hash():
        for file_path in files:
            sha256 = hashlib.sha256()
            with open(file_path, "rb") as f:
                for chunk in iter(lambda: f.read(4096), b""):
                    sha256.update(chunk)
            sha256.hexdigest()

    python_time = benchmark("Python hashing", python_hash)
    print(f"Python implementation: {python_time:.4f}s")

    # Benchmark Rust implementation (if available)
    if is_rust_available():
        hasher = FileHasher()

        def rust_hash():
            hasher.hash_files_parallel(files)

        rust_time = benchmark("Rust hashing", rust_hash)
        print(f"Rust implementation:   {rust_time:.4f}s")

        speedup = python_time / rust_time
        print(f"Speedup:               {speedup:.2f}x faster")
    else:
        print("Rust implementation not available. Install ctxd-core to benchmark.")

    # Cleanup
    for file_path in files:
        file_path.unlink()
    files[0].parent.rmdir()


def benchmark_chunking():
    """Benchmark code chunking."""
    print("\n=== Code Chunking Benchmark ===")

    python_code = """
def calculate_fibonacci(n):
    if n <= 1:
        return n
    return calculate_fibonacci(n - 1) + calculate_fibonacci(n - 2)

class MathUtils:
    @staticmethod
    def factorial(n):
        if n <= 1:
            return 1
        return n * MathUtils.factorial(n - 1)

    @staticmethod
    def is_prime(n):
        if n < 2:
            return False
        for i in range(2, int(n ** 0.5) + 1):
            if n % i == 0:
                return False
        return True

def process_data(data):
    return [x * 2 for x in data]
"""

    # Benchmark Python implementation
    from ctxd.chunkers.treesitter import TreeSitterChunker as PythonChunker

    python_chunker = PythonChunker("python", small_file_threshold=5, max_chunk_size=500)

    def python_chunk():
        python_chunker.chunk(python_code, "test.py")

    python_time = benchmark("Python chunking", python_chunk)
    print(f"Python implementation: {python_time:.6f}s")

    # Benchmark Rust implementation (if available)
    if is_rust_available():
        from ctxd.rust_chunker import RustTreeSitterChunker

        rust_chunker = RustTreeSitterChunker("python", small_file_threshold=5, max_chunk_size=500)

        def rust_chunk():
            rust_chunker.chunk(python_code, "test.py")

        rust_time = benchmark("Rust chunking", rust_chunk)
        print(f"Rust implementation:   {rust_time:.6f}s")

        speedup = python_time / rust_time
        print(f"Speedup:               {speedup:.2f}x faster")
    else:
        print("Rust implementation not available. Install ctxd-core to benchmark.")


def main():
    print("ctxd Performance Benchmark")
    print("=" * 50)

    if not is_rust_available():
        print("\nWARNING: Rust modules not loaded.")
        print("Install ctxd-core to see performance comparison:")
        print("  cd ctxd-core")
        print("  make dev")
        print("\nRunning Python-only benchmarks...\n")

    benchmark_file_hashing()
    benchmark_chunking()

    print("\n" + "=" * 50)
    print("Benchmark complete!")


if __name__ == "__main__":
    main()
