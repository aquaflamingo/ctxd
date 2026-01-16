//! Configuration management for ctxd
//!
//! Provides TOML configuration parsing with sensible defaults matching the Python implementation.

use serde::{Deserialize, Serialize};
use std::path::Path;
use crate::error::{CtxdError, CtxdResult};

/// Main configuration struct
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Config {
    #[serde(default)]
    pub indexer: IndexerConfig,

    #[serde(default)]
    pub embeddings: EmbeddingsConfig,

    #[serde(default)]
    pub search: SearchConfig,

    #[serde(default)]
    pub git: GitConfig,

    #[serde(default)]
    pub performance: PerformanceConfig,
}

/// Indexer configuration
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct IndexerConfig {
    #[serde(default = "default_exclude")]
    pub exclude: Vec<String>,

    #[serde(default)]
    pub include: Vec<String>,

    #[serde(default = "default_max_file_size")]
    pub max_file_size: usize,

    #[serde(default = "default_max_chunk_size")]
    pub max_chunk_size: usize,

    #[serde(default = "default_chunk_overlap")]
    pub chunk_overlap: usize,

    #[serde(default = "default_small_file_threshold")]
    pub small_file_threshold: usize,
}

/// Embeddings configuration
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EmbeddingsConfig {
    #[serde(default = "default_model")]
    pub model: String,

    #[serde(default = "default_batch_size")]
    pub batch_size: usize,
}

/// Search configuration
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SearchConfig {
    #[serde(default = "default_search_limit")]
    pub default_limit: usize,

    #[serde(default = "default_min_score")]
    pub min_score: f32,

    #[serde(default = "default_search_mode")]
    pub mode: String,

    #[serde(default = "default_fts_weight")]
    pub fts_weight: f32,

    #[serde(default = "default_true")]
    pub deduplicate: bool,

    #[serde(default = "default_overlap_threshold")]
    pub overlap_threshold: f32,

    #[serde(default = "default_false")]
    pub expand_context: bool,

    #[serde(default = "default_context_lines")]
    pub context_lines_before: usize,

    #[serde(default = "default_context_lines")]
    pub context_lines_after: usize,

    #[serde(default = "default_recency_weight")]
    pub recency_weight: f32,
}

/// Git configuration
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GitConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,

    #[serde(default = "default_true")]
    pub cleanup_deleted: bool,

    #[serde(default = "default_true")]
    pub nested_gitignore: bool,
}

/// Performance configuration
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PerformanceConfig {
    #[serde(default = "default_max_workers")]
    pub max_workers: usize,

    #[serde(default = "default_true")]
    pub parallel_enabled: bool,

    #[serde(default = "default_true")]
    pub batch_embedding: bool,
}

// Default value functions for serde

fn default_exclude() -> Vec<String> {
    vec![
        "node_modules".to_string(),
        "*.min.js".to_string(),
        "dist".to_string(),
        "build".to_string(),
        ".venv".to_string(),
        "venv".to_string(),
        "__pycache__".to_string(),
        "*.pyc".to_string(),
        ".git".to_string(),
        ".ctxd".to_string(),
        ".ctxcache".to_string(),
    ]
}

fn default_max_file_size() -> usize {
    1048576 // 1MB
}

fn default_max_chunk_size() -> usize {
    500
}

fn default_chunk_overlap() -> usize {
    50
}

fn default_small_file_threshold() -> usize {
    50
}

fn default_model() -> String {
    "all-MiniLM-L6-v2".to_string()
}

fn default_batch_size() -> usize {
    32
}

fn default_search_limit() -> usize {
    10
}

fn default_min_score() -> f32 {
    0.3
}

fn default_search_mode() -> String {
    "hybrid".to_string()
}

fn default_fts_weight() -> f32 {
    0.5
}

fn default_overlap_threshold() -> f32 {
    0.5
}

fn default_context_lines() -> usize {
    3
}

fn default_recency_weight() -> f32 {
    0.1
}

fn default_max_workers() -> usize {
    std::cmp::min(8, num_cpus::get())
}

fn default_true() -> bool {
    true
}

fn default_false() -> bool {
    false
}

// Implementations

