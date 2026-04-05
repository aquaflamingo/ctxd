//! Progress reporting for indexing operations

use std::time::{Instant, Duration};
use std::sync::{Arc, Mutex};

/// Progress reporter for indexing operations
///
/// Tracks indexing progress and provides basic progress tracking.
pub struct ProgressReporter {
    total_files: usize,
    processed_files: Arc<Mutex<usize>>,
    start_time: Instant,
}

impl ProgressReporter {
    /// Create a new progress reporter
    ///
    /// # Arguments
    /// * `total_files` - Total number of files to process
    pub fn new(total_files: usize) -> Self {
        Self {
            total_files,
            processed_files: Arc::new(Mutex::new(0)),
            start_time: Instant::now(),
        }
    }

    /// Update progress with a processed file
    ///
    /// # Arguments
    /// * `filename` - Name of the file that was processed
    pub fn update(&self, filename: String) {
        let mut processed = self.processed_files.lock().unwrap();
        *processed += 1;
        let current = *processed;
        drop(processed); // Release lock

        // Calculate progress metrics
        let _elapsed = self.start_time.elapsed();
        let _percentage = if self.total_files > 0 {
            (current as f64 / self.total_files as f64) * 100.0
        } else {
            0.0
        };

        // Suppress unused warnings
        let _ = (filename, _elapsed, _percentage);
    }

    /// Get the current progress count
    pub fn get_current(&self) -> usize {
        *self.processed_files.lock().unwrap()
    }

    /// Get the total file count
    pub fn get_total(&self) -> usize {
        self.total_files
    }

    /// Get elapsed time since start
    pub fn elapsed(&self) -> Duration {
        self.start_time.elapsed()
    }

    /// Create a thread-safe clone of the processed files counter
    pub fn counter(&self) -> Arc<Mutex<usize>> {
        Arc::clone(&self.processed_files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_progress_reporter_basic() {
        let reporter = ProgressReporter::new(10);

        assert_eq!(reporter.get_current(), 0);
        assert_eq!(reporter.get_total(), 10);

        reporter.update("file1.py".to_string());
        assert_eq!(reporter.get_current(), 1);

        reporter.update("file2.py".to_string());
        assert_eq!(reporter.get_current(), 2);
    }

    #[test]
    fn test_progress_multiple_updates() {
        let reporter = ProgressReporter::new(5);

        for i in 1..=5 {
            reporter.update(format!("file{}.py", i));
        }

        assert_eq!(reporter.get_current(), 5);
    }

    #[test]
    fn test_elapsed_time() {
        let reporter = ProgressReporter::new(10);

        std::thread::sleep(std::time::Duration::from_millis(10));

        let elapsed = reporter.elapsed();
        assert!(elapsed.as_millis() >= 10);
    }

    #[test]
    fn test_counter_clone() {
        let reporter = ProgressReporter::new(10);
        let counter = reporter.counter();

        reporter.update("file1.py".to_string());

        let count = *counter.lock().unwrap();
        assert_eq!(count, 1);
    }
}
