//! Search result enhancement
//!
//! Provides deduplication and context expansion for search results.

use std::collections::HashSet;
use crate::search::SearchResult;
use crate::error::CtxdResult;

/// Overlap threshold for deduplication (0.0-1.0)
const OVERLAP_THRESHOLD: f32 = 0.5;

/// Check if two chunks overlap significantly
///
/// # Arguments
/// * `chunk1` - First chunk (path, start_line, end_line)
/// * `chunk2` - Second chunk (path, start_line, end_line)
/// * `threshold` - Overlap threshold (0.0-1.0)
///
/// # Returns
/// * true if chunks overlap more than threshold
pub fn chunks_overlap(
    chunk1: (&str, usize, usize),
    chunk2: (&str, usize, usize),
    threshold: f32,
) -> bool {
    let (path1, start1, end1) = chunk1;
    let (path2, start2, end2) = chunk2;

    // Must be same file
    if path1 != path2 {
        return false;
    }

    // Calculate overlap
    let overlap_start = start1.max(start2);
    let overlap_end = end1.min(end2);

    if overlap_start > overlap_end {
        return false; // No overlap
    }

    let overlap_lines = overlap_end - overlap_start + 1;
    let chunk1_lines = end1 - start1 + 1;
    let chunk2_lines = end2 - start2 + 1;

    // Overlap ratio relative to smaller chunk
    let min_lines = chunk1_lines.min(chunk2_lines);
    let overlap_ratio = overlap_lines as f32 / min_lines as f32;

    overlap_ratio >= threshold
}

/// Deduplicate search results by removing overlapping chunks
///
/// Keeps the highest-scoring chunk when duplicates are found.
///
/// # Arguments
/// * `results` - Search results to deduplicate
///
/// # Returns
/// * Deduplicated results
pub fn deduplicate_results(results: Vec<SearchResult>) -> Vec<SearchResult> {
    if results.len() <= 1 {
        return results;
    }

    let mut deduped = Vec::new();
    let mut seen_indices = HashSet::new();

    for i in 0..results.len() {
        if seen_indices.contains(&i) {
            continue;
        }

        let chunk_i = (
            results[i].chunk.path.as_str(),
            results[i].chunk.start_line,
            results[i].chunk.end_line,
        );

        // Mark this chunk as seen
        seen_indices.insert(i);

        // Check for overlaps with remaining chunks
        for j in (i + 1)..results.len() {
            if seen_indices.contains(&j) {
                continue;
            }

            let chunk_j = (
                results[j].chunk.path.as_str(),
                results[j].chunk.start_line,
                results[j].chunk.end_line,
            );

            if chunks_overlap(chunk_i, chunk_j, OVERLAP_THRESHOLD) {
                // Keep the higher-scoring one (i is always higher due to sort)
                seen_indices.insert(j);
            }
        }

        deduped.push(results[i].clone());
    }

    deduped
}

/// Expand search results with surrounding context
///
/// This is a placeholder - actual implementation would require reading
/// the source files to get surrounding lines.
///
/// # Arguments
/// * `results` - Search results to expand
/// * `lines_before` - Number of lines to include before
/// * `lines_after` - Number of lines to include after
///
/// # Returns
/// * Results with expanded context
pub fn expand_context(
    results: Vec<SearchResult>,
    _lines_before: usize,
    _lines_after: usize,
) -> CtxdResult<Vec<SearchResult>> {
    // TODO: Implement context expansion by reading source files
    // For now, just return results unchanged
    Ok(results)
}

