//! Tree-sitter based code chunking
//!
//! This module provides high-performance code chunking using tree-sitter.
//! It extracts functions, classes, and other semantic units from code.
//! Expected speedup: 2-5x compared to Python implementation.

use anyhow::{Context, Result};
use rayon::prelude::*;
use tree_sitter::{Language, Parser, Query, QueryCursor};

/// Supported programming languages
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupportedLanguage {
    Python,
    JavaScript,
    TypeScript,
    Go,
}

impl SupportedLanguage {
    /// Get the tree-sitter language for this language
    pub fn tree_sitter_language(&self) -> Language {
        match self {
            Self::Python => tree_sitter_python::language(),
            Self::JavaScript => tree_sitter_javascript::language(),
            Self::TypeScript => tree_sitter_typescript::language_typescript(),
            Self::Go => tree_sitter_go::language(),
        }
    }

    /// Get the query pattern for extracting definitions
    pub fn definition_query(&self) -> &str {
        match self {
            Self::Python => {
                r#"
                (function_definition
                    name: (identifier) @name) @definition
                (class_definition
                    name: (identifier) @name) @definition
                "#
            }
            Self::JavaScript => {
                r#"
                (function_declaration
                    name: (identifier) @name) @definition
                (class_declaration
                    name: (identifier) @name) @definition
                (method_definition
                    name: (property_identifier) @name) @definition
                (lexical_declaration
                    (variable_declarator
                        name: (identifier) @name
                        value: (arrow_function)) @definition)
                (lexical_declaration
                    (variable_declarator
                        name: (identifier) @name
                        value: (function_expression)) @definition)
                (variable_declaration
                    (variable_declarator
                        name: (identifier) @name
                        value: (arrow_function)) @definition)
                (variable_declaration
                    (variable_declarator
                        name: (identifier) @name
                        value: (function_expression)) @definition)
                "#
            }
            Self::TypeScript => {
                r#"
                (function_declaration
                    name: (identifier) @name) @definition
                (class_declaration
                    name: (type_identifier) @name) @definition
                (method_definition
                    name: (property_identifier) @name) @definition
                (interface_declaration
                    name: (type_identifier) @name) @definition
                (type_alias_declaration
                    name: (type_identifier) @name) @definition
                (lexical_declaration
                    (variable_declarator
                        name: (identifier) @name
                        value: (arrow_function)) @definition)
                (lexical_declaration
                    (variable_declarator
                        name: (identifier) @name
                        value: (function_expression)) @definition)
                (variable_declaration
                    (variable_declarator
                        name: (identifier) @name
                        value: (arrow_function)) @definition)
                (variable_declaration
                    (variable_declarator
                        name: (identifier) @name
                        value: (function_expression)) @definition)
                "#
            }
            Self::Go => {
                r#"
                (function_declaration
                    name: (identifier) @name) @definition
                (method_declaration
                    name: (field_identifier) @name) @definition
                (type_spec
                    name: (type_identifier) @name) @definition
                "#
            }
        }
    }
}

/// Metadata for a code chunk
#[derive(Debug, Clone)]
pub struct ChunkMetadata {
    pub start_line: usize,
    pub end_line: usize,
    pub chunk_type: String,
    pub name: Option<String>,
}

/// A code chunk with its text and metadata
#[derive(Debug, Clone)]
pub struct CodeChunk {
    pub text: String,
    pub metadata: ChunkMetadata,
}

/// Tree-sitter based code chunker
pub struct TreeSitterChunker {
    language: SupportedLanguage,
    parser: Parser,
    query: Query,
    small_file_threshold: usize,
    max_chunk_size: usize,
}

impl TreeSitterChunker {
    /// Create a new tree-sitter chunker for a specific language
    ///
    /// # Arguments
    /// * `language` - The programming language to parse
    /// * `small_file_threshold` - Files with fewer lines are kept as single chunk
    /// * `max_chunk_size` - Maximum chunk size for fallback chunker
    ///
    /// # Example
    /// ```
    /// use ctxd_core::chunker::{TreeSitterChunker, SupportedLanguage};
    ///
    /// let chunker = TreeSitterChunker::new(
    ///     SupportedLanguage::Python,
    ///     50,
    ///     500
    /// ).unwrap();
    /// ```
    pub fn new(
        language: SupportedLanguage,
        small_file_threshold: usize,
        max_chunk_size: usize,
    ) -> Result<Self> {
        let ts_language = language.tree_sitter_language();
        let mut parser = Parser::new();
        parser
            .set_language(&ts_language)
            .context("Failed to set parser language")?;

        let query = Query::new(&ts_language, language.definition_query())
            .context("Failed to create query")?;

        Ok(Self {
            language,
            parser,
            query,
            small_file_threshold,
            max_chunk_size,
        })
    }

