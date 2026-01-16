//! Hybrid search combining vector and FTS
//!
//! Uses Reciprocal Rank Fusion (RRF) to combine results from multiple search methods.

use std::collections::HashMap;
use crate::models::CodeChunk;
use crate::search::{SearchResult, vector, fts};
use crate::error::CtxdResult;

/// RRF constant (typically 60)
const RRF_K: f32 = 60.0;

/// Compute Reciprocal Rank Fusion score
///
/// # Arguments
/// * `rank` - 0-based rank position
///
/// # Returns
/// * RRF score contribution
pub fn rrf_score(rank: usize) -> f32 {
    1.0 / (RRF_K + (rank + 1) as f32)
}

/// Combine search results using Reciprocal Rank Fusion
///
/// # Arguments
/// * `vector_results` - Results from vector search
/// * `fts_results` - Results from FTS search
/// * `fts_weight` - Weight for FTS results (0.0-1.0), vector weight is (1.0 - fts_weight)
///
/// # Returns
/// * Combined and re-ranked results
pub fn combine_results(
    vector_results: Vec<SearchResult>,
    fts_results: Vec<SearchResult>,
    fts_weight: f32,
) -> Vec<SearchResult> {
    let vector_weight = 1.0 - fts_weight;

    // Build maps of chunk ID -> RRF score
    let mut rrf_scores: HashMap<String, f32> = HashMap::new();
    let mut chunk_map: HashMap<String, CodeChunk> = HashMap::new();

    // Add vector search results
    for (rank, result) in vector_results.iter().enumerate() {
        let chunk_id = format!("{}:{}", result.chunk.path, result.chunk.start_line);
        let score = rrf_score(rank) * vector_weight;
        *rrf_scores.entry(chunk_id.clone()).or_insert(0.0) += score;
        chunk_map.insert(chunk_id, result.chunk.clone());
    }

    // Add FTS results
    for (rank, result) in fts_results.iter().enumerate() {
        let chunk_id = format!("{}:{}", result.chunk.path, result.chunk.start_line);
        let score = rrf_score(rank) * fts_weight;
        *rrf_scores.entry(chunk_id.clone()).or_insert(0.0) += score;
        chunk_map.insert(chunk_id, result.chunk.clone());
    }

    // Create combined results
    let mut combined: Vec<SearchResult> = rrf_scores
        .into_iter()
        .map(|(chunk_id, score)| {
            let chunk = chunk_map.get(&chunk_id).unwrap().clone();
            SearchResult::new(score, chunk)
        })
        .collect();

    // Sort by combined score (descending)
    combined.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    combined
}

/// Perform hybrid search combining vector and FTS
///
/// # Arguments
/// * `chunks` - Code chunks to search
/// * `query_text` - Query text
/// * `query_vector` - Query embedding
/// * `fts_weight` - Weight for FTS (0.0-1.0)
/// * `limit` - Maximum number of results
///
/// # Returns
/// * Ranked search results
pub fn search_hybrid(
    chunks: &[CodeChunk],
    query_text: &str,
    query_vector: &[f32],
    fts_weight: f32,
    limit: usize,
) -> CtxdResult<Vec<SearchResult>> {
    // Perform both searches with larger limit for better fusion
    let fusion_limit = limit * 3; // Get more candidates for fusion

    // Vector search
    let vector_results = vector::search_vector(chunks, query_vector, fusion_limit);

    // FTS search
    let fts_results = fts::search_bm25(chunks, query_text, fusion_limit)?;

    // Combine using RRF
    let mut combined = combine_results(vector_results, fts_results, fts_weight);

    // Take top N
    combined.truncate(limit);

    Ok(combined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rrf_score() {
        // Rank 0 (first result) should have highest score
        let score_0 = rrf_score(0);
        let score_1 = rrf_score(1);
        let score_10 = rrf_score(10);

        assert!(score_0 > score_1);
        assert!(score_1 > score_10);
    }

    #[test]
    fn test_combine_results_equal_weight() {
        let chunk1 = CodeChunk {
            vector: vec![],
            text: "test1".to_string(),
            path: "test1.py".to_string(),
            start_line: 1,
            end_line: 1,
            chunk_type: "function".to_string(),
            name: None,
            language: "python".to_string(),
            file_hash: "hash1".to_string(),
            indexed_at: 1234567890.0,
            branch: None,
        };

        let chunk2 = CodeChunk {
            vector: vec![],
            text: "test2".to_string(),
            path: "test2.py".to_string(),
            start_line: 1,
            end_line: 1,
            chunk_type: "function".to_string(),
            name: None,
            language: "python".to_string(),
            file_hash: "hash2".to_string(),
            indexed_at: 1234567890.0,
            branch: None,
        };

        let vector_results = vec![
            SearchResult::new(0.9, chunk1.clone()),
            SearchResult::new(0.7, chunk2.clone()),
        ];

        let fts_results = vec![
            SearchResult::new(10.0, chunk2.clone()),
            SearchResult::new(5.0, chunk1.clone()),
        ];

        let combined = combine_results(vector_results, fts_results, 0.5);

        assert_eq!(combined.len(), 2);
        // All results should have non-zero scores
        for result in &combined {
            assert!(result.score > 0.0);
        }
    }

    #[test]
    fn test_search_hybrid() {
        let chunks = vec![
            CodeChunk {
                vector: vec![1.0, 0.0, 0.0],
                text: "calculate sum of numbers".to_string(),
                path: "test1.py".to_string(),
                start_line: 1,
                end_line: 1,
                chunk_type: "function".to_string(),
                name: Some("calculate_sum".to_string()),
                language: "python".to_string(),
                file_hash: "hash1".to_string(),
                indexed_at: 1234567890.0,
                branch: None,
            },
            CodeChunk {
                vector: vec![0.0, 1.0, 0.0],
                text: "process data input".to_string(),
                path: "test2.py".to_string(),
                start_line: 1,
                end_line: 1,
                chunk_type: "function".to_string(),
                name: Some("process_data".to_string()),
                language: "python".to_string(),
                file_hash: "hash2".to_string(),
                indexed_at: 1234567890.0,
                branch: None,
            },
        ];

        let query_vector = vec![1.0, 0.0, 0.0];
        let results = search_hybrid(&chunks, "calculate", &query_vector, 0.5, 10).unwrap();

        assert!(!results.is_empty());
        assert!(results[0].score > 0.0);
    }
}
