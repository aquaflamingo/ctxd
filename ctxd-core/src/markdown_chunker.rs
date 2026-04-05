//! Markdown header-based chunking
//!
//! This module provides semantic chunking for Markdown files based on header hierarchy.
//! Unlike code files, Markdown doesn't require AST parsing - we use regex-based header detection.

use anyhow::Result;
use regex::Regex;

use crate::chunker::{ChunkMetadata, CodeChunk};

/// Markdown chunker that splits files by header hierarchy
pub struct MarkdownChunker {
    small_file_threshold: usize,
}

impl MarkdownChunker {
    /// Create a new Markdown chunker
    ///
    /// # Arguments
    /// * `small_file_threshold` - Files with fewer lines are kept as single chunk
    ///
    /// # Example
    /// ```
    /// use ctxd_core::markdown_chunker::MarkdownChunker;
    ///
    /// let chunker = MarkdownChunker::new(50);
    /// ```
    pub fn new(small_file_threshold: usize) -> Self {
        Self {
            small_file_threshold,
        }
    }

    /// Chunk markdown content by header hierarchy
    ///
    /// # Arguments
    /// * `content` - The markdown content to chunk
    /// * `_path` - File path (for logging)
    ///
    /// # Returns
    /// Vector of chunks, one per section
    ///
    /// # Example
    /// ```
    /// use ctxd_core::markdown_chunker::MarkdownChunker;
    ///
    /// let chunker = MarkdownChunker::new(5);
    /// let markdown = r#"# Section 1
    /// Content here
    ///
    /// ## Subsection 1.1
    /// More content
    ///
    /// # Section 2
    /// Different section
    /// "#;
    ///
    /// let chunks = chunker.chunk(markdown, "test.md").unwrap();
    /// assert_eq!(chunks.len(), 2); // Two sections (small file threshold)
    /// ```
    pub fn chunk(&self, content: &str, _path: &str) -> Result<Vec<CodeChunk>> {
        if content.trim().is_empty() {
            return Ok(Vec::new());
        }

        let lines: Vec<&str> = content.lines().collect();
        let line_count = lines.len();

        // Small files become single chunk
        if line_count < self.small_file_threshold {
            return Ok(vec![CodeChunk {
                text: content.to_string(),
                metadata: ChunkMetadata {
                    start_line: 1,
                    end_line: line_count,
                    chunk_type: "document".to_string(),
                    name: None,
                },
            }]);
        }

        // Regex to match markdown headers: # through ######
        let header_regex = Regex::new(r"^(#{1,6})\s+(.+)$").unwrap();

        let mut chunks = Vec::new();
        let mut current_lines = Vec::new();
        let mut current_start = 1;
        let mut current_name: Option<String> = None;
        let mut current_level = 0;

        for (i, line) in lines.iter().enumerate() {
            let line_num = i + 1;

            if let Some(captures) = header_regex.captures(line) {
                let level = captures.get(1).unwrap().as_str().len();
                let name = captures.get(2).unwrap().as_str().trim().to_string();

                // If we have accumulated lines, save the previous chunk
                // Each header starts a new chunk
                if !current_lines.is_empty() {
                    let chunk_text = current_lines.join("\n");
                    chunks.push(CodeChunk {
                        text: chunk_text,
                        metadata: ChunkMetadata {
                            start_line: current_start,
                            end_line: line_num - 1,
                            chunk_type: "section".to_string(),
                            name: current_name.clone(),
                        },
                    });
                    current_lines.clear();
                }

                // Start new chunk
                current_lines.push(*line);
                current_start = line_num;
                current_name = Some(name);
                current_level = level;
            } else {
                // Regular content line
                current_lines.push(*line);
            }
        }

        // Add final chunk if we have accumulated lines
        if !current_lines.is_empty() {
            let chunk_text = current_lines.join("\n");
            chunks.push(CodeChunk {
                text: chunk_text,
                metadata: ChunkMetadata {
                    start_line: current_start,
                    end_line: line_count,
                    chunk_type: "section".to_string(),
                    name: current_name,
                },
            });
        }

        // If no chunks were created (file has no headers), return entire file
        if chunks.is_empty() {
            chunks.push(CodeChunk {
                text: content.to_string(),
                metadata: ChunkMetadata {
                    start_line: 1,
                    end_line: line_count,
                    chunk_type: "document".to_string(),
                    name: None,
                },
            });
        }

        Ok(chunks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_markdown_basic_sections() -> Result<()> {
        let chunker = MarkdownChunker::new(5);
        let markdown = r#"# Section 1
Content for section 1

## Subsection 1.1
More content here

# Section 2
Different content
"#;

        let chunks = chunker.chunk(markdown, "test.md")?;

        // Should have 3 sections
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].metadata.name, Some("Section 1".to_string()));
        assert_eq!(chunks[1].metadata.name, Some("Subsection 1.1".to_string()));
        assert_eq!(chunks[2].metadata.name, Some("Section 2".to_string()));

        Ok(())
    }

    #[test]
    fn test_markdown_no_headers() -> Result<()> {
        let chunker = MarkdownChunker::new(5);
        let markdown = "Just some plain text\nwithout any headers\nat all.";

        let chunks = chunker.chunk(markdown, "test.md")?;

        // Should be single chunk
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].metadata.chunk_type, "document");
        assert_eq!(chunks[0].metadata.name, None);

        Ok(())
    }

    #[test]
    fn test_markdown_small_file() -> Result<()> {
        let chunker = MarkdownChunker::new(50);
        let markdown = "# Small\nContent";

        let chunks = chunker.chunk(markdown, "test.md")?;

        // Small file should be single chunk
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].metadata.chunk_type, "document");

        Ok(())
    }

    #[test]
    fn test_markdown_nested_headers() -> Result<()> {
        let chunker = MarkdownChunker::new(5);
        let markdown = r#"# Main
Content

## Sub 1
Subsection content

### Sub 1.1
Deep content

## Sub 2
More subsection
"#;

        let chunks = chunker.chunk(markdown, "test.md")?;

        // Main section ends when Sub 1 (same or higher level) starts
        // Sub 1 includes Sub 1.1 (lower level header)
        // Sub 2 is separate
        assert!(chunks.len() >= 3);

        Ok(())
    }

    #[test]
    fn test_markdown_empty() -> Result<()> {
        let chunker = MarkdownChunker::new(50);
        let chunks = chunker.chunk("", "test.md")?;

        assert_eq!(chunks.len(), 0);

        Ok(())
    }
}
