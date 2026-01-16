//! Main indexing pipeline orchestration
//!
//! Coordinates file discovery, processing, and storage for the indexing operation.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::collections::HashSet;

use rayon::prelude::*;

use crate::config::Config;
use crate::embeddings::EmbeddingModel;
use crate::storage::VectorStorage;
use crate::models::IndexStats;
use crate::error::CtxdResult;
use crate::git;

use super::discovery::FileDiscovery;
use super::processor::{FileProcessor, FileProcessingResult};
use super::progress::ProgressReporter;

/// Main indexing pipeline
///
/// Orchestrates the entire indexing process from file discovery to storage.
pub struct IndexingPipeline {
    config: Arc<Config>,
    storage: Arc<Mutex<Box<dyn VectorStorage>>>,
    embeddings: Arc<Mutex<EmbeddingModel>>,
    progress_reporter: Option<Arc<ProgressReporter>>,
}

impl IndexingPipeline {
    /// Create a new indexing pipeline
    ///
    /// # Arguments
    /// * `config` - Configuration
    /// * `storage` - Storage backend (thread-safe)
    /// * `embeddings` - Embedding model (thread-safe)
    pub fn new(
        config: Config,
        storage: Box<dyn VectorStorage>,
        embeddings: EmbeddingModel,
    ) -> Self {
        Self {
            config: Arc::new(config),
            storage: Arc::new(Mutex::new(storage)),
            embeddings: Arc::new(Mutex::new(embeddings)),
            progress_reporter: None,
        }
    }

    /// Set a progress reporter for callbacks
    pub fn set_progress_reporter(&mut self, reporter: ProgressReporter) {
        self.progress_reporter = Some(Arc::new(reporter));
    }

    /// Index a path (file or directory)
    ///
    /// # Arguments
    /// * `path` - Root path to index
    /// * `force` - Force reindexing even if files haven't changed
    /// * `branch` - Git branch name (auto-detected if None)
    ///
    /// # Returns
    /// * `IndexStats` with indexing results
    pub fn index_path<P: AsRef<Path>>(
        &mut self,
        path: P,
        force: bool,
        branch: Option<String>,
    ) -> CtxdResult<IndexStats> {
        let path = path.as_ref();

        // Step 1: Detect git branch if not provided
        let branch_name = branch.or_else(|| {
            git::get_current_branch(path).ok().flatten()
        });

        // Step 2: Discover files
        let discovery = FileDiscovery::new((*self.config).clone());
        let files = discovery.discover_files(path)?;

        if files.is_empty() {
            // Return empty stats
            return Ok(IndexStats::default());
        }

        // Step 3: Ensure storage is initialized
        {
            let mut storage = self.storage.lock().unwrap();
            storage.ensure_initialized()?;
        }

        // Step 4: Process files (parallel or serial based on config)
        let root_path = path.to_path_buf();
        let (indexed_count, skipped_count, failed_count) = if self.config.performance.parallel_enabled {
            self.index_files_parallel(&files, &root_path, branch_name.clone(), force)?
        } else {
            self.index_files_serial(&files, &root_path, branch_name.clone(), force)?
        };

        // Step 5: Cleanup deleted files (if git cleanup is enabled)
        let deleted_count = if self.config.git.cleanup_deleted {
            self.cleanup_deleted_files(&files, branch_name.as_deref())?
        } else {
            0
        };

        // Step 6: Collect and return stats
        let storage = self.storage.lock().unwrap();
        let stats = storage.get_stats()?;

        // Add processing info to stats
        eprintln!(
            "Indexing complete: {} indexed, {} skipped, {} failed, {} deleted",
            indexed_count, skipped_count, failed_count, deleted_count
        );

        Ok(stats)
    }

    /// Index files in parallel using rayon
    fn index_files_parallel(
        &self,
        files: &[PathBuf],
        root_path: &PathBuf,
        branch: Option<String>,
        force: bool,
    ) -> CtxdResult<(usize, usize, usize)> {
        let indexed = Arc::new(Mutex::new(0usize));
        let skipped = Arc::new(Mutex::new(0usize));
        let failed = Arc::new(Mutex::new(0usize));

        let processor = FileProcessor::new(
            Arc::clone(&self.config),
            Arc::clone(&self.embeddings),
        );

        files.par_iter().for_each(|file_path| {
            // Process the file (storage access must be synchronized)
            let result = {
                let mut storage = self.storage.lock().unwrap();
                processor.process_file(
                    file_path,
                    root_path,
                    storage.as_mut(),
                    branch.clone(),
                    force,
                )
            };

            // Update counters based on result
            match result {
                FileProcessingResult::Indexed { chunks_count: _ } => {
                    *indexed.lock().unwrap() += 1;
                }
                FileProcessingResult::Skipped { reason: _ } => {
                    *skipped.lock().unwrap() += 1;
                }
                FileProcessingResult::Failed { error } => {
                    eprintln!("Failed to process {}: {}", file_path.display(), error);
                    *failed.lock().unwrap() += 1;
                }
            }

            // Report progress
            if let Some(ref reporter) = self.progress_reporter {
                reporter.update(file_path.display().to_string());
            }
        });

        let indexed_count = *indexed.lock().unwrap();
        let skipped_count = *skipped.lock().unwrap();
        let failed_count = *failed.lock().unwrap();

        Ok((indexed_count, skipped_count, failed_count))
    }

