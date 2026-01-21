//! MCP server implementation
//!
//! Implements the Model Context Protocol server using rmcp SDK.

use std::sync::{Arc, Mutex};
use std::path::PathBuf;
use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use schemars::JsonSchema;

use crate::config::Config;
use crate::embeddings::EmbeddingModel;
use crate::storage::tantivy_store::TantivyStorage;

/// Main MCP server struct
pub struct CtxdMcpServer {
    pub config: Arc<Config>,
    pub project_root: PathBuf,
    pub storage: Arc<TantivyStorage>,
    // Lazy-loaded embeddings for performance
    embeddings: Arc<Mutex<Option<Arc<EmbeddingModel>>>>,
}

impl CtxdMcpServer {
    /// Create a new MCP server instance
    pub fn new(config: Config, project_root: PathBuf, storage: TantivyStorage) -> Self {
        Self {
            config: Arc::new(config),
            project_root,
            storage: Arc::new(storage),
            embeddings: Arc::new(Mutex::new(None)),
        }
    }

    /// Get or initialize the embedding model (lazy loading)
    pub fn get_embeddings(&self) -> Result<Arc<EmbeddingModel>, String> {
        let mut embeddings_guard = self.embeddings.lock().unwrap();

        if embeddings_guard.is_none() {
            let model = EmbeddingModel::new(&self.config.embeddings.model)
                .map_err(|e| format!("Failed to load embedding model: {}", e))?;
            *embeddings_guard = Some(Arc::new(model));
        }

        Ok(embeddings_guard.as_ref().unwrap().clone())
    }
}

// Tool parameter types

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchParams {
    pub query: String,
    #[serde(default = "default_limit")]
    pub limit: usize,
    // Filters
    pub file_filter: Option<String>,
    pub branch: Option<String>,
    pub extensions: Option<Vec<String>>,
    pub directories: Option<Vec<String>>,
    pub chunk_types: Option<Vec<String>>,
    pub languages: Option<Vec<String>>,
    // Search mode
    pub mode: Option<String>,
    // Result enhancement
    pub expand_context: Option<bool>,
    pub deduplicate: Option<bool>,
}

fn default_limit() -> usize {
    10
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SearchResponse {
    pub query: String,
    pub mode: String,
    pub count: usize,
    pub results: Vec<SearchResultItem>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SearchResultItem {
    pub path: String,
    pub start_line: usize,
    pub end_line: usize,
    pub code: String,
    pub score: f32,
    pub language: String,
    pub chunk_type: String,
    pub name: Option<String>,
    pub branch: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct StatusResponse {
    pub total_files: usize,
    pub total_chunks: usize,
    pub total_size_mb: f64,
    pub languages: HashMap<String, usize>,
    pub last_indexed: Option<String>,
    pub indexed: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct IndexParams {
    #[serde(default = "default_path")]
    pub path: String,
    #[serde(default)]
    pub force: bool,
    pub branch: Option<String>,
}

fn default_path() -> String {
    ".".to_string()
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IndexResponse {
    pub path: String,
    pub total_files: usize,
    pub total_chunks: usize,
    pub total_size_mb: f64,
    pub languages: HashMap<String, usize>,
    pub last_indexed: Option<String>,
}
