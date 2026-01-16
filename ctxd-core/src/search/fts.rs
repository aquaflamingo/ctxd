//! Full-text search (BM25) implementation
//!
//! Implements BM25 ranking algorithm for text search.

use std::collections::HashMap;
use unicode_segmentation::UnicodeSegmentation;
use rust_stemmers::{Algorithm, Stemmer};

use crate::models::CodeChunk;
use crate::search::SearchResult;
use crate::error::CtxdResult;

/// BM25 parameters
const K1: f32 = 1.2; // Term frequency saturation parameter
const B: f32 = 0.75; // Length normalization parameter

/// Tokenize text into words
///
/// # Arguments
/// * `text` - Input text
///
/// # Returns
/// * Vector of lowercase tokens
pub fn tokenize(text: &str) -> Vec<String> {
    text.unicode_words()
        .map(|word| word.to_lowercase())
        .collect()
}

/// Stem a token using Porter stemmer
///
/// # Arguments
/// * `token` - Input token
///
/// # Returns
/// * Stemmed token
pub fn stem(token: &str) -> String {
    let stemmer = Stemmer::create(Algorithm::English);
    stemmer.stem(token).to_string()
}

/// Compute term frequencies for a document
///
/// # Arguments
/// * `tokens` - Document tokens
///
/// # Returns
/// * Map of token -> frequency
pub fn compute_term_frequencies(tokens: &[String]) -> HashMap<String, usize> {
    let mut frequencies = HashMap::new();
    for token in tokens {
        *frequencies.entry(token.clone()).or_insert(0) += 1;
    }
    frequencies
}

/// Compute inverse document frequency
///
/// # Arguments
/// * `num_docs` - Total number of documents
/// * `doc_freq` - Number of documents containing the term
///
/// # Returns
/// * IDF score
pub fn compute_idf(num_docs: usize, doc_freq: usize) -> f32 {
    if doc_freq == 0 {
        return 0.0;
    }
    ((num_docs as f32 - doc_freq as f32 + 0.5) / (doc_freq as f32 + 0.5) + 1.0).ln()
}

/// Compute BM25 score for a document
///
/// # Arguments
/// * `query_terms` - Query term frequencies
/// * `doc_terms` - Document term frequencies
/// * `doc_length` - Document length (number of tokens)
/// * `avg_doc_length` - Average document length in corpus
/// * `idf_scores` - IDF scores for each term
///
/// # Returns
/// * BM25 score
pub fn compute_bm25_score(
    query_terms: &HashMap<String, usize>,
    doc_terms: &HashMap<String, usize>,
    doc_length: usize,
    avg_doc_length: f32,
    idf_scores: &HashMap<String, f32>,
) -> f32 {
    let mut score = 0.0;

    for (term, _query_freq) in query_terms {
        if let Some(&doc_freq) = doc_terms.get(term) {
            let idf = idf_scores.get(term).unwrap_or(&0.0);

            // BM25 formula
            let tf_component = (doc_freq as f32 * (K1 + 1.0))
                / (doc_freq as f32 + K1 * (1.0 - B + B * (doc_length as f32 / avg_doc_length)));

            score += idf * tf_component;
        }
    }

    score
}

/// Search chunks using BM25 ranking
///
/// # Arguments
/// * `chunks` - Code chunks to search
/// * `query_text` - Query text
/// * `limit` - Maximum number of results
///
/// # Returns
/// * Ranked search results
pub fn search_bm25(
    chunks: &[CodeChunk],
    query_text: &str,
    limit: usize,
) -> CtxdResult<Vec<SearchResult>> {
    if chunks.is_empty() {
        return Ok(Vec::new());
    }

    // Tokenize and stem query
    let query_tokens: Vec<String> = tokenize(query_text)
        .into_iter()
        .map(|t| stem(&t))
        .collect();

    if query_tokens.is_empty() {
        return Ok(Vec::new());
    }

    let query_term_freq = compute_term_frequencies(&query_tokens);

    // Tokenize and stem all documents
    let doc_tokens: Vec<Vec<String>> = chunks
        .iter()
        .map(|chunk| {
            tokenize(&chunk.text)
                .into_iter()
                .map(|t| stem(&t))
                .collect()
        })
        .collect();

    let doc_term_freqs: Vec<HashMap<String, usize>> = doc_tokens
        .iter()
        .map(|tokens| compute_term_frequencies(tokens))
        .collect();

    // Compute average document length
    let total_length: usize = doc_tokens.iter().map(|tokens| tokens.len()).sum();
    let avg_doc_length = if chunks.is_empty() {
        0.0
    } else {
        total_length as f32 / chunks.len() as f32
    };

    // Compute document frequencies for each query term
    let mut doc_frequencies: HashMap<String, usize> = HashMap::new();
    for term in query_term_freq.keys() {
        let count = doc_term_freqs
            .iter()
            .filter(|freqs| freqs.contains_key(term))
            .count();
        doc_frequencies.insert(term.clone(), count);
    }

    // Compute IDF scores
    let idf_scores: HashMap<String, f32> = doc_frequencies
        .iter()
        .map(|(term, &doc_freq)| (term.clone(), compute_idf(chunks.len(), doc_freq)))
        .collect();

    // Score all documents
    let mut results: Vec<SearchResult> = chunks
        .iter()
        .enumerate()
        .map(|(i, chunk)| {
            let score = compute_bm25_score(
                &query_term_freq,
                &doc_term_freqs[i],
                doc_tokens[i].len(),
                avg_doc_length,
                &idf_scores,
            );
            SearchResult::new(score, chunk.clone())
        })
        .filter(|result| result.score > 0.0) // Only include non-zero scores
        .collect();

    // Sort by score (descending)
    results.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Take top N
    results.truncate(limit);

    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize() {
        let text = "Hello, world! This is a test.";
        let tokens = tokenize(text);
        assert_eq!(tokens, vec!["hello", "world", "this", "is", "a", "test"]);
    }

    #[test]
    fn test_stem() {
        assert_eq!(stem("running"), "run");
        assert_eq!(stem("flies"), "fli");
    }

    #[test]
    fn test_compute_term_frequencies() {
        let tokens = vec!["hello".to_string(), "world".to_string(), "hello".to_string()];
        let freqs = compute_term_frequencies(&tokens);
        assert_eq!(freqs.get("hello"), Some(&2));
        assert_eq!(freqs.get("world"), Some(&1));
    }

    #[test]
    fn test_compute_idf() {
        let idf = compute_idf(100, 10);
        assert!(idf > 0.0);

        // Term in all documents should have low IDF
        let idf_common = compute_idf(100, 100);
        assert!(idf_common < idf);
    }

    #[test]
    fn test_search_bm25() {
        let chunks = vec![
            CodeChunk {
                vector: vec![],
                text: "def calculate_sum(a, b): return a + b".to_string(),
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
                vector: vec![],
                text: "def process_data(data): return data".to_string(),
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

        let results = search_bm25(&chunks, "return", 10).unwrap();

        // Both chunks contain "return", so should get results
        assert!(!results.is_empty());
        assert!(results[0].score > 0.0);
    }

    #[test]
    fn test_search_bm25_empty_query() {
        let chunks = vec![CodeChunk {
            vector: vec![],
            text: "test".to_string(),
            path: "test.py".to_string(),
            start_line: 1,
            end_line: 1,
            chunk_type: "function".to_string(),
            name: None,
            language: "python".to_string(),
            file_hash: "hash1".to_string(),
            indexed_at: 1234567890.0,
            branch: None,
        }];

        let results = search_bm25(&chunks, "", 10).unwrap();
        assert!(results.is_empty());
    }
}
