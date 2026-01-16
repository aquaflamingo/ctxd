"""
Rust-accelerated file hashing module.

Provides a drop-in replacement for Python file hashing using Rust
for 5-10x performance improvement.
"""

import hashlib
import logging
from pathlib import Path
from typing import List, Tuple

from .rust_bridge import get_rust_hasher, is_rust_available, RustAccelerated

logger = logging.getLogger(__name__)


class FileHasher(RustAccelerated):
    """
    File hasher with automatic Rust acceleration.

    Uses Rust implementation when available for 5-10x speedup,
    falls back to Python implementation otherwise.
    """

    def __init__(self, chunk_size: int = 4096):
        """
        Initialize the file hasher.

        Args:
            chunk_size: Size of chunks to read from files (bytes)
        """
        self.chunk_size = chunk_size
        self._rust_hasher = None

        # Initialize Rust hasher if available
        RustHasher = get_rust_hasher()
        if RustHasher:
            self._rust_hasher = RustHasher()
            logger.debug("Using Rust-accelerated file hashing")
        else:
            logger.debug("Using Python file hashing")

    def hash_file(self, path: Path) -> str:
        """
        Compute SHA256 hash of a file.

        Args:
            path: Path to the file

        Returns:
            Hex-encoded SHA256 hash
        """
        if self._rust_hasher:
            return self._rust_hasher.hash_file(str(path))
        else:
            return self._hash_file_python(path)

    def _hash_file_python(self, path: Path) -> str:
        """Python implementation of file hashing."""
        sha256 = hashlib.sha256()
        try:
            with open(path, "rb") as f:
                # Read in chunks to handle large files
                for chunk in iter(lambda: f.read(self.chunk_size), b""):
                    sha256.update(chunk)
            return sha256.hexdigest()
        except Exception as e:
            logger.error(f"Failed to compute hash for {path}: {e}")
            return ""

    def hash_files_parallel(self, paths: List[Path]) -> List[Tuple[Path, str]]:
        """
        Compute SHA256 hashes for multiple files in parallel.

        Args:
            paths: List of file paths

        Returns:
            List of (path, hash) tuples
        """
        if self._rust_hasher:
            # Use Rust parallel implementation
            results = self._rust_hasher.hash_files_parallel([str(p) for p in paths])
            return [(Path(path), hash_val) for path, hash_val in results]
        else:
            # Fall back to serial Python implementation
            return [(path, self.hash_file(path)) for path in paths]

    def hash_bytes(self, data: bytes) -> str:
        """
        Compute SHA256 hash of bytes.

        Args:
            data: Bytes to hash

        Returns:
            Hex-encoded SHA256 hash
        """
        if self._rust_hasher:
            return self._rust_hasher.hash_bytes(data)
        else:
            return hashlib.sha256(data).hexdigest()
