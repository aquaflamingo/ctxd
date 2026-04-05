//! Git utilities for branch detection and repository management
//!
//! Provides lightweight git operations without requiring libgit2 dependency.

use std::path::Path;
use std::process::Command;
use crate::error::{CtxdError, CtxdResult};

/// Get the current git branch for a given path
///
/// # Arguments
/// * `path` - Path to check (can be anywhere inside a git repository)
///
/// # Returns
/// * `Ok(Some(String))` - Branch name if in a git repository
/// * `Ok(None)` - If not in a git repository
/// * `Err(CtxdError)` - If git command fails unexpectedly
///
/// # Examples
/// ```no_run
/// use std::path::Path;
/// use ctxd_core::git::get_current_branch;
///
/// match get_current_branch(Path::new(".")) {
///     Ok(Some(branch)) => println!("On branch: {}", branch),
///     Ok(None) => println!("Not a git repository"),
///     Err(e) => eprintln!("Error: {}", e),
/// }
/// ```
pub fn get_current_branch<P: AsRef<Path>>(path: P) -> CtxdResult<Option<String>> {
    let path = path.as_ref();

    // Run git rev-parse to get current branch
    let output = Command::new("git")
        .args(&["-C", path.to_str().ok_or_else(|| {
            CtxdError::Git("Invalid path encoding".to_string())
        })?])
        .args(&["rev-parse", "--abbrev-ref", "HEAD"])
        .output();

    match output {
        Ok(result) => {
            if result.status.success() {
                let branch = String::from_utf8_lossy(&result.stdout)
                    .trim()
                    .to_string();

                // Handle detached HEAD state
                if branch == "HEAD" {
                    Ok(None)
                } else {
                    Ok(Some(branch))
                }
            } else {
                // git command failed - likely not a git repository
                Ok(None)
            }
        }
        Err(_) => {
            // git command not found or execution failed
            Ok(None)
        }
    }
}

/// Check if a path is inside a git repository
///
/// # Arguments
/// * `path` - Path to check
///
/// # Returns
/// * `true` if path is in a git repository
/// * `false` otherwise
pub fn is_git_repo<P: AsRef<Path>>(path: P) -> bool {
    let path = path.as_ref();

    let output = Command::new("git")
        .args(&["-C", path.to_str().unwrap_or(".")])
        .args(&["rev-parse", "--git-dir"])
        .output();

    matches!(output, Ok(result) if result.status.success())
}

/// Get the root directory of the git repository containing the given path
///
/// # Arguments
/// * `path` - Path inside a git repository
///
/// # Returns
/// * `Ok(Some(PathBuf))` - Root directory of the git repository
/// * `Ok(None)` - If not in a git repository
/// * `Err(CtxdError)` - If git command fails unexpectedly
pub fn get_repo_root<P: AsRef<Path>>(path: P) -> CtxdResult<Option<std::path::PathBuf>> {
    let path = path.as_ref();

    let output = Command::new("git")
        .args(&["-C", path.to_str().ok_or_else(|| {
            CtxdError::Git("Invalid path encoding".to_string())
        })?])
        .args(&["rev-parse", "--show-toplevel"])
        .output();

    match output {
        Ok(result) => {
            if result.status.success() {
                let root = String::from_utf8_lossy(&result.stdout)
                    .trim()
                    .to_string();
                Ok(Some(std::path::PathBuf::from(root)))
            } else {
                Ok(None)
            }
        }
        Err(_) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs;

    #[test]
    fn test_is_git_repo() {
        // Current directory should be a git repo (ctxd-core is in git)
        assert!(is_git_repo("."));

        // A temp directory is not a git repo
        let temp = TempDir::new().unwrap();
        assert!(!is_git_repo(temp.path()));
    }

    #[test]
    fn test_get_current_branch() {
        // Should successfully get branch for current repo
        let branch = get_current_branch(".").unwrap();
        assert!(branch.is_some());

        // Temp directory should return None
        let temp = TempDir::new().unwrap();
        let branch = get_current_branch(temp.path()).unwrap();
        assert!(branch.is_none());
    }

    #[test]
    fn test_get_repo_root() {
        // Should get repo root for current directory
        let root = get_repo_root(".").unwrap();
        assert!(root.is_some());

        if let Some(root_path) = root {
            // Root should exist and be a directory
            assert!(root_path.exists());
            assert!(root_path.is_dir());
            // Root should contain a .git directory
            assert!(root_path.join(".git").exists());
        }

        // Temp directory should return None
        let temp = TempDir::new().unwrap();
        let root = get_repo_root(temp.path()).unwrap();
        assert!(root.is_none());
    }

    #[test]
    fn test_non_git_repo() {
        let temp = TempDir::new().unwrap();

        // Create a file in the temp directory
        let file_path = temp.path().join("test.txt");
        fs::write(&file_path, "test").unwrap();

        // All git operations should return None for non-git path
        assert!(!is_git_repo(temp.path()));
        assert_eq!(get_current_branch(temp.path()).unwrap(), None);
        assert_eq!(get_repo_root(temp.path()).unwrap(), None);
    }
}