    /// Chunk code into semantic units (functions, classes, etc.)
    ///
    /// # Arguments
    /// * `content` - The source code to chunk
    /// * `path` - File path for logging
    ///
    /// # Returns
    /// Vector of code chunks
    ///
    /// # Example
    /// ```
    /// use ctxd_core::chunker::{TreeSitterChunker, SupportedLanguage};
    ///
    /// // Use a low threshold so small files are chunked by definition
    /// let mut chunker = TreeSitterChunker::new(
    ///     SupportedLanguage::Python,
    ///     5,  // Small file threshold
    ///     500
    /// ).unwrap();
    ///
    /// let code = r#"
    /// def hello():
    ///     print("Hello")
    ///
    /// def world():
    ///     print("World")
    /// "#;
    ///
    /// let chunks = chunker.chunk(code, "example.py").unwrap();
    /// assert_eq!(chunks.len(), 2);
    /// ```
    pub fn chunk(&mut self, content: &str, path: &str) -> Result<Vec<CodeChunk>> {
        if content.trim().is_empty() {
            return Ok(Vec::new());
        }

        let line_count = content.lines().count();

        // Parse the code - with fallback on error
        let tree = match self.parser.parse(content, None) {
            Some(t) => t,
            None => {
                eprintln!("Tree-sitter parsing failed for {}, using fallback chunker", path);
                return self.fallback_chunk(content, path);
            }
        };

        let root_node = tree.root_node();

        // Check for parse errors - if tree has errors, use fallback
        if root_node.has_error() {
            eprintln!("Parse errors detected in {}, using fallback chunker", path);
            return self.fallback_chunk(content, path);
        }

        // If file is small, return as single chunk
        if line_count < self.small_file_threshold {
            return Ok(vec![CodeChunk {
                text: content.to_string(),
                metadata: ChunkMetadata {
                    start_line: 1,
                    end_line: line_count,
                    chunk_type: "block".to_string(),
                    name: None,
                },
            }]);
        }

        // Extract definitions using query
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&self.query, root_node, content.as_bytes());

        let mut chunks = Vec::new();

        for match_ in matches {
            // Find the definition and name captures
            let mut definition_node = None;
            let mut name_text = None;

            for capture in match_.captures {
                let capture_name = &self.query.capture_names()[capture.index as usize];
                if *capture_name == "definition" {
                    definition_node = Some(capture.node);
                } else if *capture_name == "name" {
                    name_text = Some(
                        content[capture.node.byte_range()]
                            .to_string()
                    );
                }
            }

            if let Some(node) = definition_node {
                let start_line = node.start_position().row + 1;
                let end_line = node.end_position().row + 1;
                let chunk_text = content[node.byte_range()].to_string();

                // Determine chunk type based on node type
                let chunk_type = match node.kind() {
                    "function_definition" | "function_declaration" | "method_definition" | "method_declaration" => "function",
                    "class_definition" | "class_declaration" => "class",
                    "interface_declaration" => "interface",
                    "type_spec" | "type_alias_declaration" => "type",
                    "variable_declarator" | "lexical_declaration" | "variable_declaration" => "function", // For arrow/function expressions
                    _ => "block",
                };

                chunks.push(CodeChunk {
                    text: chunk_text,
                    metadata: ChunkMetadata {
                        start_line,
                        end_line,
                        chunk_type: chunk_type.to_string(),
                        name: name_text,
                    },
                });
            }
        }

        // If no chunks were extracted, return whole file as one chunk
        if chunks.is_empty() {
            chunks.push(CodeChunk {
                text: content.to_string(),
                metadata: ChunkMetadata {
                    start_line: 1,
                    end_line: line_count,
                    chunk_type: "block".to_string(),
                    name: None,
                },
            });
        }

