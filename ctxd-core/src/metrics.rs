//! Performance metrics collection and export
//!
//! Provides utilities for collecting and exporting performance metrics
//! for indexing and search operations.

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::fs;
use std::time::{Duration, Instant};

/// Indexing operation metrics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexMetrics {
    /// Total number of files discovered
    pub total_files: usize,
    /// Number of files successfully processed
    pub files_processed: usize,
    /// Number of files skipped (unchanged)
    pub files_skipped: usize,
    /// Number of files that failed processing
    pub files_errored: usize,
    /// Total number of chunks created
    pub total_chunks: usize,
    /// Total size of processed files in bytes
    pub total_size_bytes: u64,
    /// Duration of indexing operation
    pub duration_seconds: f64,
    /// Branch name (if applicable)
    pub branch: Option<String>,
}

impl IndexMetrics {
    /// Create a new empty metrics object
    pub fn new() -> Self {
        Self {
            total_files: 0,
            files_processed: 0,
            files_skipped: 0,
            files_errored: 0,
            total_chunks: 0,
            total_size_bytes: 0,
            duration_seconds: 0.0,
            branch: None,
        }
    }

    /// Calculate files processed per second
    pub fn files_per_second(&self) -> f64 {
        if self.duration_seconds > 0.0 {
            self.files_processed as f64 / self.duration_seconds
        } else {
            0.0
        }
    }

    /// Calculate chunks processed per second
    pub fn chunks_per_second(&self) -> f64 {
        if self.duration_seconds > 0.0 {
            self.total_chunks as f64 / self.duration_seconds
        } else {
            0.0
        }
    }

    /// Calculate bytes processed per second
    pub fn bytes_per_second(&self) -> f64 {
        if self.duration_seconds > 0.0 {
            self.total_size_bytes as f64 / self.duration_seconds
        } else {
            0.0
        }
    }

    /// Save metrics to a JSON file
    ///
    /// # Arguments
    /// * `path` - Path to save the metrics file
    ///
    /// # Errors
    /// Returns an error if the file cannot be written
    pub fn save<P: AsRef<Path>>(&self, path: P) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        Ok(())
    }

    /// Load metrics from a JSON file
    ///
    /// # Arguments
    /// * `path` - Path to load the metrics file from
    ///
    /// # Errors
    /// Returns an error if the file cannot be read or parsed
    pub fn load<P: AsRef<Path>>(path: P) -> std::io::Result<Self> {
        let json = fs::read_to_string(path)?;
        let metrics = serde_json::from_str(&json)?;
        Ok(metrics)
    }

    /// Print metrics to stdout in human-readable format
    pub fn print(&self) {
        println!("Indexing Metrics:");
        println!("  Files: {}/{} processed ({} skipped, {} errors)",
            self.files_processed, self.total_files, self.files_skipped, self.files_errored);
        println!("  Chunks: {}", self.total_chunks);
        println!("  Size: {:.2} MB", self.total_size_bytes as f64 / 1_048_576.0);
        println!("  Duration: {:.2}s", self.duration_seconds);
        println!("  Throughput:");
        println!("    {:.1} files/sec", self.files_per_second());
        println!("    {:.1} chunks/sec", self.chunks_per_second());
        println!("    {:.2} MB/sec", self.bytes_per_second() / 1_048_576.0);
        if let Some(ref branch) = self.branch {
            println!("  Branch: {}", branch);
        }
    }
}

impl Default for IndexMetrics {
    fn default() -> Self {
        Self::new()
    }
}

/// Search operation metrics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchMetrics {
    /// Query text
    pub query: String,
    /// Number of results returned
    pub results_count: usize,
    /// Search duration in milliseconds
    pub duration_ms: f64,
    /// Search mode used (vector, fts, hybrid)
    pub mode: String,
    /// Whether the result came from cache
    pub cache_hit: bool,
}

impl SearchMetrics {
    /// Create a new search metrics object
    pub fn new(query: String, results_count: usize, duration: Duration, mode: String, cache_hit: bool) -> Self {
        Self {
            query,
            results_count,
            duration_ms: duration.as_secs_f64() * 1000.0,
            mode,
            cache_hit,
        }
    }

