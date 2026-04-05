//! File discovery with gitignore and pattern matching support
//!
//! Discovers files to index using gitignore rules and configuration patterns.

use std::path::{Path, PathBuf};
use std::fs;
use std::io::Read;
use ignore::WalkBuilder;
use glob_match::glob_match;

use crate::config::Config;
use crate::error::{CtxdError, CtxdResult};

/// File discovery engine
///
/// Discovers files to index based on gitignore rules and configuration patterns.
pub struct FileDiscovery {
    config: Config,
}

impl FileDiscovery {
    /// Create a new file discovery instance
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    /// Discover all files to index in the given root path
    ///
    /// # Arguments
    /// * `root_path` - Root directory to search
    ///
    /// # Returns
    /// * Vector of file paths to index
    ///
    /// # Behavior
    /// - Respects .gitignore files if git integration is enabled
    /// - Applies exclude patterns from configuration
    /// - Applies include patterns from configuration (if any)
    /// - Validates file size and content type
    pub fn discover_files<P: AsRef<Path>>(&self, root_path: P) -> CtxdResult<Vec<PathBuf>> {
        let root_path = root_path.as_ref();

        if !root_path.exists() {
            return Err(CtxdError::Indexing(format!(
                "Path does not exist: {}",
                root_path.display()
            )));
        }

        if !root_path.is_dir() {
            return Err(CtxdError::Indexing(format!(
                "Path is not a directory: {}",
                root_path.display()
            )));
        }

        let mut files = Vec::new();

        // Build walker with gitignore support
        let walker = WalkBuilder::new(root_path)
            .git_ignore(self.config.git.nested_gitignore)
            .git_global(self.config.git.enabled)
            .git_exclude(self.config.git.enabled)
            .hidden(false) // Don't skip hidden files by default
            .build();

        for entry in walker {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    eprintln!("Warning: Failed to read entry: {}", e);
                    continue;
                }
            };

            // Skip directories
            if entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false) {
                continue;
            }

            let path = entry.path();

            // Apply include/exclude pattern matching
            if !self.should_discover_file(path, root_path)? {
                continue;
            }

            // Validate file for indexing
            if self.should_index_file(path)? {
                files.push(path.to_path_buf());
            }
        }

        Ok(files)
    }

    /// Check if a file should be discovered based on include/exclude patterns
    ///
    /// # Logic
    /// 1. If exclude patterns match, skip the file
    /// 2. If include patterns are specified and don't match, skip the file
    /// 3. Otherwise, discover the file
    fn should_discover_file(&self, path: &Path, root_path: &Path) -> CtxdResult<bool> {
        // Get relative path for pattern matching
        let rel_path = path.strip_prefix(root_path)
            .map_err(|e| CtxdError::Indexing(format!("Path prefix error: {}", e)))?;

        let path_str = rel_path.to_str().ok_or_else(|| {
            CtxdError::Indexing("Invalid UTF-8 in path".to_string())
        })?;

        // Check exclude patterns
        for pattern in &self.config.indexer.exclude {
            if glob_match(pattern, path_str) {
                return Ok(false);
            }

            // Also check if any parent directory matches the exclude pattern
            if let Some(parent) = rel_path.parent() {
                let parent_str = parent.to_str().unwrap_or("");
                if glob_match(pattern, parent_str) {
                    return Ok(false);
                }
            }

            // Check filename alone (for patterns like "*.min.js")
            if let Some(filename) = path.file_name() {
                if let Some(filename_str) = filename.to_str() {
                    if glob_match(pattern, filename_str) {
                        return Ok(false);
                    }
                }
            }
        }

        // Check include patterns (if specified)
        if !self.config.indexer.include.is_empty() {
            let mut matches_include = false;

            for pattern in &self.config.indexer.include {
                if glob_match(pattern, path_str) {
                    matches_include = true;
                    break;
                }

                // Also check filename alone
                if let Some(filename) = path.file_name() {
                    if let Some(filename_str) = filename.to_str() {
                        if glob_match(pattern, filename_str) {
                            matches_include = true;
                            break;
                        }
                    }
                }
            }

            if !matches_include {
                return Ok(false);
            }
        }

        Ok(true)
    }

    /// Validate if a file should be indexed
    ///
    /// # Checks
    /// - File size within limits
    /// - File appears to be text (not binary)
    pub fn should_index_file(&self, path: &Path) -> CtxdResult<bool> {
        // Check file size
        let metadata = fs::metadata(path)
            .map_err(|e| CtxdError::Io(e))?;

        let file_size = metadata.len() as usize;

        if file_size > self.config.indexer.max_file_size {
            return Ok(false);
        }

        if file_size == 0 {
            return Ok(false);
        }

        // Check if file is text
        if !is_text_file(path)? {
            return Ok(false);
        }

        Ok(true)
    }
}