        Ok(chunks)
    }

    /// Fallback chunking when tree-sitter parsing fails
    ///
    /// Uses a simple line-based chunker as a fallback.
    ///
    /// # Arguments
    /// * `content` - The source code to chunk
    /// * `path` - File path for logging
    ///
    /// # Returns
    /// Vector of code chunks
    fn fallback_chunk(&self, content: &str, path: &str) -> Result<Vec<CodeChunk>> {
        use crate::fallback_chunker::FallbackChunker;

        let fallback = FallbackChunker::new(
            self.max_chunk_size,
            self.max_chunk_size / 10, // 10% overlap
        );

        fallback.chunk(content, path)
    }

    /// Chunk multiple files in parallel
    ///
    /// # Arguments
    /// * `files` - Slice of (content, path) tuples
    ///
    /// # Returns
    /// Vector of (path, chunks) tuples
    pub fn chunk_parallel(&self, files: &[(String, String)]) -> Vec<(String, Vec<CodeChunk>)> {
        files
            .par_iter()
            .map(|(content, path)| {
                let mut chunker = Self::new(
                    self.language,
                    self.small_file_threshold,
                    self.max_chunk_size,
                )
                .unwrap();

                let chunks = chunker.chunk(content, path).unwrap_or_default();
                (path.clone(), chunks)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chunk_python() -> Result<()> {
        // Use a small threshold so the code is chunked into definitions
        let mut chunker = TreeSitterChunker::new(SupportedLanguage::Python, 5, 500)?;

        let code = r#"
def hello():
    print("Hello")

def world():
    print("World")

class Greeter:
    def greet(self):
        print("Hi")
"#;

        let chunks = chunker.chunk(code, "test.py")?;

        // Should extract 3 definitions: hello, world, and Greeter
        assert!(chunks.len() >= 3, "Expected at least 3 chunks, got {}", chunks.len());

        // Check that we have function and class chunks
        let chunk_types: Vec<_> = chunks.iter().map(|c| c.metadata.chunk_type.as_str()).collect();
        assert!(chunk_types.contains(&"function"));
        assert!(chunk_types.contains(&"class"));

        Ok(())
    }

    #[test]
    fn test_chunk_small_file() -> Result<()> {
        let mut chunker = TreeSitterChunker::new(SupportedLanguage::Python, 50, 500)?;

        let code = "x = 1\ny = 2";

        let chunks = chunker.chunk(code, "test.py")?;

        // Small file should be one chunk
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].metadata.chunk_type, "block");

        Ok(())
    }

    #[test]
    fn test_chunk_empty() -> Result<()> {
        let mut chunker = TreeSitterChunker::new(SupportedLanguage::Python, 50, 500)?;

        let chunks = chunker.chunk("", "test.py")?;

        assert_eq!(chunks.len(), 0);

        Ok(())
    }

    // JavaScript Tests
    #[test]
    fn test_chunk_javascript_functions() -> Result<()> {
        let mut chunker = TreeSitterChunker::new(SupportedLanguage::JavaScript, 5, 500)?;

        let code = r#"
function hello() {
    console.log("Hello");
}

function world() {
    return "World";
}

class MyClass {
    greet() {
        console.log("Hi");
    }
}
"#;

        let chunks = chunker.chunk(code, "test.js")?;

        // Should extract: hello, world, MyClass
        assert!(chunks.len() >= 3, "Expected at least 3 chunks, got {}", chunks.len());

        // Check chunk types
        let chunk_types: Vec<_> = chunks.iter().map(|c| c.metadata.chunk_type.as_str()).collect();
        assert!(chunk_types.contains(&"function"));
        assert!(chunk_types.contains(&"class"));

        Ok(())
    }

    #[test]
    fn test_chunk_javascript_arrow_functions() -> Result<()> {
        let mut chunker = TreeSitterChunker::new(SupportedLanguage::JavaScript, 5, 500)?;

        let code = r#"
const add = (a, b) => {
    return a + b;
};

const multiply = (a, b) => a * b;

let greet = function(name) {
    return `Hello ${name}`;
};
"#;

        let chunks = chunker.chunk(code, "test.js")?;

        // Should extract: add, multiply, greet
        assert!(chunks.len() >= 3, "Expected at least 3 chunks, got {}", chunks.len());

        // All should be recognized as functions
        for chunk in &chunks {
            assert_eq!(chunk.metadata.chunk_type, "function");
        }

        // Check names
        let names: Vec<_> = chunks.iter().filter_map(|c| c.metadata.name.as_ref()).collect();
        assert!(names.iter().any(|n| n.contains("add")));
        assert!(names.iter().any(|n| n.contains("multiply")));
        assert!(names.iter().any(|n| n.contains("greet")));

        Ok(())
    }

    // TypeScript Tests
    #[test]
    fn test_chunk_typescript_interfaces() -> Result<()> {
        let mut chunker = TreeSitterChunker::new(SupportedLanguage::TypeScript, 5, 500)?;

        let code = r#"
interface User {
    name: string;
    age: number;
}

type Point = {
    x: number;
    y: number;
};

class UserService {
    getUser(): User {
        return { name: "Alice", age: 30 };
    }
}
"#;

        let chunks = chunker.chunk(code, "test.ts")?;

        // Should extract: User interface, Point type, UserService class
        assert!(chunks.len() >= 3, "Expected at least 3 chunks, got {}", chunks.len());

        // Check for interface and type chunks
        let chunk_types: Vec<_> = chunks.iter().map(|c| c.metadata.chunk_type.as_str()).collect();
        assert!(chunk_types.contains(&"interface"));
        assert!(chunk_types.contains(&"type"));
        assert!(chunk_types.contains(&"class"));

        Ok(())
    }

    #[test]
    fn test_chunk_typescript_functions() -> Result<()> {
        let mut chunker = TreeSitterChunker::new(SupportedLanguage::TypeScript, 5, 500)?;

        let code = r#"
function add(a: number, b: number): number {
    return a + b;
}

const multiply = (a: number, b: number): number => {
    return a * b;
};
"#;

        let chunks = chunker.chunk(code, "test.ts")?;

        // Should extract: add, multiply
        assert!(chunks.len() >= 2, "Expected at least 2 chunks, got {}", chunks.len());

        Ok(())
    }

    // Go Tests
    #[test]
    fn test_chunk_go_functions() -> Result<()> {
        let mut chunker = TreeSitterChunker::new(SupportedLanguage::Go, 5, 500)?;

        let code = r#"
package main

func hello() {
    fmt.Println("Hello")
}

func add(a, b int) int {
    return a + b
}

type User struct {
    Name string
    Age  int
}
"#;

        let chunks = chunker.chunk(code, "test.go")?;

        // Should extract: hello, add, User
        assert!(chunks.len() >= 3, "Expected at least 3 chunks, got {}", chunks.len());

        // Check for function and type chunks
        let chunk_types: Vec<_> = chunks.iter().map(|c| c.metadata.chunk_type.as_str()).collect();
        assert!(chunk_types.contains(&"function"));
        assert!(chunk_types.contains(&"type"));

        Ok(())
    }

    #[test]
    fn test_chunk_go_methods() -> Result<()> {
        let mut chunker = TreeSitterChunker::new(SupportedLanguage::Go, 5, 500)?;

        let code = r#"
package main

type Point struct {
    X, Y int
}

func (p *Point) Move(dx, dy int) {
    p.X += dx
    p.Y += dy
}

func (p Point) String() string {
    return fmt.Sprintf("(%d, %d)", p.X, p.Y)
}
"#;

        let chunks = chunker.chunk(code, "test.go")?;

        // Should extract: Point, Move, String
        assert!(chunks.len() >= 3, "Expected at least 3 chunks, got {}", chunks.len());

        // Check for methods
        let names: Vec<_> = chunks.iter().filter_map(|c| c.metadata.name.as_ref()).collect();
        assert!(names.iter().any(|n| n.contains("Move")));
        assert!(names.iter().any(|n| n.contains("String")));

        Ok(())
    }

    #[test]
    fn test_chunk_go_interfaces() -> Result<()> {
        let mut chunker = TreeSitterChunker::new(SupportedLanguage::Go, 5, 500)?;

        let code = r#"
package main

type Reader interface {
    Read(p []byte) (n int, err error)
}

type Writer interface {
    Write(p []byte) (n int, err error)
}
"#;

        let chunks = chunker.chunk(code, "test.go")?;

        // Should extract: Reader, Writer
        assert!(chunks.len() >= 2, "Expected at least 2 chunks, got {}", chunks.len());

        // Both should be type chunks
        for chunk in &chunks {
            assert_eq!(chunk.metadata.chunk_type, "type");
        }

        Ok(())
    }
}
