use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use ctxd_core::{FileHasher, TreeSitterChunker};
use ctxd_core::chunker::SupportedLanguage;
use std::fs::File;
use std::io::Write;
use tempfile::TempDir;

fn bench_file_hashing(c: &mut Criterion) {
    let mut group = c.benchmark_group("file_hashing");

    // Create temporary files of different sizes
    let temp_dir = TempDir::new().unwrap();

    let sizes = vec![
        ("1KB", 1024),
        ("10KB", 10 * 1024),
        ("100KB", 100 * 1024),
        ("1MB", 1024 * 1024),
    ];

    for (name, size) in sizes {
        let file_path = temp_dir.path().join(format!("test_{}.bin", name));
        let mut file = File::create(&file_path).unwrap();
        let data = vec![0u8; size];
        file.write_all(&data).unwrap();
        file.flush().unwrap();

        let hasher = FileHasher::default();

        group.bench_with_input(BenchmarkId::new("hash_file", name), &file_path, |b, path| {
            b.iter(|| hasher.hash_file(black_box(path)).unwrap());
        });
    }

    group.finish();
}

fn bench_parallel_hashing(c: &mut Criterion) {
    let mut group = c.benchmark_group("parallel_hashing");

    // Create multiple files
    let temp_dir = TempDir::new().unwrap();
    let mut paths = vec![];

    for i in 0..100 {
        let file_path = temp_dir.path().join(format!("file_{}.txt", i));
        let mut file = File::create(&file_path).unwrap();
        file.write_all(format!("Content of file {}", i).as_bytes())
            .unwrap();
        file.flush().unwrap();
        paths.push(file_path);
    }

    let hasher = FileHasher::default();

    group.bench_function("100_files", |b| {
        b.iter(|| {
            hasher
                .hash_files_parallel(black_box(&paths))
                .unwrap()
        });
    });

    group.finish();
}

fn bench_chunking(c: &mut Criterion) {
    let mut group = c.benchmark_group("code_chunking");

    // Python code example
    let python_code = r#"
def calculate_fibonacci(n):
    """Calculate the nth Fibonacci number."""
    if n <= 1:
        return n
    return calculate_fibonacci(n - 1) + calculate_fibonacci(n - 2)

class MathUtils:
    """Utility class for mathematical operations."""

    @staticmethod
    def factorial(n):
        """Calculate factorial of n."""
        if n <= 1:
            return 1
        return n * MathUtils.factorial(n - 1)

    @staticmethod
    def is_prime(n):
        """Check if n is a prime number."""
        if n < 2:
            return False
        for i in range(2, int(n ** 0.5) + 1):
            if n % i == 0:
                return False
        return True

def process_data(data):
    """Process input data."""
    return [x * 2 for x in data]
"#;

    let mut chunker = TreeSitterChunker::new(SupportedLanguage::Python, 5, 500).unwrap();

    group.bench_function("python_code", |b| {
        b.iter(|| {
            chunker
                .chunk(black_box(python_code), "test.py")
                .unwrap()
        });
    });

    group.finish();
}

fn bench_bytes_hashing(c: &mut Criterion) {
    let mut group = c.benchmark_group("bytes_hashing");

    let hasher = FileHasher::default();

    let sizes = vec![
        ("1KB", 1024),
        ("10KB", 10 * 1024),
        ("100KB", 100 * 1024),
    ];

    for (name, size) in sizes {
        let data = vec![0u8; size];

        group.bench_with_input(BenchmarkId::new("hash_bytes", name), &data, |b, data| {
            b.iter(|| hasher.hash_bytes(black_box(data)));
        });
    }

    group.finish();
}

criterion_group!(
    benches,
    bench_file_hashing,
    bench_parallel_hashing,
    bench_chunking,
    bench_bytes_hashing
);
criterion_main!(benches);
