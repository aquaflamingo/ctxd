"""
Integration tests for Rust acceleration.

Tests that the Rust modules integrate correctly with the Python codebase.
"""

import tempfile
from pathlib import Path
import pytest

from ctxd.rust_bridge import is_rust_available
from ctxd.rust_hasher import FileHasher
from ctxd.rust_chunker import RustTreeSitterChunker


@pytest.mark.skipif(not is_rust_available(), reason="Rust modules not available")
class TestRustHasher:
    """Tests for Rust file hasher."""

    def test_hash_single_file(self):
        """Test hashing a single file."""
        hasher = FileHasher()

        with tempfile.NamedTemporaryFile(mode="w", delete=False) as f:
            f.write("Hello, World!")
            temp_path = Path(f.name)

        try:
            hash_value = hasher.hash_file(temp_path)

            # Verify it's a valid SHA256 hash (64 hex characters)
            assert len(hash_value) == 64
            assert all(c in "0123456789abcdef" for c in hash_value)

            # Verify deterministic
            hash_value2 = hasher.hash_file(temp_path)
            assert hash_value == hash_value2
        finally:
            temp_path.unlink()

    def test_hash_multiple_files(self):
        """Test hashing multiple files in parallel."""
        hasher = FileHasher()

        # Create test files
        temp_dir = Path(tempfile.mkdtemp())
        files = []

        for i in range(10):
            file_path = temp_dir / f"file_{i}.txt"
            with open(file_path, "w") as f:
                f.write(f"Content {i}")
            files.append(file_path)

        try:
            results = hasher.hash_files_parallel(files)

            # Verify all files were hashed
            assert len(results) == 10

            # Verify results are tuples of (path, hash)
            for path, hash_value in results:
                assert isinstance(path, Path)
                assert len(hash_value) == 64

            # Verify different files have different hashes
            hashes = [h for _, h in results]
            assert len(set(hashes)) == 10
        finally:
            for file_path in files:
                file_path.unlink()
            temp_dir.rmdir()

    def test_hash_bytes(self):
        """Test hashing bytes directly."""
        hasher = FileHasher()

        data = b"Test data"
        hash_value = hasher.hash_bytes(data)

        assert len(hash_value) == 64
        assert all(c in "0123456789abcdef" for c in hash_value)

    def test_backend_reporting(self):
        """Test that hasher reports Rust backend."""
        hasher = FileHasher()

        assert hasher.is_rust_accelerated
        assert hasher.backend == "rust"


@pytest.mark.skipif(not is_rust_available(), reason="Rust modules not available")
class TestRustChunker:
    """Tests for Rust code chunker."""

    def test_chunk_python_code(self):
        """Test chunking Python code."""
        chunker = RustTreeSitterChunker("python", small_file_threshold=5, max_chunk_size=500)

        code = """
def hello():
    print("Hello")

def world():
    print("World")

class Greeter:
    def greet(self):
        print("Hi")
"""

        chunks = chunker.chunk(code, "test.py")

        # Should extract at least 3 definitions
        assert len(chunks) >= 3

        # Check structure
        for text, metadata in chunks:
            assert isinstance(text, str)
            assert "start_line" in metadata
            assert "end_line" in metadata
            assert "chunk_type" in metadata
            assert isinstance(metadata["chunk_type"], str)

        # Check that we have functions and classes
        chunk_types = [meta["chunk_type"] for _, meta in chunks]
        assert "function" in chunk_types
        assert "class" in chunk_types

    def test_chunk_javascript_code(self):
        """Test chunking JavaScript code."""
        chunker = RustTreeSitterChunker("javascript", small_file_threshold=5, max_chunk_size=500)

        code = """
function hello() {
    console.log("Hello");
}

class Greeter {
    greet() {
        console.log("Hi");
    }
}
"""

        chunks = chunker.chunk(code, "test.js")

        # Should extract at least 2 definitions
        assert len(chunks) >= 2

        # Verify chunk types
        chunk_types = [meta["chunk_type"] for _, meta in chunks]
        assert "function" in chunk_types
        assert "class" in chunk_types

    def test_small_file_single_chunk(self):
        """Test that small files are kept as a single chunk."""
        chunker = RustTreeSitterChunker("python", small_file_threshold=50, max_chunk_size=500)

        code = "x = 1\ny = 2"

        chunks = chunker.chunk(code, "test.py")

        # Small file should be one chunk
        assert len(chunks) == 1
        assert chunks[0][1]["chunk_type"] == "block"

    def test_backend_reporting(self):
        """Test that chunker reports Rust backend."""
        chunker = RustTreeSitterChunker("python", small_file_threshold=50, max_chunk_size=500)

        assert chunker.is_rust_accelerated
        assert chunker.backend == "rust"


class TestFallbackBehavior:
    """Test fallback to Python when Rust not available."""

    def test_hasher_fallback(self):
        """Test hasher works even without Rust."""
        hasher = FileHasher()

        # Should work regardless of Rust availability
        data = b"Test data"
        hash_value = hasher.hash_bytes(data)

        assert len(hash_value) == 64
        assert all(c in "0123456789abcdef" for c in hash_value)

    def test_chunker_fallback(self):
        """Test chunker works even without Rust."""
        chunker = RustTreeSitterChunker("python", small_file_threshold=5, max_chunk_size=500)

        code = """
def test():
    pass
"""

        chunks = chunker.chunk(code, "test.py")

        # Should still work
        assert len(chunks) >= 1