    /// Print metrics to stdout
    pub fn print(&self) {
        println!("Search Metrics:");
        println!("  Query: \"{}\"", self.query);
        println!("  Results: {}", self.results_count);
        println!("  Duration: {:.2}ms", self.duration_ms);
        println!("  Mode: {}", self.mode);
        println!("  Cache: {}", if self.cache_hit { "HIT" } else { "MISS" });
    }

    /// Save metrics to a JSON file
    pub fn save<P: AsRef<Path>>(&self, path: P) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        Ok(())
    }
}

/// Timer for measuring operation durations
pub struct MetricTimer {
    start: Instant,
}

impl MetricTimer {
    /// Start a new timer
    pub fn start() -> Self {
        Self {
            start: Instant::now(),
        }
    }

    /// Get elapsed duration
    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    /// Get elapsed duration in seconds
    pub fn elapsed_secs(&self) -> f64 {
        self.elapsed().as_secs_f64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_index_metrics_calculations() {
        let metrics = IndexMetrics {
            total_files: 100,
            files_processed: 90,
            files_skipped: 8,
            files_errored: 2,
            total_chunks: 450,
            total_size_bytes: 5_000_000,
            duration_seconds: 10.0,
            branch: Some("main".to_string()),
        };

        assert_eq!(metrics.files_per_second(), 9.0);
        assert_eq!(metrics.chunks_per_second(), 45.0);
        assert_eq!(metrics.bytes_per_second(), 500_000.0);
    }

    #[test]
    fn test_index_metrics_zero_duration() {
        let metrics = IndexMetrics {
            total_files: 100,
            files_processed: 90,
            files_skipped: 10,
            files_errored: 0,
            total_chunks: 450,
            total_size_bytes: 5_000_000,
            duration_seconds: 0.0,
            branch: None,
        };

        assert_eq!(metrics.files_per_second(), 0.0);
        assert_eq!(metrics.chunks_per_second(), 0.0);
        assert_eq!(metrics.bytes_per_second(), 0.0);
    }

    #[test]
    fn test_index_metrics_save_load() {
        let temp_dir = TempDir::new().unwrap();
        let metrics_path = temp_dir.path().join("metrics.json");

        let metrics = IndexMetrics {
            total_files: 100,
            files_processed: 90,
            files_skipped: 10,
            files_errored: 0,
            total_chunks: 450,
            total_size_bytes: 5_000_000,
            duration_seconds: 10.5,
            branch: Some("main".to_string()),
        };

        // Save
        metrics.save(&metrics_path).unwrap();
        assert!(metrics_path.exists());

        // Load
        let loaded = IndexMetrics::load(&metrics_path).unwrap();
        assert_eq!(loaded.total_files, 100);
        assert_eq!(loaded.files_processed, 90);
        assert_eq!(loaded.total_chunks, 450);
        assert_eq!(loaded.duration_seconds, 10.5);
        assert_eq!(loaded.branch, Some("main".to_string()));
    }

    #[test]
    fn test_search_metrics() {
        let duration = Duration::from_millis(150);
        let metrics = SearchMetrics::new(
            "test query".to_string(),
            5,
            duration,
            "hybrid".to_string(),
            false,
        );

        assert_eq!(metrics.query, "test query");
        assert_eq!(metrics.results_count, 5);
        assert!((metrics.duration_ms - 150.0).abs() < 0.1);
        assert_eq!(metrics.mode, "hybrid");
        assert!(!metrics.cache_hit);
    }

    #[test]
    fn test_metric_timer() {
        let timer = MetricTimer::start();
        std::thread::sleep(Duration::from_millis(10));

        let elapsed = timer.elapsed();
        assert!(elapsed >= Duration::from_millis(10));
        assert!(elapsed < Duration::from_millis(100)); // Should be much less than 100ms
    }

    #[test]
    fn test_default_metrics() {
        let metrics = IndexMetrics::default();
        assert_eq!(metrics.total_files, 0);
        assert_eq!(metrics.files_processed, 0);
        assert_eq!(metrics.total_chunks, 0);
    }
}
