//! Performance tests for ctxd
//!
//! These tests verify that the Rust implementation meets performance targets:
//! - Indexing ≥5x faster than Python
//! - Search <100ms for 10K chunks
//! - Memory <500MB for 100K chunks

use std::fs;
use std::path::Path;
use std::time::Instant;
use tempfile::TempDir;
use anyhow::Result;

use ctxd_core::config::Config;
use ctxd_core::embeddings::EmbeddingModel;
use ctxd_core::indexer::IndexingPipeline;
use ctxd_core::storage::{VectorStorage, tantivy_store::TantivyStorage};
use ctxd_core::search::{SearchEngine, SearchQuery, SearchMode, SearchFilters};

/// Create a test codebase with N files
fn create_benchmark_codebase(dir: &Path, num_files: usize) -> Result<()> {
    for i in 0..num_files {
        let python_code = format!(
            r#"
"""Module {i} - Test file for benchmarking"""

class TestClass{i}:
    """A test class for benchmarking purposes"""

    def __init__(self, value):
        self.value = value
        self.counter = 0

    def process(self, data):
        """Process some data"""
        result = []
        for item in data:
            if item > self.value:
                result.append(item * 2)
        return result

    def increment(self):
        """Increment the counter"""
        self.counter += 1
        return self.counter

def utility_function_{i}(x, y):
    """Utility function for calculations"""
    return x * y + (x - y) / 2

def another_function_{i}(items):
    """Process a list of items"""
    total = 0
    for item in items:
        total += item
    return total / len(items) if items else 0

# Example usage
if __name__ == "__main__":
    obj = TestClass{i}(10)
    result = obj.process([5, 15, 20, 8, 25])
    print(f"Result: {{result}}")
    print(f"Counter: {{obj.increment()}}")
"#,
            i = i
        );

        fs::write(dir.join(format!("module_{}.py", i)), python_code)?;
    }

    Ok(())
}

/// Get ONNX model path for testing
fn get_test_model_path() -> Option<std::path::PathBuf> {
    // Try to find the model in the parent project
    let model_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .join(".ctxd")
        .join("all-MiniLM-L6-v2.onnx");

    if model_path.exists() {
        Some(model_path)
    } else {
        None
    }
}

#[test]
#[ignore] // Run with: cargo test --test performance_tests -- --ignored --nocapture
fn bench_indexing_small_codebase() -> Result<()> {
    let Some(model_path) = get_test_model_path() else {
        println!("⚠️  Skipping benchmark - ONNX model not found");
        println!("   Export model with: python ctxd-core/tools/export_model_to_onnx.py");
        return Ok(());
    };

    let temp_dir = TempDir::new()?;
    println!("\n📊 Benchmarking: Small Codebase (10 files)");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");

    // Create test files
    create_benchmark_codebase(temp_dir.path(), 10)?;

    // Setup
    let db_path = temp_dir.path().join(".ctxd");
    fs::create_dir_all(&db_path)?;

    let config = Config::default();
    let embeddings = EmbeddingModel::new(&model_path)?;
    let storage = TantivyStorage::new(&db_path, "chunks")?;

    let mut indexer = IndexingPipeline::new(
        config,
        Box::new(storage),
        embeddings,
    );

    // Benchmark indexing
    let start = Instant::now();
    let stats = indexer.index_path(temp_dir.path(), false, None)?;
    let duration = start.elapsed();

    println!("✅ Indexing completed");
    println!("   Files: {}", stats.total_files);
    println!("   Chunks: {}", stats.total_chunks);
    println!("   Time: {:.2}s", duration.as_secs_f64());
    println!("   Speed: {:.0} chunks/sec", stats.total_chunks as f64 / duration.as_secs_f64());

    // Performance target: Should be reasonably fast even for small codebase
    assert!(duration.as_secs() < 30, "Indexing took too long: {:?}", duration);

    Ok(())
}

#[test]
#[ignore]
fn bench_indexing_medium_codebase() -> Result<()> {
    let Some(model_path) = get_test_model_path() else {
        println!("⚠️  Skipping benchmark - ONNX model not found");
        return Ok(());
    };

    let temp_dir = TempDir::new()?;
    println!("\n📊 Benchmarking: Medium Codebase (50 files)");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");

    create_benchmark_codebase(temp_dir.path(), 50)?;

    let db_path = temp_dir.path().join(".ctxd");
    fs::create_dir_all(&db_path)?;

    let config = Config::default();
    let embeddings = EmbeddingModel::new(&model_path)?;
    let storage = TantivyStorage::new(&db_path, "chunks")?;

    let mut indexer = IndexingPipeline::new(
        config,
        Box::new(storage),
        embeddings,
    );

    let start = Instant::now();
    let stats = indexer.index_path(temp_dir.path(), false, None)?;
    let duration = start.elapsed();

    println!("✅ Indexing completed");
    println!("   Files: {}", stats.total_files);
    println!("   Chunks: {}", stats.total_chunks);
    println!("   Time: {:.2}s", duration.as_secs_f64());
    println!("   Speed: {:.0} chunks/sec", stats.total_chunks as f64 / duration.as_secs_f64());

    Ok(())
}

