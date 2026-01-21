//! MCP tool implementations
//!
//! Implements the three main tools: ctx_search, ctx_status, ctx_index

use ordered_float::OrderedFloat;

use crate::search::{SearchEngine, SearchQuery, SearchMode, SearchFilters};
use crate::storage::VectorStorage;  // Import trait for get_stats method
use crate::indexer::pipeline::IndexingPipeline;

use super::server::{
    CtxdMcpServer, SearchParams, SearchResponse, SearchResultItem,
    StatusResponse, IndexParams, IndexResponse,
};

impl CtxdMcpServer {
    /// Execute a semantic code search
    pub fn ctx_search(&self, params: SearchParams) -> Result<SearchResponse, String> {
        // Get search mode
        let mode_str = params.mode.as_deref()
            .unwrap_or(&self.config.search.mode);

        let mode = match mode_str {
            "vector" => SearchMode::Vector,
            "fts" => SearchMode::Fts,
            "hybrid" | _ => SearchMode::Hybrid {
                fts_weight: OrderedFloat(self.config.search.fts_weight),
            },
        };

        // Generate query embedding if needed
        let query_vector = match mode {
            SearchMode::Vector | SearchMode::Hybrid { .. } => {
                let embeddings = self.get_embeddings()
                    .map_err(|e| format!("Failed to load embeddings: {}", e))?;
                Some(embeddings.embed_text(&params.query)
                    .map_err(|e| format!("Embedding failed: {}", e))?)
            }
            SearchMode::Fts => None,
        };

        // Build search filters
        let filters = SearchFilters {
            file_pattern: params.file_filter,
            branch: params.branch,
            extensions: params.extensions.unwrap_or_default(),
            directories: params.directories.unwrap_or_default(),
            chunk_types: params.chunk_types.unwrap_or_default(),
            languages: params.languages.unwrap_or_default(),
            min_score: Some(self.config.search.min_score),
        };

        // Create search query
        let deduplicate = params.deduplicate.unwrap_or(self.config.search.deduplicate);
        let expand_context = params.expand_context.unwrap_or(self.config.search.expand_context);

        let search_query = SearchQuery {
            text: params.query.clone(),
            mode,
            limit: params.limit,
            filters,
            deduplicate,
            expand_context,
            context_lines_before: self.config.search.context_lines_before,
            context_lines_after: self.config.search.context_lines_after,
        };

        // Create search engine
        let search_engine = SearchEngine::new(self.storage.as_ref() as &dyn crate::storage::VectorStorage);

        // Execute search
        let results = search_engine.search(&search_query, query_vector.as_deref())
            .map_err(|e| format!("Search failed: {}", e))?;

        // Format results
        let formatted_results: Vec<SearchResultItem> = results.iter().map(|r| {
            SearchResultItem {
                path: r.chunk.path.clone(),
                start_line: r.chunk.start_line,
                end_line: r.chunk.end_line,
                code: r.chunk.text.clone(),
                score: r.score,
                language: r.chunk.language.clone(),
                chunk_type: r.chunk.chunk_type.clone(),
                name: r.chunk.name.clone(),
                branch: r.chunk.branch.clone(),
            }
        }).collect();

        Ok(SearchResponse {
            query: params.query,
            mode: mode_str.to_string(),
            count: formatted_results.len(),
            results: formatted_results,
        })
    }

    /// Get index statistics
    pub fn ctx_status(&self) -> Result<StatusResponse, String> {
        let stats = self.storage.get_stats()
            .map_err(|e| format!("Failed to get stats: {}", e))?;

        // Convert timestamp to string (ISO 8601 format)
        let last_indexed_str = stats.last_indexed.map(|ts| {
            use std::time::{Duration, UNIX_EPOCH};

            let datetime = UNIX_EPOCH + Duration::from_secs_f64(ts);
            // Format as ISO 8601 (simplified)
            format!("{:?}", datetime)
        });

        Ok(StatusResponse {
            total_files: stats.total_files,
            total_chunks: stats.total_chunks,
            total_size_mb: (stats.total_size_bytes as f64) / (1024.0 * 1024.0),
            languages: stats.languages,
            last_indexed: last_indexed_str,
            indexed: stats.total_chunks > 0,
        })
    }

    /// Index a file or directory
    pub fn ctx_index(&self, params: IndexParams) -> Result<IndexResponse, String> {
        // Resolve path relative to project root
        let target_path = self.project_root.join(&params.path);

        if !target_path.exists() {
            return Err(format!("Path does not exist: {}", params.path));
        }

        // Get embeddings (lazy-loaded) - trigger initialization
        let _ = self.get_embeddings()
            .map_err(|e| format!("Failed to load embeddings: {}", e))?;

        // Create indexing pipeline
        // Note: We need to clone storage as Box<dyn VectorStorage>
        // This is a bit tricky due to trait object limitations
        // For now, we'll create a new TantivyStorage instance pointing to the same database
        let db_path = self.project_root.join(".ctxd").join("data");
        let storage = crate::storage::tantivy_store::TantivyStorage::new(&db_path, "chunks")
            .map_err(|e| format!("Failed to create storage: {}", e))?;

        // Dereference Arc<EmbeddingModel> to get EmbeddingModel (this will fail due to no Clone)
        // We need to create a new instance or find another way
        // For now, let's create a new embedding model instance
        let embeddings_model = crate::embeddings::EmbeddingModel::new(&self.config.embeddings.model)
            .map_err(|e| format!("Failed to load embeddings: {}", e))?;

        let mut pipeline = IndexingPipeline::new(
            (*self.config).clone(),
            Box::new(storage),
            embeddings_model,
        );

        // Run indexing
        let stats = pipeline.index_path(
            &target_path,
            params.force,
            params.branch,
        ).map_err(|e| format!("Indexing failed: {}", e))?;

        // Convert timestamp to string
        let last_indexed_str = stats.last_indexed.map(|ts| {
            use std::time::{Duration, UNIX_EPOCH};
            let datetime = UNIX_EPOCH + Duration::from_secs_f64(ts);
            format!("{:?}", datetime)
        });

        Ok(IndexResponse {
            path: params.path,
            total_files: stats.total_files,
            total_chunks: stats.total_chunks,
            total_size_mb: (stats.total_size_bytes as f64) / (1024.0 * 1024.0),
            languages: stats.languages,
            last_indexed: last_indexed_str,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use tempfile::TempDir;

    #[test]
    fn test_search_params_default_limit() {
        let json = r#"{"query": "test"}"#;
        let params: SearchParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.limit, 10);
    }

    #[test]
    fn test_index_params_default_path() {
        let json = r#"{}"#;
        let params: IndexParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.path, ".");
        assert_eq!(params.force, false);
    }
}
