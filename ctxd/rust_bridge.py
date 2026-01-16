"""
Bridge module for Rust implementations.

This module provides a fallback mechanism to use Rust implementations
of performance-critical modules when available, with graceful fallback
to Python implementations.
"""

import logging
from typing import Optional

logger = logging.getLogger(__name__)

# Try to import Rust modules
_RUST_AVAILABLE = False
_RustFileHasher = None
_RustTreeSitterChunker = None
_RustEmbeddings = None
_RustIndexer = None

try:
    from ctxd_core import (  # type: ignore
        RustFileHasher,
        RustTreeSitterChunker,
        RustEmbeddings,
        RustIndexer,
    )
    _RUST_AVAILABLE = True
    _RustFileHasher = RustFileHasher
    _RustTreeSitterChunker = RustTreeSitterChunker
    _RustEmbeddings = RustEmbeddings
    _RustIndexer = RustIndexer
    logger.info("Rust accelerated modules loaded successfully")
except ImportError as e:
    logger.debug(f"Rust modules not available: {e}. Using Python implementations.")


def is_rust_available() -> bool:
    """Check if Rust modules are available."""
    return _RUST_AVAILABLE


def get_rust_hasher() -> Optional[type]:
    """Get RustFileHasher if available."""
    return _RustFileHasher


def get_rust_chunker() -> Optional[type]:
    """Get RustTreeSitterChunker if available."""
    return _RustTreeSitterChunker


def get_rust_embeddings() -> Optional[type]:
    """Get RustEmbeddings if available."""
    return _RustEmbeddings


def get_rust_indexer() -> Optional[type]:
    """Get RustIndexer if available."""
    return _RustIndexer


class RustAccelerated:
    """
    Mixin class to add Rust acceleration detection.

    Classes can inherit from this to automatically report whether
    they're using Rust acceleration.
    """

    @property
    def is_rust_accelerated(self) -> bool:
        """Check if this instance is using Rust acceleration."""
        return _RUST_AVAILABLE

    @property
    def backend(self) -> str:
        """Get the backend name (rust or python)."""
        return "rust" if _RUST_AVAILABLE else "python"