/// Heuristic to determine if a file is text-based
///
/// Reads the first 1KB and checks for null bytes, which are common in binary files.
///
/// # Arguments
/// * `path` - File path to check
///
/// # Returns
/// * `true` if file appears to be text
/// * `false` if file appears to be binary
pub fn is_text_file<P: AsRef<Path>>(path: P) -> CtxdResult<bool> {
    let path = path.as_ref();

    let mut file = fs::File::open(path)
        .map_err(|e| CtxdError::Io(e))?;

    let mut buffer = vec![0u8; 1024];
    let bytes_read = file.read(&mut buffer)
        .map_err(|e| CtxdError::Io(e))?;

    // Check for null bytes (common in binary files)
    let has_null_bytes = buffer[..bytes_read].contains(&0);

    Ok(!has_null_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs;

    fn create_test_config() -> Config {
        Config::default()
    }

    #[test]
    fn test_discover_files_basic() {
        let temp = TempDir::new().unwrap();

        // Create test files
        fs::write(temp.path().join("file1.txt"), "test").unwrap();
        fs::write(temp.path().join("file2.py"), "print('hello')").unwrap();
        fs::create_dir(temp.path().join("subdir")).unwrap();
        fs::write(temp.path().join("subdir/file3.js"), "console.log()").unwrap();

        let config = create_test_config();
        let discovery = FileDiscovery::new(config);

        let files = discovery.discover_files(temp.path()).unwrap();

        assert_eq!(files.len(), 3);
        assert!(files.iter().any(|p| p.ends_with("file1.txt")));
        assert!(files.iter().any(|p| p.ends_with("file2.py")));
        assert!(files.iter().any(|p| p.ends_with("file3.js")));
    }

    #[test]
    fn test_exclude_patterns() {
        let temp = TempDir::new().unwrap();

        // Create test files
        fs::write(temp.path().join("file.txt"), "test").unwrap();
        fs::write(temp.path().join("file.min.js"), "minified").unwrap();
        fs::create_dir(temp.path().join("node_modules")).unwrap();
        fs::write(temp.path().join("node_modules/lib.js"), "library").unwrap();

        let mut config = create_test_config();
        config.indexer.exclude = vec![
            "*.min.js".to_string(),
            "node_modules".to_string(),
        ];

        let discovery = FileDiscovery::new(config);
        let files = discovery.discover_files(temp.path()).unwrap();

        // Should only find file.txt, excluding .min.js and node_modules
        assert_eq!(files.len(), 1);
        assert!(files[0].ends_with("file.txt"));
    }

    #[test]
    fn test_include_patterns() {
        let temp = TempDir::new().unwrap();

        // Create test files
        fs::write(temp.path().join("file1.py"), "python").unwrap();
        fs::write(temp.path().join("file2.js"), "javascript").unwrap();
        fs::write(temp.path().join("file3.txt"), "text").unwrap();

        let mut config = create_test_config();
        config.indexer.exclude.clear(); // Clear default excludes
        config.indexer.include = vec!["*.py".to_string(), "*.js".to_string()];

        let discovery = FileDiscovery::new(config);
        let files = discovery.discover_files(temp.path()).unwrap();

        // Should only find .py and .js files
        assert_eq!(files.len(), 2);
        assert!(files.iter().any(|p| p.ends_with("file1.py")));
        assert!(files.iter().any(|p| p.ends_with("file2.js")));
        assert!(!files.iter().any(|p| p.ends_with("file3.txt")));
    }

    #[test]
    fn test_file_size_limit() {
        let temp = TempDir::new().unwrap();

        // Create a small file
        fs::write(temp.path().join("small.txt"), "small").unwrap();

        // Create a large file
        let large_content = "x".repeat(2_000_000); // 2MB
        fs::write(temp.path().join("large.txt"), large_content).unwrap();

        let mut config = create_test_config();
        config.indexer.max_file_size = 1_048_576; // 1MB limit
        config.indexer.exclude.clear();

        let discovery = FileDiscovery::new(config);
        let files = discovery.discover_files(temp.path()).unwrap();

        // Should only find the small file
        assert_eq!(files.len(), 1);
        assert!(files[0].ends_with("small.txt"));
    }

    #[test]
    fn test_is_text_file() {
        let temp = TempDir::new().unwrap();

        // Create text file
        let text_file = temp.path().join("text.txt");
        fs::write(&text_file, "This is text content").unwrap();
        assert!(is_text_file(&text_file).unwrap());

        // Create binary file (with null bytes)
        let binary_file = temp.path().join("binary.bin");
        fs::write(&binary_file, &[0u8, 1u8, 2u8, 0u8, 255u8]).unwrap();
        assert!(!is_text_file(&binary_file).unwrap());

        // Create empty file
        let empty_file = temp.path().join("empty.txt");
        fs::write(&empty_file, "").unwrap();
        assert!(is_text_file(&empty_file).unwrap()); // Empty file considered text
    }

    #[test]
    fn test_nonexistent_path() {
        let config = create_test_config();
        let discovery = FileDiscovery::new(config);

        let result = discovery.discover_files("/nonexistent/path/that/does/not/exist");
        assert!(result.is_err());
    }

    #[test]
    fn test_file_not_directory() {
        let temp = TempDir::new().unwrap();
        let file_path = temp.path().join("file.txt");
        fs::write(&file_path, "test").unwrap();

        let config = create_test_config();
        let discovery = FileDiscovery::new(config);

        let result = discovery.discover_files(&file_path);
        assert!(result.is_err());
    }
}
