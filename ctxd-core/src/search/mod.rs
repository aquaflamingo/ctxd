//! Search engine for semantic code search
//!
//! This module provides vector search, full-text search (BM25), and hybrid search
//! capabilities with support for filtering, deduplication, and result enhancement.

pub mod vector;
pub mod fts;
pub mod hybrid;
pub mod filters;
pub mod enhancer;

use crate::models::CodeChunk;
use crate::error::CtxdResult;
use crate::storage::VectorStorage;
use ordered_float::OrderedFloat;

/// Search mode enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMode {
    /// Pure vector similarity search
    Vector,
    /// Full-text search (BM25)
    Fts,
    /// Hybrid search combining vector + FTS
    Hybrid { fts_weight: OrderedFloat<f32> },
}

/// Search result with score
#[derive(Debug, Clone)]
pub struct SearchResult {
    /// Search relevance score (higher is better)
    pub score: f32,
    /// Code chunk
    pub chunk: CodeChunk,
}

impl SearchResult {
    pub fn new(score: f32, chunk: CodeChunk) -> Self {
        Self { score, chunk }
    }
}

/// Search filters
#[derive(Debug, Clone, Default)]
pub struct SearchFilters {
    /// Filter by file path pattern (glob)
    pub file_pattern: Option<String>,
    /// Filter by git branch
    pub branch: Option<String>,
    /// Filter by file extensions (e.g., [".py", ".js"])
    pub extensions: Vec<String>,
    /// Filter by directory prefixes (e.g., ["src/", "lib/"])
    pub directories: Vec<String>,
    /// Filter by chunk types (e.g., ["function", "class"])
    pub chunk_types: Vec<String>,
    /// Filter by languages (e.g., ["python", "javascript"])
    pub languages: Vec<String>,
    /// Minimum similarity score threshold
    pub min_score: Option<f32>,
}

/// Search query configuration
#[derive(Debug, Clone)]
pub struct SearchQuery {
    /// Query text or vector
    pub text: String,
    /// Search mode
    pub mode: SearchMode,
    /// Maximum number of results
    pub limit: usize,
    /// Search filters
    pub filters: SearchFilters,
    /// Enable result deduplication
    pub deduplicate: bool,
    /// Expand results with surrounding context
    pub expand_context: bool,
    /// Number of context lines before
    pub context_lines_before: usize,
    /// Number of context lines after
    pub context_lines_after: usize,
}

impl Default for SearchQuery {
    fn default() -> Self {
        Self {
            text: String::new(),
            mode: SearchMode::Hybrid {
                fts_weight: OrderedFloat(0.5),
            },
            limit: 10,
            filters: SearchFilters::default(),
            deduplicate: true,
            expand_context: false,
            context_lines_before: 3,
            context_lines_after: 3,
        }
    }
}

/// Main search engine
pub struct SearchEngine<'a> {
    storage: &'a dyn VectorStorage,
}

impl<'a> SearchEngine<'a> {
    /// Create a new search engine
    pub fn new(storage: &'a dyn VectorStorage) -> Self {
        Self { storage }
    }

    /// Execute a search query
    ///
    /// # Arguments
    /// * `query` - Search query configuration
    /// * `query_vector` - Pre-computed query embedding (optional)
    ///
    /// # Returns
    /// * `CtxdResult<Vec<SearchResult>>` - Ranked search results
    pub fn search(
        &self,
        query: &SearchQuery,
        query_vector: Option<&[f32]>,
    ) -> CtxdResult<Vec<SearchResult>> {
        // Get all chunks from storage
        let all_chunks = self.get_all_chunks()?;

        // Apply filters
        let filtered_chunks = filters::apply_filters(&all_chunks, &query.filters);

        // Perform search based on mode
        let mut results = match query.mode {
            SearchMode::Vector => {
                if let Some(vec) = query_vector {
                    vector::search_vector(&filtered_chunks, vec, query.limit)
                } else {
                    return Err(crate::error::CtxdError::Indexing(
                        "Vector search requires query_vector".to_string(),
                    ));
                }
            }
            SearchMode::Fts => fts::search_bm25(&filtered_chunks, &query.text, query.limit)?,
            SearchMode::Hybrid { fts_weight } => {
                if let Some(vec) = query_vector {
                    hybrid::search_hybrid(
                        &filtered_chunks,
                        &query.text,
                        vec,
                        fts_weight.0,
                        query.limit,
                    )?
                } else {
                    return Err(crate::error::CtxdError::Indexing(
                        "Hybrid search requires query_vector".to_string(),
                    ));
                }
            }
        };

        // Apply minimum score threshold
        if let Some(min_score) = query.filters.min_score {
            results.retain(|r| r.score >= min_score);
        }

        // Deduplicate results if enabled
        if query.deduplicate {
            results = enhancer::deduplicate_results(results);
        }

        // Expand context if enabled
        if query.expand_context {
            results = enhancer::expand_context(
                results,
                query.context_lines_before,
                query.context_lines_after,
            )?;
        }

        Ok(results)
    }

    /// Get all chunks from storage
    fn get_all_chunks(&self) -> CtxdResult<Vec<CodeChunk>> {
        self.storage.get_all_chunks()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_query_default() {
        let query = SearchQuery::default();
        assert_eq!(query.limit, 10);
        assert!(query.deduplicate);
        assert!(!query.expand_context);
    }

    #[test]
    fn test_search_result_creation() {
        let chunk = CodeChunk {
            vector: vec![0.1; 384],
            text: "test".to_string(),
            path: "test.py".to_string(),
            start_line: 1,
            end_line: 1,
            chunk_type: "function".to_string(),
            name: Some("test".to_string()),
            language: "python".to_string(),
            file_hash: "abc123".to_string(),
            indexed_at: 1234567890.0,
            branch: Some("main".to_string()),
        };

        let result = SearchResult::new(0.95, chunk);
        assert_eq!(result.score, 0.95);
        assert_eq!(result.chunk.path, "test.py");
    }
}
