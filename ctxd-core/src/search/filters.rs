//! Search result filtering
//!
//! Provides filtering by file pattern, extension, directory, chunk type, and language.

use crate::models::CodeChunk;
use crate::search::SearchFilters;
use glob_match::glob_match;

/// Check if a path matches a glob pattern
///
/// # Arguments
/// * `path` - File path to check
/// * `pattern` - Glob pattern (e.g., "*.py", "src/**/*.js")
///
/// # Returns
/// * true if path matches pattern
pub fn matches_glob(path: &str, pattern: &str) -> bool {
    glob_match(pattern, path)
}

/// Check if a path has one of the specified extensions
///
/// # Arguments
/// * `path` - File path to check
/// * `extensions` - List of extensions (e.g., [".py", ".js"])
///
/// # Returns
/// * true if path has one of the extensions
pub fn matches_extension(path: &str, extensions: &[String]) -> bool {
    if extensions.is_empty() {
        return true; // No filter means accept all
    }

    extensions.iter().any(|ext| path.ends_with(ext))
}

/// Check if a path starts with one of the specified directories
///
/// # Arguments
/// * `path` - File path to check
/// * `directories` - List of directory prefixes (e.g., ["src/", "lib/"])
///
/// # Returns
/// * true if path starts with one of the directories
pub fn matches_directory(path: &str, directories: &[String]) -> bool {
    if directories.is_empty() {
        return true; // No filter means accept all
    }

    directories.iter().any(|dir| path.starts_with(dir))
}

/// Check if a chunk type is in the specified list
///
/// # Arguments
/// * `chunk_type` - Chunk type (e.g., "function", "class")
/// * `types` - List of chunk types to match
///
/// # Returns
/// * true if chunk type is in the list
pub fn matches_chunk_type(chunk_type: &str, types: &[String]) -> bool {
    if types.is_empty() {
        return true; // No filter means accept all
    }

    types.iter().any(|t| t == chunk_type)
}

/// Check if a language is in the specified list
///
/// # Arguments
/// * `language` - Programming language (e.g., "python", "javascript")
/// * `languages` - List of languages to match
///
/// # Returns
/// * true if language is in the list
pub fn matches_language(language: &str, languages: &[String]) -> bool {
    if languages.is_empty() {
        return true; // No filter means accept all
    }

    languages.iter().any(|lang| lang == language)
}

/// Check if a branch matches the filter
///
/// # Arguments
/// * `chunk_branch` - Branch name from chunk (optional)
/// * `filter_branch` - Branch to filter by (optional)
///
/// # Returns
/// * true if branch matches or no filter is specified
pub fn matches_branch(chunk_branch: &Option<String>, filter_branch: &Option<String>) -> bool {
    match filter_branch {
        None => true, // No filter means accept all
        Some(filter) => chunk_branch.as_ref().map(|b| b == filter).unwrap_or(false),
    }
}

/// Apply all filters to a list of chunks
///
/// # Arguments
/// * `chunks` - Code chunks to filter
/// * `filters` - Search filters to apply
///
/// # Returns
/// * Filtered list of chunks
pub fn apply_filters(chunks: &[CodeChunk], filters: &SearchFilters) -> Vec<CodeChunk> {
    chunks
        .iter()
        .filter(|chunk| {
            // File pattern filter
            if let Some(ref pattern) = filters.file_pattern {
                if !matches_glob(&chunk.path, pattern) {
                    return false;
                }
            }

            // Branch filter
            if !matches_branch(&chunk.branch, &filters.branch) {
                return false;
            }

            // Extension filter
            if !matches_extension(&chunk.path, &filters.extensions) {
                return false;
            }

            // Directory filter
            if !matches_directory(&chunk.path, &filters.directories) {
                return false;
            }

            // Chunk type filter
            if !matches_chunk_type(&chunk.chunk_type, &filters.chunk_types) {
                return false;
            }

            // Language filter
            if !matches_language(&chunk.language, &filters.languages) {
                return false;
            }

            true
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_matches_glob() {
        assert!(matches_glob("main.py", "*.py"));
        assert!(matches_glob("src/main.py", "src/*.py"));
        assert!(matches_glob("src/main.py", "**/*.py"));
        assert!(matches_glob("src/test/foo.py", "**/*.py"));
        assert!(!matches_glob("src/main.js", "*.py"));
    }

    #[test]
    fn test_matches_extension() {
        let extensions = vec![".py".to_string(), ".js".to_string()];
        assert!(matches_extension("test.py", &extensions));
        assert!(matches_extension("test.js", &extensions));
        assert!(!matches_extension("test.go", &extensions));
        // Empty filter accepts all
        assert!(matches_extension("test.go", &[]));
    }

    #[test]
    fn test_matches_directory() {
        let dirs = vec!["src/".to_string(), "lib/".to_string()];
        assert!(matches_directory("src/main.py", &dirs));
        assert!(matches_directory("lib/utils.py", &dirs));
        assert!(!matches_directory("tests/test.py", &dirs));
        // Empty filter accepts all
        assert!(matches_directory("tests/test.py", &[]));
    }

    #[test]
    fn test_matches_chunk_type() {
        let types = vec!["function".to_string(), "class".to_string()];
        assert!(matches_chunk_type("function", &types));
        assert!(matches_chunk_type("class", &types));
        assert!(!matches_chunk_type("block", &types));
        // Empty filter accepts all
        assert!(matches_chunk_type("block", &[]));
    }

    #[test]
    fn test_matches_language() {
        let langs = vec!["python".to_string(), "javascript".to_string()];
        assert!(matches_language("python", &langs));
        assert!(matches_language("javascript", &langs));
        assert!(!matches_language("go", &langs));
        // Empty filter accepts all
        assert!(matches_language("go", &[]));
    }

    #[test]
    fn test_matches_branch() {
        assert!(matches_branch(&None, &None));
        assert!(matches_branch(&Some("main".to_string()), &None));
        assert!(matches_branch(
            &Some("main".to_string()),
            &Some("main".to_string())
        ));
        assert!(!matches_branch(
            &Some("feature".to_string()),
            &Some("main".to_string())
        ));
        assert!(!matches_branch(&None, &Some("main".to_string())));
    }

    #[test]
    fn test_apply_filters() {
        let chunks = vec![
            CodeChunk {
                vector: vec![],
                text: "test".to_string(),
                path: "src/main.py".to_string(),
                start_line: 1,
                end_line: 1,
                chunk_type: "function".to_string(),
                name: None,
                language: "python".to_string(),
                file_hash: "hash1".to_string(),
                indexed_at: 1234567890.0,
                branch: Some("main".to_string()),
            },
            CodeChunk {
                vector: vec![],
                text: "test".to_string(),
                path: "lib/utils.js".to_string(),
                start_line: 1,
                end_line: 1,
                chunk_type: "class".to_string(),
                name: None,
                language: "javascript".to_string(),
                file_hash: "hash2".to_string(),
                indexed_at: 1234567890.0,
                branch: Some("feature".to_string()),
            },
        ];

        // Filter by extension
        let mut filters = SearchFilters::default();
        filters.extensions = vec![".py".to_string()];
        let filtered = apply_filters(&chunks, &filters);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].path, "src/main.py");

        // Filter by branch
        let mut filters = SearchFilters::default();
        filters.branch = Some("main".to_string());
        let filtered = apply_filters(&chunks, &filters);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].path, "src/main.py");

        // Filter by chunk type
        let mut filters = SearchFilters::default();
        filters.chunk_types = vec!["class".to_string()];
        let filtered = apply_filters(&chunks, &filters);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].path, "lib/utils.js");
    }
}