/// Rank results by recency (modify scores based on indexed_at timestamp)
///
/// # Arguments
/// * `results` - Search results to rerank
/// * `recency_weight` - Weight for recency boost (0.0-1.0)
///
/// # Returns
/// * Reranked results
pub fn rank_by_recency(mut results: Vec<SearchResult>, recency_weight: f32) -> Vec<SearchResult> {
    if results.is_empty() || recency_weight == 0.0 {
        return results;
    }

    // Find newest and oldest timestamps
    let newest = results
        .iter()
        .map(|r| r.chunk.indexed_at)
        .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or(0.0);

    let oldest = results
        .iter()
        .map(|r| r.chunk.indexed_at)
        .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or(0.0);

    let time_range = newest - oldest;

    if time_range == 0.0 {
        return results; // All same timestamp
    }

    // Adjust scores based on recency
    for result in &mut results {
        let recency_ratio = ((result.chunk.indexed_at - oldest) / time_range) as f32;
        let recency_boost = recency_ratio * recency_weight;
        result.score = result.score * (1.0 - recency_weight) + recency_boost;
    }

    // Re-sort by adjusted score
    results.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::CodeChunk;

    #[test]
    fn test_chunks_overlap_same_file() {
        // Overlapping chunks
        assert!(chunks_overlap(
            ("test.py", 1, 10),
            ("test.py", 5, 15),
            0.5
        ));

        // Non-overlapping chunks
        assert!(!chunks_overlap(
            ("test.py", 1, 10),
            ("test.py", 20, 30),
            0.5
        ));

        // Partial overlap below threshold
        assert!(!chunks_overlap(
            ("test.py", 1, 10),
            ("test.py", 9, 20),
            0.5
        ));
    }

    #[test]
    fn test_chunks_overlap_different_files() {
        assert!(!chunks_overlap(
            ("test1.py", 1, 10),
            ("test2.py", 1, 10),
            0.5
        ));
    }

    #[test]
    fn test_deduplicate_results() {
        let chunks = vec![
            SearchResult::new(
                0.9,
                CodeChunk {
                    vector: vec![],
                    text: "chunk1".to_string(),
                    path: "test.py".to_string(),
                    start_line: 1,
                    end_line: 10,
                    chunk_type: "function".to_string(),
                    name: None,
                    language: "python".to_string(),
                    file_hash: "hash1".to_string(),
                    indexed_at: 1234567890.0,
                    branch: None,
                },
            ),
            SearchResult::new(
                0.8,
                CodeChunk {
                    vector: vec![],
                    text: "chunk2".to_string(),
                    path: "test.py".to_string(),
                    start_line: 5,
                    end_line: 15, // Overlaps with chunk1
                    chunk_type: "function".to_string(),
                    name: None,
                    language: "python".to_string(),
                    file_hash: "hash1".to_string(),
                    indexed_at: 1234567890.0,
                    branch: None,
                },
            ),
            SearchResult::new(
                0.7,
                CodeChunk {
                    vector: vec![],
                    text: "chunk3".to_string(),
                    path: "test.py".to_string(),
                    start_line: 50,
                    end_line: 60, // No overlap
                    chunk_type: "function".to_string(),
                    name: None,
                    language: "python".to_string(),
                    file_hash: "hash1".to_string(),
                    indexed_at: 1234567890.0,
                    branch: None,
                },
            ),
        ];

        let deduped = deduplicate_results(chunks);

        // Should keep chunk1 (highest score) and chunk3 (no overlap)
        assert_eq!(deduped.len(), 2);
        assert_eq!(deduped[0].chunk.text, "chunk1");
        assert_eq!(deduped[1].chunk.text, "chunk3");
    }

    #[test]
    fn test_rank_by_recency() {
        let old_chunk = CodeChunk {
            vector: vec![],
            text: "old".to_string(),
            path: "test.py".to_string(),
            start_line: 1,
            end_line: 1,
            chunk_type: "function".to_string(),
            name: None,
            language: "python".to_string(),
            file_hash: "hash1".to_string(),
            indexed_at: 1000.0, // Old
            branch: None,
        };

        let new_chunk = CodeChunk {
            vector: vec![],
            text: "new".to_string(),
            path: "test.py".to_string(),
            start_line: 1,
            end_line: 1,
            chunk_type: "function".to_string(),
            name: None,
            language: "python".to_string(),
            file_hash: "hash2".to_string(),
            indexed_at: 2000.0, // New
            branch: None,
        };

        let results = vec![
            SearchResult::new(0.9, old_chunk),
            SearchResult::new(0.8, new_chunk),
        ];

        let reranked = rank_by_recency(results, 0.5);

        // With high recency weight, newer chunk gets a boost
        assert_eq!(reranked.len(), 2);

        // The newer chunk should have a higher adjusted score than the older chunk
        // even though it started with a lower score
        assert!(reranked[0].chunk.indexed_at > reranked[1].chunk.indexed_at);
    }
}
