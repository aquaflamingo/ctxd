//! Query result caching for search performance
//!
//! Provides an LRU cache for search query results to improve performance
//! for repeated or similar queries.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::collections::hash_map::DefaultHasher;
use std::sync::Mutex;

use super::{SearchResult, SearchQuery, SearchFilters};

/// Cache key for search queries
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CacheKey {
    query_hash: u64,
}

impl CacheKey {
    /// Create a cache key from a search query
    fn from_query(query: &SearchQuery) -> Self {
        let mut hasher = DefaultHasher::new();

        // Hash query components
        query.text.hash(&mut hasher);
        query.limit.hash(&mut hasher);
        query.deduplicate.hash(&mut hasher);

        // Hash mode (convert to string for hashing)
        format!("{:?}", query.mode).hash(&mut hasher);

        // Hash filters
        Self::hash_filters(&query.filters, &mut hasher);

        Self {
            query_hash: hasher.finish(),
        }
    }

    fn hash_filters(filters: &SearchFilters, hasher: &mut DefaultHasher) {
        if let Some(ref pattern) = filters.file_pattern {
            pattern.hash(hasher);
        }
        if let Some(ref branch) = filters.branch {
            branch.hash(hasher);
        }
        for ext in &filters.extensions {
            ext.hash(hasher);
        }
        for dir in &filters.directories {
            dir.hash(hasher);
        }
        for chunk_type in &filters.chunk_types {
            chunk_type.hash(hasher);
        }
        for lang in &filters.languages {
            lang.hash(hasher);
        }
        if let Some(score) = filters.min_score {
            score.to_bits().hash(hasher);
        }
    }
}

/// LRU cache entry
struct CacheEntry {
    results: Vec<SearchResult>,
    access_count: usize,
}

/// Simple LRU cache for search queries
///
/// This cache stores the results of recent search queries to avoid
/// recomputing expensive vector similarity calculations.
pub struct SearchCache {
    cache: Mutex<HashMap<CacheKey, CacheEntry>>,
    max_size: usize,
}

impl SearchCache {
    /// Create a new search cache
    ///
    /// # Arguments
    /// * `max_size` - Maximum number of queries to cache
    ///
    /// # Example
    /// ```
    /// use ctxd_core::search::cache::SearchCache;
    ///
    /// let cache = SearchCache::new(100);
    /// ```
    pub fn new(max_size: usize) -> Self {
        Self {
            cache: Mutex::new(HashMap::new()),
            max_size,
        }
    }

    /// Get cached results for a query
    ///
    /// # Arguments
    /// * `query` - The search query
    ///
    /// # Returns
    /// * `Some(results)` if the query is cached
    /// * `None` if the query is not in the cache
    pub fn get(&self, query: &SearchQuery) -> Option<Vec<SearchResult>> {
        let key = CacheKey::from_query(query);
        let mut cache = self.cache.lock().unwrap();

        if let Some(entry) = cache.get_mut(&key) {
            entry.access_count += 1;
            Some(entry.results.clone())
        } else {
            None
        }
    }

    /// Store query results in the cache
    ///
    /// # Arguments
    /// * `query` - The search query
    /// * `results` - The search results to cache
    pub fn put(&self, query: &SearchQuery, results: Vec<SearchResult>) {
        let key = CacheKey::from_query(query);
        let mut cache = self.cache.lock().unwrap();

        // If cache is full, remove least recently used entry
        if cache.len() >= self.max_size {
            // Find entry with lowest access count
            if let Some(lru_key) = cache
                .iter()
                .min_by_key(|(_, entry)| entry.access_count)
                .map(|(k, _)| k.clone())
            {
                cache.remove(&lru_key);
            }
        }

        cache.insert(
            key,
            CacheEntry {
                results,
                access_count: 1,
            },
        );
    }

    /// Clear all cached results
    pub fn clear(&self) {
        let mut cache = self.cache.lock().unwrap();
        cache.clear();
    }

    /// Get current cache size
    pub fn size(&self) -> usize {
        let cache = self.cache.lock().unwrap();
        cache.len()
    }

    /// Get cache statistics
    pub fn stats(&self) -> CacheStats {
        let cache = self.cache.lock().unwrap();
        let total_entries = cache.len();
        let total_accesses: usize = cache.values().map(|e| e.access_count).sum();

        CacheStats {
            entries: total_entries,
            max_size: self.max_size,
            total_accesses,
        }
    }
}

/// Cache statistics
#[derive(Debug, Clone)]
pub struct CacheStats {
    /// Current number of entries in cache
    pub entries: usize,
    /// Maximum cache size
    pub max_size: usize,
    /// Total number of cache accesses
    pub total_accesses: usize,
}