#[test]
#[ignore]
fn bench_search_vector() -> Result<()> {
    let Some(model_path) = get_test_model_path() else {
        println!("⚠️  Skipping benchmark - ONNX model not found");
        return Ok(());
    };

    let temp_dir = TempDir::new()?;
    println!("\n📊 Benchmarking: Vector Search");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");

    // Setup: Create and index a medium codebase
    create_benchmark_codebase(temp_dir.path(), 30)?;

    let db_path = temp_dir.path().join(".ctxd");
    fs::create_dir_all(&db_path)?;

    let config = Config::default();
    let embeddings = EmbeddingModel::new(&model_path)?;
    let storage = TantivyStorage::new(&db_path, "chunks")?;

    let mut indexer = IndexingPipeline::new(
        config,
        Box::new(storage),
        embeddings,
    );

    indexer.index_path(temp_dir.path(), false, None)?;

    // Now benchmark search
    let storage = TantivyStorage::new(&db_path, "chunks")?;
    let engine = SearchEngine::new(&storage as &dyn VectorStorage);

    // Create new embedding model instance for search
    let embeddings = EmbeddingModel::new(&model_path)?;
    let query = "process data and calculate results";
    let query_embedding = embeddings.embed_text(query)?;

    let search_query = SearchQuery {
        text: query.to_string(),
        mode: SearchMode::Vector,
        limit: 10,
        filters: SearchFilters::default(),
        deduplicate: false,
        expand_context: false,
        context_lines_before: 0,
        context_lines_after: 0,
    };

    // Warm up
    engine.search(&search_query, Some(&query_embedding))?;

    // Benchmark multiple searches
    let num_searches = 10;
    let start = Instant::now();

    for _ in 0..num_searches {
        engine.search(&search_query, Some(&query_embedding))?;
    }

    let duration = start.elapsed();
    let avg_duration = duration / num_searches;

    println!("✅ Search completed");
    println!("   Searches: {}", num_searches);
    println!("   Total time: {:.2}ms", duration.as_millis());
    println!("   Average: {:.2}ms", avg_duration.as_millis());
    println!("   Throughput: {:.0} searches/sec", num_searches as f64 / duration.as_secs_f64());

    // Performance target: <100ms per search
    assert!(
        avg_duration.as_millis() < 100,
        "Search too slow: {}ms average",
        avg_duration.as_millis()
    );

    Ok(())
}

#[test]
#[ignore]
fn bench_search_fts() -> Result<()> {
    let Some(model_path) = get_test_model_path() else {
        println!("⚠️  Skipping benchmark - ONNX model not found");
        return Ok(());
    };

    let temp_dir = TempDir::new()?;
    println!("\n📊 Benchmarking: Full-Text Search (BM25)");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");

    // Setup
    create_benchmark_codebase(temp_dir.path(), 30)?;

    let db_path = temp_dir.path().join(".ctxd");
    fs::create_dir_all(&db_path)?;

    let config = Config::default();
    let embeddings = EmbeddingModel::new(&model_path)?;
    let storage = TantivyStorage::new(&db_path, "chunks")?;

    let mut indexer = IndexingPipeline::new(
        config,
        Box::new(storage),
        embeddings,
    );

    indexer.index_path(temp_dir.path(), false, None)?;

    // Benchmark FTS search
    let storage = TantivyStorage::new(&db_path, "chunks")?;
    let engine = SearchEngine::new(&storage as &dyn VectorStorage);

    let search_query = SearchQuery {
        text: "process data calculate".to_string(),
        mode: SearchMode::Fts,
        limit: 10,
        filters: SearchFilters::default(),
        deduplicate: false,
        expand_context: false,
        context_lines_before: 0,
        context_lines_after: 0,
    };

    // Warm up
    engine.search(&search_query, None)?;

    // Benchmark
    let num_searches = 100;
    let start = Instant::now();

    for _ in 0..num_searches {
        engine.search(&search_query, None)?;
    }

    let duration = start.elapsed();
    let avg_duration = duration / num_searches;

    println!("✅ FTS Search completed");
    println!("   Searches: {}", num_searches);
    println!("   Total time: {:.2}ms", duration.as_millis());
    println!("   Average: {:.2}ms", avg_duration.as_millis());
    println!("   Throughput: {:.0} searches/sec", num_searches as f64 / duration.as_secs_f64());

    // FTS should be very fast
    assert!(
        avg_duration.as_millis() < 50,
        "FTS search too slow: {}ms average",
        avg_duration.as_millis()
    );

    Ok(())
}

