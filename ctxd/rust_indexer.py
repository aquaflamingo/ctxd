"""
Rust-accelerated indexing pipeline.

Provides a drop-in replacement for Python indexing using Rust
for 10-50x performance improvement.
"""

import logging
from pathlib import Path
from typing import Optional, Dict, Any, Callable

from .rust_bridge import get_rust_indexer, is_rust_available, RustAccelerated
from .indexer import Indexer  # Python fallback

logger = logging.getLogger(__name__)


class RustIndexer(RustAccelerated):
    """
    Indexing pipeline with automatic Rust acceleration.

    Uses Rust implementation when available for 10-50x speedup,
    falls back to Python implementation otherwise.
    """

    def __init__(
        self,
        config_path: Optional[Path] = None,
        db_path: Optional[Path] = None,
        model_path: Optional[Path] = None,
    ):
        """
        Initialize the indexer.

        Args:
            config_path: Path to TOML configuration file (optional)
            db_path: Path to LanceDB storage directory (optional)
            model_path: Path to ONNX embedding model (optional)
        """
        self.config_path = config_path
        self.db_path = db_path
        self.model_path = model_path
        self._rust_indexer = None
        self._python_indexer = None
        self._initialized = False

        # Try to use Rust indexer if available
        RustIndexerClass = get_rust_indexer()
        if RustIndexerClass and model_path and db_path:
            try:
                self._rust_indexer = RustIndexerClass(
                    str(config_path) if config_path else None,
                    str(db_path),
                    str(model_path),
                )
                logger.debug("Using Rust-accelerated indexing pipeline")
            except Exception as e:
                logger.warning(f"Failed to initialize Rust indexer: {e}. Using Python fallback.")
                self._rust_indexer = None

        # If Rust not available or failed, we'll initialize Python indexer lazily
        if not self._rust_indexer:
            logger.debug("Using Python indexing pipeline")

    def _ensure_python_indexer(self):
        """Lazily initialize Python indexer if needed."""
        if not self._python_indexer:
            self._python_indexer = Indexer(
                config_path=self.config_path,
                db_path=self.db_path,
                model_path=self.model_path,
            )

    def initialize(self) -> None:
        """
        Initialize the indexer (lazy initialization).

        This loads the configuration, sets up storage, and loads the embedding model.
        """
        if self._initialized:
            return

        if self._rust_indexer:
            self._rust_indexer.initialize()
        else:
            self._ensure_python_indexer()
            if hasattr(self._python_indexer, 'initialize'):
                self._python_indexer.initialize()

        self._initialized = True

    def index_path(
        self,
        path: Path,
        force: bool = False,
        branch: Optional[str] = None,
        progress_callback: Optional[Callable] = None,
    ) -> Dict[str, Any]:
        """
        Index a path (file or directory).

        Args:
            path: Path to index
            force: Force reindexing even if files haven't changed
            branch: Git branch name (optional, auto-detected)
            progress_callback: Optional callback function for progress updates

        Returns:
            Dictionary with indexing stats:
            - total_files: Number of files indexed
            - total_chunks: Number of chunks created
            - total_size_bytes: Total size of indexed content
            - languages: Dictionary of language -> chunk count
        """
        # Ensure initialized
        if not self._initialized:
            self.initialize()

        if self._rust_indexer:
            # Use Rust implementation
            return self._rust_indexer.index_path(
                str(path),
                force,
                branch,
                progress_callback,
            )
        else:
            # Use Python implementation
            self._ensure_python_indexer()
            return self._python_indexer.index_path(
                path=path,
                force=force,
                branch=branch,
                progress_callback=progress_callback,
            )

    @property
    def is_rust_accelerated(self) -> bool:
        """Check if this instance is using Rust acceleration."""
        return self._rust_indexer is not None

    @property
    def backend(self) -> str:
        """Get the backend name (rust or python)."""
        return "rust" if self._rust_indexer else "python"
