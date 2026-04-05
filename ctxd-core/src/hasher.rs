//! Parallel file hashing using SHA256
//!
//! This module provides high-performance file hashing with parallel processing
//! using rayon. Expected speedup: 5-10x compared to serial Python implementation.

use anyhow::{Context, Result};
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

/// File hasher using SHA256 with parallel processing
pub struct FileHasher {
    chunk_size: usize,
}

impl FileHasher {
    /// Create a new file hasher
    ///
    /// # Arguments
    /// * `chunk_size` - Size of chunks to read from files (default: 4096 bytes)
    pub fn new(chunk_size: usize) -> Self {
        Self { chunk_size }
    }

    /// Create a file hasher with default settings
    pub fn default() -> Self {
        Self::new(4096)
    }

    /// Compute SHA256 hash of a single file
    ///
    /// # Arguments
    /// * `path` - Path to the file
    ///
    /// # Returns
    /// Hex-encoded SHA256 hash
    ///
    /// # Example
    /// ```no_run
    /// use ctxd_core::FileHasher;
    /// use std::path::Path;
    ///
    /// let hasher = FileHasher::default();
    /// let hash = hasher.hash_file(Path::new("README.md")).unwrap();
    /// println!("Hash: {}", hash);
    /// ```
    pub fn hash_file<P: AsRef<Path>>(&self, path: P) -> Result<String> {
        let file = File::open(path.as_ref())
            .context(format!("Failed to open file: {:?}", path.as_ref()))?;

        let mut reader = BufReader::new(file);
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; self.chunk_size];

        loop {
            let bytes_read = reader
                .read(&mut buffer)
                .context("Failed to read file chunk")?;

            if bytes_read == 0 {
                break;
            }

            hasher.update(&buffer[..bytes_read]);
        }

        let result = hasher.finalize();
        Ok(format!("{:x}", result))
    }

    /// Compute SHA256 hashes for multiple files in parallel
    ///
    /// # Arguments
    /// * `paths` - Slice of file paths
    ///
    /// # Returns
    /// Vector of (path, hash) tuples in the same order as input
    ///
    /// # Example
    /// ```no_run
    /// use ctxd_core::FileHasher;
    /// use std::path::PathBuf;
    ///
    /// let hasher = FileHasher::default();
    /// let paths = vec![
    ///     PathBuf::from("file1.txt"),
    ///     PathBuf::from("file2.txt"),
    /// ];
    /// let results = hasher.hash_files_parallel(&paths).unwrap();
    /// ```
    pub fn hash_files_parallel(&self, paths: &[PathBuf]) -> Result<Vec<(PathBuf, String)>> {
        let results: Vec<_> = paths
            .par_iter()
            .map(|path| {
                let hash = self.hash_file(path)?;
                Ok((path.clone(), hash))
            })
            .collect::<Result<Vec<_>>>()?;

        Ok(results)
    }

    /// Compute SHA256 hash of a byte slice
    ///
    /// # Arguments
    /// * `data` - Byte slice to hash
    ///
    /// # Returns
    /// Hex-encoded SHA256 hash
    pub fn hash_bytes(&self, data: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(data);
        let result = hasher.finalize();
        format!("{:x}", result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_hash_bytes() {
        let hasher = FileHasher::default();
        let data = b"Hello, World!";
        let hash = hasher.hash_bytes(data);

        // SHA256 of "Hello, World!" is a known value
        assert_eq!(
            hash,
            "dffd6021bb2bd5b0af676290809ec3a53191dd81c7f70a4b28688a362182986f"
        );
    }

    #[test]
    fn test_hash_file() -> Result<()> {
        let hasher = FileHasher::default();

        // Create a temporary file
        let mut temp_file = NamedTempFile::new()?;
        temp_file.write_all(b"Test content")?;
        temp_file.flush()?;

        let hash = hasher.hash_file(temp_file.path())?;

        // Verify we get a valid hex string
        assert_eq!(hash.len(), 64); // SHA256 produces 64 hex characters
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));

        Ok(())
    }

    #[test]
    fn test_hash_files_parallel() -> Result<()> {
        let hasher = FileHasher::default();

        // Create temporary files
        let mut temp1 = NamedTempFile::new()?;
        let mut temp2 = NamedTempFile::new()?;
        temp1.write_all(b"File 1")?;
        temp2.write_all(b"File 2")?;
        temp1.flush()?;
        temp2.flush()?;

        let paths = vec![
            temp1.path().to_path_buf(),
            temp2.path().to_path_buf(),
        ];

        let results = hasher.hash_files_parallel(&paths)?;

        assert_eq!(results.len(), 2);
        assert_eq!(results[0].0, paths[0]);
        assert_eq!(results[1].0, paths[1]);

        // Hashes should be different
        assert_ne!(results[0].1, results[1].1);

        Ok(())
    }
}