impl Default for IndexerConfig {
    fn default() -> Self {
        Self {
            exclude: default_exclude(),
            include: Vec::new(),
            max_file_size: default_max_file_size(),
            max_chunk_size: default_max_chunk_size(),
            chunk_overlap: default_chunk_overlap(),
            small_file_threshold: default_small_file_threshold(),
        }
    }
}

impl Default for EmbeddingsConfig {
    fn default() -> Self {
        Self {
            model: default_model(),
            batch_size: default_batch_size(),
        }
    }
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            default_limit: default_search_limit(),
            min_score: default_min_score(),
            mode: default_search_mode(),
            fts_weight: default_fts_weight(),
            deduplicate: true,
            overlap_threshold: default_overlap_threshold(),
            expand_context: false,
            context_lines_before: default_context_lines(),
            context_lines_after: default_context_lines(),
            recency_weight: default_recency_weight(),
        }
    }
}

impl Default for GitConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            cleanup_deleted: true,
            nested_gitignore: true,
        }
    }
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self {
            max_workers: default_max_workers(),
            parallel_enabled: true,
            batch_embedding: true,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            indexer: IndexerConfig::default(),
            embeddings: EmbeddingsConfig::default(),
            search: SearchConfig::default(),
            git: GitConfig::default(),
            performance: PerformanceConfig::default(),
        }
    }
}

impl Config {
    /// Load configuration from TOML file
    pub fn from_file<P: AsRef<Path>>(path: P) -> CtxdResult<Self> {
        let content = std::fs::read_to_string(path.as_ref())
            .map_err(|e| CtxdError::Config(format!("Failed to read config file: {}", e)))?;

        let config: Config = toml::from_str(&content)
            .map_err(|e| CtxdError::Config(format!("Failed to parse TOML: {}", e)))?;

        Ok(config)
    }

    /// Try to load configuration from file, or return default on error
    pub fn from_file_or_default<P: AsRef<Path>>(path: P) -> Self {
        Self::from_file(path).unwrap_or_else(|e| {
            eprintln!("Warning: Failed to load config ({}), using defaults", e);
            Self::default()
        })
    }

    /// Get a value using a nested key path (for compatibility with Python API)
    pub fn get<T: Clone>(&self, _section: &str, _key: &str) -> Option<T>
    where
        T: 'static,
    {
        // This is a simplified version - in real use, we directly access fields
        // This method exists for API compatibility with Python
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_default_config() {
        let config = Config::default();

        assert_eq!(config.embeddings.model, "all-MiniLM-L6-v2");
        assert_eq!(config.embeddings.batch_size, 32);
        assert_eq!(config.indexer.max_file_size, 1048576);
        assert_eq!(config.indexer.max_chunk_size, 500);
        assert_eq!(config.search.default_limit, 10);
        assert!(config.git.enabled);
    }

    #[test]
    fn test_config_from_toml() {
        let temp = TempDir::new().unwrap();
        let config_path = temp.path().join("config.toml");

        let toml_content = r#"
[indexer]
max_file_size = 2097152
max_chunk_size = 1000

[embeddings]
model = "test-model"
batch_size = 64

[git]
enabled = false
"#;

        std::fs::write(&config_path, toml_content).unwrap();

        let config = Config::from_file(&config_path).unwrap();

        assert_eq!(config.indexer.max_file_size, 2097152);
        assert_eq!(config.indexer.max_chunk_size, 1000);
        assert_eq!(config.embeddings.model, "test-model");
        assert_eq!(config.embeddings.batch_size, 64);
        assert_eq!(config.git.enabled, false);
    }

    #[test]
    fn test_partial_config() {
        let temp = TempDir::new().unwrap();
        let config_path = temp.path().join("config.toml");

        // Only specify some values, others should use defaults
        let toml_content = r#"
[embeddings]
model = "custom-model"
"#;

        std::fs::write(&config_path, toml_content).unwrap();

        let config = Config::from_file(&config_path).unwrap();

        assert_eq!(config.embeddings.model, "custom-model");
        assert_eq!(config.embeddings.batch_size, 32); // Default
        assert_eq!(config.indexer.max_file_size, 1048576); // Default
    }

    #[test]
    fn test_from_file_or_default() {
        // Non-existent file should return defaults
        let config = Config::from_file_or_default("/nonexistent/config.toml");
        assert_eq!(config.embeddings.model, "all-MiniLM-L6-v2");
    }
}