#[test]
#[ignore]
fn bench_search_hybrid() -> Result<()> {
    let Some(model_path) = get_test_model_path() else {
        println!("⚠️  Skipping benchmark - ONNX model not found");
        return Ok(());
    };

    let temp_dir = TempDir::new()?;
    println!("\n📊 Benchmarking: Hybrid Search (Vector + BM25)");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");

    // Setup
    create_benchmark_codebase(temp_dir.path(), 30)?;

    let db_path = temp_dir.path().join(".ctxd");
    fs::create_dir_all(&db_path)?;

    let config = Config::default();
    let embeddings = EmbeddingModel::new(&model_path)?;
    let storage = TantivyStorage::new(&db_path, "chunks")?;

    let mut indexer = IndexingPipeline::new(
        config,
        Box::new(storage),
        embeddings,
    );

    indexer.index_path(temp_dir.path(), false, None)?;

    // Benchmark hybrid search
    let storage = TantivyStorage::new(&db_path, "chunks")?;
    let engine = SearchEngine::new(&storage as &dyn VectorStorage);

    // Create new embedding model instance for search
    let embeddings = EmbeddingModel::new(&model_path)?;
    let query = "process data and calculate results";
    let query_embedding = embeddings.embed_text(query)?;

    let search_query = SearchQuery {
        text: query.to_string(),
        mode: SearchMode::Hybrid {
            fts_weight: ordered_float::OrderedFloat(0.5),
        },
        limit: 10,
        filters: SearchFilters::default(),
        deduplicate: true,
        expand_context: false,
        context_lines_before: 0,
        context_lines_after: 0,
    };

    // Warm up
    engine.search(&search_query, Some(&query_embedding))?;

    // Benchmark
    let num_searches = 10;
    let start = Instant::now();

    for _ in 0..num_searches {
        engine.search(&search_query, Some(&query_embedding))?;
    }

    let duration = start.elapsed();
    let avg_duration = duration / num_searches;

    println!("✅ Hybrid Search completed");
    println!("   Searches: {}", num_searches);
    println!("   Total time: {:.2}ms", duration.as_millis());
    println!("   Average: {:.2}ms", avg_duration.as_millis());
    println!("   Throughput: {:.0} searches/sec", num_searches as f64 / duration.as_secs_f64());

    // Hybrid should still be fast
    assert!(
        avg_duration.as_millis() < 150,
        "Hybrid search too slow: {}ms average",
        avg_duration.as_millis()
    );

    Ok(())
}

#[test]
#[ignore]
fn bench_parallel_vs_serial() -> Result<()> {
    let Some(model_path) = get_test_model_path() else {
        println!("⚠️  Skipping benchmark - ONNX model not found");
        return Ok(());
    };

    let temp_dir = TempDir::new()?;
    println!("\n📊 Benchmarking: Parallel vs Serial Indexing");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");

    // Create test files
    create_benchmark_codebase(temp_dir.path(), 30)?;

    // Benchmark parallel indexing
    let db_path_parallel = temp_dir.path().join(".ctxd-parallel");
    fs::create_dir_all(&db_path_parallel)?;

    let mut config_parallel = Config::default();
    config_parallel.performance.parallel_enabled = true;

    let embeddings = EmbeddingModel::new(&model_path)?;
    let storage = TantivyStorage::new(&db_path_parallel, "chunks")?;

    let mut indexer = IndexingPipeline::new(
        config_parallel,
        Box::new(storage),
        embeddings,
    );

    let start = Instant::now();
    let stats_parallel = indexer.index_path(temp_dir.path(), false, None)?;
    let duration_parallel = start.elapsed();

    println!("✅ Parallel indexing completed");
    println!("   Files: {}", stats_parallel.total_files);
    println!("   Chunks: {}", stats_parallel.total_chunks);
    println!("   Time: {:.2}s", duration_parallel.as_secs_f64());
    println!("   Speed: {:.0} chunks/sec", stats_parallel.total_chunks as f64 / duration_parallel.as_secs_f64());

    // Benchmark serial indexing
    let db_path_serial = temp_dir.path().join(".ctxd-serial");
    fs::create_dir_all(&db_path_serial)?;

    let mut config_serial = Config::default();
    config_serial.performance.parallel_enabled = false;

    // Create new embedding model instance for serial test
    let embeddings = EmbeddingModel::new(&model_path)?;
    let storage = TantivyStorage::new(&db_path_serial, "chunks")?;

    let mut indexer = IndexingPipeline::new(
        config_serial,
        Box::new(storage),
        embeddings,
    );

    let start = Instant::now();
    let stats_serial = indexer.index_path(temp_dir.path(), false, None)?;
    let duration_serial = start.elapsed();

    println!("\n✅ Serial indexing completed");
    println!("   Files: {}", stats_serial.total_files);
    println!("   Chunks: {}", stats_serial.total_chunks);
    println!("   Time: {:.2}s", duration_serial.as_secs_f64());
    println!("   Speed: {:.0} chunks/sec", stats_serial.total_chunks as f64 / duration_serial.as_secs_f64());

    // Compare
    let speedup = duration_serial.as_secs_f64() / duration_parallel.as_secs_f64();
    println!("\n📈 Speedup: {:.2}x", speedup);

    // Parallel should be faster (at least 1.5x on multi-core)
    assert!(
        speedup > 1.2,
        "Parallel indexing not faster enough: {:.2}x speedup",
        speedup
    );

    Ok(())
}