impl Default for SearchCache {
    fn default() -> Self {
        Self::new(100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::{SearchMode, SearchResult};
    use crate::models::CodeChunk;
    use ordered_float::OrderedFloat;

    fn create_test_chunk(text: &str) -> CodeChunk {
        CodeChunk {
            vector: vec![0.1, 0.2, 0.3],
            text: text.to_string(),
            path: "test.py".to_string(),
            start_line: 1,
            end_line: 10,
            chunk_type: "function".to_string(),
            name: Some("test".to_string()),
            language: "python".to_string(),
            file_hash: "abc123".to_string(),
            indexed_at: 0.0,
            branch: None,
        }
    }

    fn create_test_result(score: f32, text: &str) -> SearchResult {
        SearchResult::new(score, create_test_chunk(text))
    }

    #[test]
    fn test_cache_basic() {
        let cache = SearchCache::new(10);

        let query = SearchQuery {
            text: "test query".to_string(),
            mode: SearchMode::Vector,
            limit: 10,
            ..Default::default()
        };

        // Cache miss
        assert!(cache.get(&query).is_none());

        // Store results
        let results = vec![create_test_result(0.9, "chunk1")];
        cache.put(&query, results.clone());

        // Cache hit
        let cached = cache.get(&query).unwrap();
        assert_eq!(cached.len(), 1);
        assert_eq!(cached[0].chunk.text, "chunk1");
    }

    #[test]
    fn test_cache_different_queries() {
        let cache = SearchCache::new(10);

        let query1 = SearchQuery {
            text: "query1".to_string(),
            mode: SearchMode::Vector,
            limit: 10,
            ..Default::default()
        };

        let query2 = SearchQuery {
            text: "query2".to_string(),
            mode: SearchMode::Vector,
            limit: 10,
            ..Default::default()
        };

        let results1 = vec![create_test_result(0.9, "result1")];
        let results2 = vec![create_test_result(0.8, "result2")];

        cache.put(&query1, results1);
        cache.put(&query2, results2);

        // Both queries should be cached
        assert_eq!(cache.get(&query1).unwrap()[0].chunk.text, "result1");
        assert_eq!(cache.get(&query2).unwrap()[0].chunk.text, "result2");
    }

    #[test]
    fn test_cache_eviction() {
        let cache = SearchCache::new(2); // Small cache

        let query1 = SearchQuery {
            text: "query1".to_string(),
            mode: SearchMode::Vector,
            limit: 10,
            ..Default::default()
        };

        let query2 = SearchQuery {
            text: "query2".to_string(),
            mode: SearchMode::Vector,
            limit: 10,
            ..Default::default()
        };

        let query3 = SearchQuery {
            text: "query3".to_string(),
            mode: SearchMode::Vector,
            limit: 10,
            ..Default::default()
        };

        cache.put(&query1, vec![create_test_result(0.9, "r1")]);
        cache.put(&query2, vec![create_test_result(0.8, "r2")]);

        // Access query1 to increase its access count
        let _ = cache.get(&query1);
        let _ = cache.get(&query1);

        // Add query3 - should evict query2 (lower access count)
        cache.put(&query3, vec![create_test_result(0.7, "r3")]);

        assert!(cache.get(&query1).is_some()); // Still cached
        assert!(cache.get(&query2).is_none()); // Evicted
        assert!(cache.get(&query3).is_some()); // Newly cached
    }

    #[test]
    fn test_cache_clear() {
        let cache = SearchCache::new(10);

        let query = SearchQuery::default();
        cache.put(&query, vec![create_test_result(0.9, "test")]);

        assert!(cache.get(&query).is_some());
        assert_eq!(cache.size(), 1);

        cache.clear();

        assert!(cache.get(&query).is_none());
        assert_eq!(cache.size(), 0);
    }

    #[test]
    fn test_cache_stats() {
        let cache = SearchCache::new(100);

        let query = SearchQuery::default();
        cache.put(&query, vec![create_test_result(0.9, "test")]);

        // Access multiple times
        let _ = cache.get(&query);
        let _ = cache.get(&query);
        let _ = cache.get(&query);

        let stats = cache.stats();
        assert_eq!(stats.entries, 1);
        assert_eq!(stats.max_size, 100);
        assert_eq!(stats.total_accesses, 4); // 1 put + 3 gets
    }

    #[test]
    fn test_cache_key_hashing() {
        let query1 = SearchQuery {
            text: "test".to_string(),
            mode: SearchMode::Vector,
            limit: 10,
            ..Default::default()
        };

        let query2 = SearchQuery {
            text: "test".to_string(),
            mode: SearchMode::Vector,
            limit: 10,
            ..Default::default()
        };

        let query3 = SearchQuery {
            text: "different".to_string(),
            mode: SearchMode::Vector,
            limit: 10,
            ..Default::default()
        };

        let key1 = CacheKey::from_query(&query1);
        let key2 = CacheKey::from_query(&query2);
        let key3 = CacheKey::from_query(&query3);

        // Same queries should produce same keys
        assert_eq!(key1, key2);

        // Different queries should produce different keys
        assert_ne!(key1, key3);
    }
}
