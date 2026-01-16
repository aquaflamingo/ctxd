"""
Rust-accelerated code chunking module.

Provides a drop-in replacement for Python tree-sitter chunking using Rust
for 2-5x performance improvement.
"""

import logging
from typing import Any, List, Tuple, Optional

from .rust_bridge import get_rust_chunker, RustAccelerated
from .chunkers.base import ChunkStrategy

logger = logging.getLogger(__name__)


class RustTreeSitterChunker(ChunkStrategy, RustAccelerated):
    """
    Tree-sitter chunker with automatic Rust acceleration.

    Uses Rust implementation when available for 2-5x speedup,
    falls back to Python implementation otherwise.
    """

    def __init__(
        self,
        language: str,
        small_file_threshold: int = 50,
        max_chunk_size: int = 500,
    ):
        """
        Initialize the tree-sitter chunker.

        Args:
            language: Programming language (python, javascript, typescript, go)
            small_file_threshold: Files with fewer lines are kept as single chunk
            max_chunk_size: Maximum chunk size for fallback chunker
        """
        self.language = language
        self.small_file_threshold = small_file_threshold
        self.max_chunk_size = max_chunk_size
        self._rust_chunker = None
        self._fallback_chunker = None

        # Try to use Rust implementation
        RustChunker = get_rust_chunker()
        if RustChunker:
            try:
                self._rust_chunker = RustChunker(
                    language, small_file_threshold, max_chunk_size
                )
                logger.debug(f"Using Rust-accelerated chunking for {language}")
            except Exception as e:
                logger.warning(f"Failed to initialize Rust chunker: {e}")
                self._init_fallback()
        else:
            self._init_fallback()

    def _init_fallback(self):
        """Initialize Python fallback chunker."""
        # Import here to avoid circular dependency
        from .chunkers.treesitter import TreeSitterChunker
        from .chunkers.fallback import FallbackChunker

        logger.debug(f"Using Python chunking for {self.language}")

        if self.language in ("python", "javascript", "typescript", "go"):
            self._fallback_chunker = TreeSitterChunker(
                self.language, self.small_file_threshold, self.max_chunk_size
            )
        else:
            # Use fallback chunker for unsupported languages
            self._fallback_chunker = FallbackChunker(
                max_chunk_size=self.max_chunk_size, chunk_overlap=50
            )

    def chunk(self, content: str, path: str) -> List[Tuple[str, dict[str, Any]]]:
        """
        Split code into semantic chunks.

        Args:
            content: The source code
            path: File path for logging

        Returns:
            List of (chunk_text, metadata) tuples
        """
        if self._rust_chunker:
            # Use Rust implementation
            chunks = self._rust_chunker.chunk(content, path)

            # Convert Rust chunks to Python format
            return [
                (
                    chunk.text,
                    {
                        "start_line": chunk.metadata.start_line,
                        "end_line": chunk.metadata.end_line,
                        "chunk_type": chunk.metadata.chunk_type,
                        "name": chunk.metadata.name,
                    },
                )
                for chunk in chunks
            ]
        elif self._fallback_chunker:
            # Use Python implementation
            return self._fallback_chunker.chunk(content, path)
        else:
            # Shouldn't happen, but handle gracefully
            logger.error("No chunker available (neither Rust nor Python)")
            return []

    @property
    def is_rust_accelerated(self) -> bool:
        """Check if using Rust acceleration."""
        return self._rust_chunker is not None
