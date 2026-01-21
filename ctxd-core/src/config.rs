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

    #[serde(default)]
    pub resilience: ResilienceConfig,

    #[serde(default)]
    pub metrics: MetricsConfig,

    #[serde(default)]
    pub logging: LoggingConfig,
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

    #[serde(default = "default_true")]
    pub query_cache_enabled: bool,

    #[serde(default = "default_cache_size")]
    pub query_cache_size: usize,
}

/// Resilience configuration (Phase 6)
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ResilienceConfig {
    #[serde(default = "default_max_retries")]
    pub max_retries: usize,

    #[serde(default = "default_retry_delay_ms")]
    pub retry_delay_ms: u64,

    #[serde(default = "default_retry_backoff")]
    pub retry_backoff: f32,

    #[serde(default = "default_true")]
    pub fallback_chunker_enabled: bool,
}

/// Metrics configuration (Phase 6)
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MetricsConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,

    #[serde(default = "default_metrics_path")]
    pub output_file: String,
}

/// Logging configuration (Phase 6)
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LoggingConfig {
    #[serde(default = "default_log_level")]
    pub level: String,

    #[serde(default = "default_true")]
    pub enabled: bool,

    #[serde(default = "default_false")]
    pub json_format: bool,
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

fn default_cache_size() -> usize {
    100
}

fn default_max_retries() -> usize {
    3
}

fn default_retry_delay_ms() -> u64 {
    500
}

fn default_retry_backoff() -> f32 {
    2.0
}

fn default_metrics_path() -> String {
    ".ctxd/metrics.json".to_string()
}

fn default_log_level() -> String {
    "INFO".to_string()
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
            query_cache_enabled: true,
            query_cache_size: default_cache_size(),
        }
    }
}

impl Default for ResilienceConfig {
    fn default() -> Self {
        Self {
            max_retries: default_max_retries(),
            retry_delay_ms: default_retry_delay_ms(),
            retry_backoff: default_retry_backoff(),
            fallback_chunker_enabled: true,
        }
    }
}

impl Default for MetricsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            output_file: default_metrics_path(),
        }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: default_log_level(),
            enabled: true,
            json_format: false,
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
            resilience: ResilienceConfig::default(),
            metrics: MetricsConfig::default(),
            logging: LoggingConfig::default(),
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
    use std::fs;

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

    #[test]
    fn test_config_defaults() {
        let config = Config::default();

        // Indexer defaults
        assert_eq!(config.indexer.max_file_size, 1048576);
        assert_eq!(config.indexer.max_chunk_size, 500);
        assert_eq!(config.indexer.chunk_overlap, 50);
        assert!(!config.indexer.exclude.is_empty());

        // Embeddings defaults
        assert_eq!(config.embeddings.model, "all-MiniLM-L6-v2");
        assert_eq!(config.embeddings.batch_size, 32);

        // Search defaults
        assert_eq!(config.search.default_limit, 10);
        assert_eq!(config.search.min_score, 0.3);
        assert_eq!(config.search.mode, "hybrid");
        assert_eq!(config.search.fts_weight, 0.5);
        assert!(config.search.deduplicate);

        // Git defaults
        assert!(config.git.enabled);
        assert!(config.git.cleanup_deleted);

        // Performance defaults
        assert!(config.performance.parallel_enabled);
        assert!(config.performance.batch_embedding);
    }

    #[test]
    fn test_indexer_config_exclude_patterns() {
        let config = IndexerConfig::default();

        // Verify common exclusions are present
        assert!(config.exclude.contains(&"node_modules".to_string()));
        assert!(config.exclude.contains(&".git".to_string()));
        assert!(config.exclude.contains(&"__pycache__".to_string()));
        assert!(config.exclude.contains(&"*.pyc".to_string()));
    }

    #[test]
    fn test_search_config_modes() {
        let config = SearchConfig::default();

        assert_eq!(config.mode, "hybrid");
        assert_eq!(config.fts_weight, 0.5);

        // Test that weights are reasonable
        assert!(config.fts_weight >= 0.0);
        assert!(config.fts_weight <= 1.0);
        assert!(config.min_score >= 0.0);
        assert!(config.min_score <= 1.0);
    }

    #[test]
    fn test_performance_config_workers() {
        let config = PerformanceConfig::default();

        // Should be at least 1 worker
        assert!(config.max_workers >= 1);
        assert!(config.parallel_enabled);
        assert!(config.query_cache_enabled);
        assert!(config.query_cache_size > 0);
    }

    #[test]
    fn test_resilience_config() {
        let config = ResilienceConfig::default();

        assert_eq!(config.max_retries, 3);
        assert_eq!(config.retry_delay_ms, 500);
        assert_eq!(config.retry_backoff, 2.0);
        assert!(config.fallback_chunker_enabled);
    }

    #[test]
    fn test_metrics_config() {
        let config = MetricsConfig::default();

        assert!(config.enabled);
        assert!(!config.output_file.is_empty());
    }

    #[test]
    fn test_logging_config() {
        let config = LoggingConfig::default();

        assert!(config.enabled);
        assert_eq!(config.level, "INFO");
        assert!(!config.json_format);
    }

    #[test]
    fn test_config_from_invalid_toml() {
        let invalid_toml = "this is not valid { toml";
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("invalid.toml");
        fs::write(&config_path, invalid_toml).unwrap();

        let result = Config::from_file(&config_path);
        assert!(result.is_err());
    }
}
