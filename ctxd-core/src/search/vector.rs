//! Vector similarity search implementation
//!
//! Supports L2 distance and cosine similarity for semantic code search.

use crate::models::CodeChunk;
use crate::search::SearchResult;

/// Vector similarity metric
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimilarityMetric {
    /// L2 (Euclidean) distance (lower is better)
    L2,
    /// Cosine similarity (higher is better)
    Cosine,
}

/// Compute L2 distance between two vectors
///
/// # Arguments
/// * `a` - First vector
/// * `b` - Second vector
///
/// # Returns
/// * Distance value (lower is more similar)
pub fn l2_distance(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len(), "Vectors must have same dimension");

    a.iter()
        .zip(b.iter())
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f32>()
        .sqrt()
}

/// Compute cosine similarity between two vectors
///
/// # Arguments
/// * `a` - First vector
/// * `b` - Second vector
///
/// # Returns
/// * Similarity value in [-1, 1] (higher is more similar)
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len(), "Vectors must have same dimension");

    let dot_product: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();

    if norm_a == 0.0 || norm_b == 0.0 {
        return 0.0;
    }

    dot_product / (norm_a * norm_b)
}

/// Search chunks by vector similarity
///
/// # Arguments
/// * `chunks` - Code chunks to search
/// * `query_vector` - Query embedding
/// * `limit` - Maximum number of results
///
/// # Returns
/// * Ranked search results (higher score is better)
pub fn search_vector(
    chunks: &[CodeChunk],
    query_vector: &[f32],
    limit: usize,
) -> Vec<SearchResult> {
    search_vector_with_metric(chunks, query_vector, limit, SimilarityMetric::Cosine)
}

/// Search chunks by vector similarity with specific metric
///
/// # Arguments
/// * `chunks` - Code chunks to search
/// * `query_vector` - Query embedding
/// * `limit` - Maximum number of results
/// * `metric` - Similarity metric to use
///
/// # Returns
/// * Ranked search results (higher score is better)
pub fn search_vector_with_metric(
    chunks: &[CodeChunk],
    query_vector: &[f32],
    limit: usize,
    metric: SimilarityMetric,
) -> Vec<SearchResult> {
    let mut scored_chunks: Vec<SearchResult> = chunks
        .iter()
        .map(|chunk| {
            let score = match metric {
                SimilarityMetric::L2 => {
                    // Convert L2 distance to similarity score (lower distance = higher score)
                    let distance = l2_distance(&chunk.vector, query_vector);
                    // Use negative exponential to convert distance to similarity
                    // This maps distance -> [0, 1] where 0 distance = 1.0 similarity
                    (-distance).exp()
                }
                SimilarityMetric::Cosine => {
                    // Cosine similarity is already in [-1, 1], normalize to [0, 1]
                    let sim = cosine_similarity(&chunk.vector, query_vector);
                    (sim + 1.0) / 2.0
                }
            };

            SearchResult::new(score, chunk.clone())
        })
        .collect();

    // Sort by score (descending)
    scored_chunks.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Take top N
    scored_chunks.truncate(limit);

    scored_chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_l2_distance() {
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![0.0, 1.0, 0.0];
        let distance = l2_distance(&a, &b);
        assert!((distance - 1.414).abs() < 0.01); // sqrt(2)
    }

    #[test]
    fn test_l2_distance_same_vector() {
        let a = vec![1.0, 2.0, 3.0];
        let distance = l2_distance(&a, &a);
        assert_eq!(distance, 0.0);
    }

    #[test]
    fn test_cosine_similarity() {
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![1.0, 0.0, 0.0];
        let sim = cosine_similarity(&a, &b);
        assert_eq!(sim, 1.0);
    }

    #[test]
    fn test_cosine_similarity_orthogonal() {
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![0.0, 1.0, 0.0];
        let sim = cosine_similarity(&a, &b);
        assert_eq!(sim, 0.0);
    }

    #[test]
    fn test_cosine_similarity_opposite() {
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![-1.0, 0.0, 0.0];
        let sim = cosine_similarity(&a, &b);
        assert_eq!(sim, -1.0);
    }

    #[test]
    fn test_search_vector() {
        let chunks = vec![
            CodeChunk {
                vector: vec![1.0, 0.0, 0.0],
                text: "chunk1".to_string(),
                path: "test1.py".to_string(),
                start_line: 1,
                end_line: 1,
                chunk_type: "function".to_string(),
                name: None,
                language: "python".to_string(),
                file_hash: "hash1".to_string(),
                indexed_at: 1234567890.0,
                branch: None,
            },
            CodeChunk {
                vector: vec![0.0, 1.0, 0.0],
                text: "chunk2".to_string(),
                path: "test2.py".to_string(),
                start_line: 1,
                end_line: 1,
                chunk_type: "function".to_string(),
                name: None,
                language: "python".to_string(),
                file_hash: "hash2".to_string(),
                indexed_at: 1234567890.0,
                branch: None,
            },
        ];

        let query = vec![1.0, 0.0, 0.0];
        let results = search_vector(&chunks, &query, 10);

        assert_eq!(results.len(), 2);
        // First result should be chunk1 (exact match)
        assert_eq!(results[0].chunk.text, "chunk1");
        assert!(results[0].score > results[1].score);
    }
}