    /// Index files serially (one at a time)
    fn index_files_serial(
        &self,
        files: &[PathBuf],
        root_path: &PathBuf,
        branch: Option<String>,
        force: bool,
    ) -> CtxdResult<(usize, usize, usize)> {
        let mut indexed_count = 0;
        let mut skipped_count = 0;
        let mut failed_count = 0;

        let processor = FileProcessor::new(
            Arc::clone(&self.config),
            Arc::clone(&self.embeddings),
        );

        for file_path in files {
            let result = {
                let mut storage = self.storage.lock().unwrap();
                processor.process_file(
                    file_path,
                    root_path,
                    storage.as_mut(),
                    branch.clone(),
                    force,
                )
            };

            match result {
                FileProcessingResult::Indexed { chunks_count: _ } => {
                    indexed_count += 1;
                }
                FileProcessingResult::Skipped { reason: _ } => {
                    skipped_count += 1;
                }
                FileProcessingResult::Failed { error } => {
                    eprintln!("Failed to process {}: {}", file_path.display(), error);
                    failed_count += 1;
                }
            }

            // Report progress
            if let Some(ref reporter) = self.progress_reporter {
                reporter.update(file_path.display().to_string());
            }
        }

        Ok((indexed_count, skipped_count, failed_count))
    }

    /// Cleanup chunks for deleted files
    ///
    /// Compares indexed files with discovered files and removes chunks
    /// for files that no longer exist.
    fn cleanup_deleted_files(
        &self,
        discovered_files: &[PathBuf],
        branch: Option<&str>,
    ) -> CtxdResult<usize> {
        let mut storage = self.storage.lock().unwrap();

        // Get list of indexed files
        let indexed_files = if let Some(branch_name) = branch {
            storage.get_indexed_files_by_branch(branch_name)?
        } else {
            storage.get_indexed_files()?
        };

        // Convert discovered files to set of relative paths
        let discovered_set: HashSet<String> = discovered_files
            .iter()
            .filter_map(|p| p.to_str())
            .map(|s| s.to_string())
            .collect();

        // Find files that are indexed but no longer exist
        let mut deleted_count = 0;
        for indexed_file in indexed_files {
            if !discovered_set.contains(&indexed_file) {
                // File was deleted, remove its chunks
                let count = storage.delete_by_path(&indexed_file)?;
                if count > 0 {
                    deleted_count += count;
                    eprintln!("Removed {} chunks for deleted file: {}", count, indexed_file);
                }
            }
        }

        Ok(deleted_count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs;
    use crate::storage::lancedb::LanceDbStorage;

    #[test]
    fn test_pipeline_basic() {
        let temp = TempDir::new().unwrap();
        let db_temp = TempDir::new().unwrap();

        // Create test files
        fs::write(temp.path().join("test1.py"), "def hello():\n    pass\n").unwrap();
        fs::write(temp.path().join("test2.py"), "def world():\n    pass\n").unwrap();

        // Skip test if model not available
        let model_path = std::env::var("MODEL_PATH")
            .unwrap_or_else(|_| "models/all-MiniLM-L6-v2.onnx".to_string());

        if !Path::new(&model_path).exists() {
            eprintln!("Skipping test - model not found");
            return;
        }

        let embeddings = match EmbeddingModel::new(&model_path) {
            Ok(e) => e,
            Err(_) => {
                eprintln!("Skipping test - failed to load model");
                return;
            }
        };

        let config = Config::default();
        let storage = Box::new(LanceDbStorage::new(db_temp.path(), "test_chunks").unwrap());

        let mut pipeline = IndexingPipeline::new(config, storage, embeddings);

        let stats = pipeline.index_path(temp.path(), false, None).unwrap();

        assert!(stats.total_chunks > 0);
        assert!(stats.total_files > 0);
    }

    #[test]
    fn test_pipeline_empty_directory() {
        let temp = TempDir::new().unwrap();
        let db_temp = TempDir::new().unwrap();

        let model_path = std::env::var("MODEL_PATH")
            .unwrap_or_else(|_| "models/all-MiniLM-L6-v2.onnx".to_string());

        if !Path::new(&model_path).exists() {
            eprintln!("Skipping test - model not found");
            return;
        }

        let embeddings = match EmbeddingModel::new(&model_path) {
            Ok(e) => e,
            Err(_) => {
                eprintln!("Skipping test - failed to load model");
                return;
            }
        };

        let config = Config::default();
        let storage = Box::new(LanceDbStorage::new(db_temp.path(), "test_chunks").unwrap());

        let mut pipeline = IndexingPipeline::new(config, storage, embeddings);

        let stats = pipeline.index_path(temp.path(), false, None).unwrap();

        assert_eq!(stats.total_chunks, 0);
        assert_eq!(stats.total_files, 0);
    }
}
