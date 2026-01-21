//! Fallback chunking strategy for when tree-sitter parsing fails
//!
//! Provides a simple line-based chunking strategy that works for any text file,
//! used as a fallback when AST parsing fails or is not available.

use anyhow::Result;
use crate::chunker::{ChunkMetadata, CodeChunk};

/// Simple fallback chunker that splits files by lines
///
/// This chunker is used when tree-sitter parsing fails or is not available.
/// It creates chunks of a fixed number of lines with optional overlap.
pub struct FallbackChunker {
    max_chunk_lines: usize,
    chunk_overlap_lines: usize,
}

impl FallbackChunker {
    /// Create a new fallback chunker
    ///
    /// # Arguments
    /// * `max_chunk_size` - Maximum number of lines per chunk
    /// * `chunk_overlap` - Number of overlapping lines between chunks
    ///
    /// # Example
    /// ```
    /// use ctxd_core::fallback_chunker::FallbackChunker;
    ///
    /// let chunker = FallbackChunker::new(100, 10);
    /// ```
    pub fn new(max_chunk_size: usize, chunk_overlap: usize) -> Self {
        Self {
            max_chunk_lines: max_chunk_size.max(10), // Minimum 10 lines
            chunk_overlap_lines: chunk_overlap.min(max_chunk_size / 2), // Overlap can't exceed half
        }
    }

    /// Chunk content by lines with overlap
    ///
    /// # Arguments
    /// * `content` - The text content to chunk
    /// * `path` - File path (for logging)
    ///
    /// # Returns
    /// Vector of chunks created from the content
    ///
    /// # Example
    /// ```
    /// use ctxd_core::fallback_chunker::FallbackChunker;
    ///
    /// let chunker = FallbackChunker::new(5, 1);
    /// let content = "line1\nline2\nline3\nline4\nline5\nline6\nline7";
    /// let chunks = chunker.chunk(content, "test.txt").unwrap();
    /// assert!(chunks.len() >= 1);
    /// ```
    pub fn chunk(&self, content: &str, path: &str) -> Result<Vec<CodeChunk>> {
        if content.trim().is_empty() {
            return Ok(Vec::new());
        }

        let lines: Vec<&str> = content.lines().collect();
        let total_lines = lines.len();

        // If file is small enough, return as single chunk
        if total_lines <= self.max_chunk_lines {
            return Ok(vec![CodeChunk {
                text: content.to_string(),
                metadata: ChunkMetadata {
                    start_line: 1,
                    end_line: total_lines,
                    chunk_type: "text".to_string(),
                    name: Some(format!("{}:1-{}", path, total_lines)),
                },
            }]);
        }

        let mut chunks = Vec::new();
        let mut start_idx = 0;

        while start_idx < total_lines {
            // Calculate chunk boundaries
            let end_idx = (start_idx + self.max_chunk_lines).min(total_lines);

            // Extract chunk lines
            let chunk_lines = &lines[start_idx..end_idx];
            let chunk_text = chunk_lines.join("\n");

            // Create chunk metadata
            let start_line = start_idx + 1; // 1-indexed
            let end_line = end_idx;

            chunks.push(CodeChunk {
                text: chunk_text,
                metadata: ChunkMetadata {
                    start_line,
                    end_line,
                    chunk_type: "text".to_string(),
                    name: Some(format!("{}:{}-{}", path, start_line, end_line)),
                },
            });

            // Move to next chunk with overlap
            if end_idx >= total_lines {
                break;
            }

            start_idx = end_idx - self.chunk_overlap_lines;

            // Ensure we make progress even with large overlap
            if start_idx <= chunks.last().map_or(0, |c| c.metadata.start_line - 1) {
                start_idx = end_idx;
            }
        }

        Ok(chunks)
    }
}

impl Default for FallbackChunker {
    fn default() -> Self {
        Self::new(100, 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fallback_chunker_small_file() -> Result<()> {
        let chunker = FallbackChunker::new(100, 10);
        let content = "line1\nline2\nline3\nline4\nline5";

        let chunks = chunker.chunk(content, "test.txt")?;

        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].metadata.start_line, 1);
        assert_eq!(chunks[0].metadata.end_line, 5);
        assert_eq!(chunks[0].metadata.chunk_type, "text");

        Ok(())
    }

    #[test]
    fn test_fallback_chunker_large_file() -> Result<()> {
        let chunker = FallbackChunker::new(10, 2);

        // Create 25 lines
        let lines: Vec<String> = (1..=25).map(|i| format!("line{}", i)).collect();
        let content = lines.join("\n");

        let chunks = chunker.chunk(&content, "test.txt")?;

        // Should have multiple chunks
        assert!(chunks.len() > 1);

        // First chunk should start at line 1
        assert_eq!(chunks[0].metadata.start_line, 1);

        // Each chunk should have at most max_chunk_lines
        for chunk in &chunks {
            let line_count = chunk.metadata.end_line - chunk.metadata.start_line + 1;
            assert!(line_count <= 10);
        }

        // Last chunk should end at line 25
        assert_eq!(chunks.last().unwrap().metadata.end_line, 25);

        Ok(())
    }

    #[test]
    fn test_fallback_chunker_overlap() -> Result<()> {
        let chunker = FallbackChunker::new(10, 3);

        let lines: Vec<String> = (1..=20).map(|i| format!("line{}", i)).collect();
        let content = lines.join("\n");

        let chunks = chunker.chunk(&content, "test.txt")?;

        // Verify overlap exists (chunk boundaries should overlap)
        if chunks.len() >= 2 {
            let first_chunk_end = chunks[0].metadata.end_line;
            let second_chunk_start = chunks[1].metadata.start_line;

            // With overlap of 3, second chunk should start 7 lines after first
            // (10 lines - 3 overlap = 7 lines progress)
            assert!(second_chunk_start <= first_chunk_end);
        }

        Ok(())
    }

    #[test]
    fn test_fallback_chunker_empty() -> Result<()> {
        let chunker = FallbackChunker::new(100, 10);
        let chunks = chunker.chunk("", "test.txt")?;

        assert_eq!(chunks.len(), 0);

        Ok(())
    }

    #[test]
    fn test_fallback_chunker_whitespace_only() -> Result<()> {
        let chunker = FallbackChunker::new(100, 10);
        let chunks = chunker.chunk("   \n\n   ", "test.txt")?;

        assert_eq!(chunks.len(), 0);

        Ok(())
    }

    #[test]
    fn test_fallback_chunker_name_generation() -> Result<()> {
        let chunker = FallbackChunker::new(5, 1);

        let content = (1..=12).map(|i| format!("line{}", i)).collect::<Vec<_>>().join("\n");
        let chunks = chunker.chunk(&content, "myfile.txt")?;

        // Check that names contain file path and line ranges
        for chunk in &chunks {
            let name = chunk.metadata.name.as_ref().unwrap();
            assert!(name.contains("myfile.txt"));
            assert!(name.contains(&format!("{}-{}", chunk.metadata.start_line, chunk.metadata.end_line)));
        }

        Ok(())
    }
}
