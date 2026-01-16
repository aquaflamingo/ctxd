//! Progress reporting for indexing operations
//!
//! Provides callback-based progress reporting with Python integration via PyO3.

use std::time::{Instant, Duration};
use std::sync::{Arc, Mutex};

/// Progress reporter for indexing operations
///
/// Tracks indexing progress and provides callbacks for progress updates.
pub struct ProgressReporter {
    total_files: usize,
    processed_files: Arc<Mutex<usize>>,
    start_time: Instant,
    #[cfg(feature = "python")]
    callback: Option<pyo3::PyObject>,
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
            #[cfg(feature = "python")]
            callback: None,
        }
    }

    /// Set the Python callback function
    ///
    /// The callback will be called with a dictionary containing:
    /// - `filename`: The file being processed
    /// - `current`: Number of files processed
    /// - `total`: Total number of files
    /// - `percentage`: Progress percentage (0-100)
    /// - `elapsed_seconds`: Time elapsed since start
    /// - `eta_seconds`: Estimated time remaining (optional)
    #[cfg(feature = "python")]
    pub fn set_callback(&mut self, callback: pyo3::PyObject) {
        self.callback = Some(callback);
    }

    /// Update progress with a processed file
    ///
    /// # Arguments
    /// * `filename` - Name of the file that was processed
    pub fn update(&self, filename: String) {
        let mut processed = self.processed_files.lock().unwrap();
        *processed += 1;
        let current = *processed;
        drop(processed); // Release lock before callback

        self.report_progress(filename, current);
    }

    /// Report progress via callback (if configured)
    fn report_progress(&self, filename: String, current: usize) {
        let elapsed = self.start_time.elapsed();
        let percentage = if self.total_files > 0 {
            (current as f64 / self.total_files as f64) * 100.0
        } else {
            0.0
        };

        // Calculate ETA
        let eta = if current > 0 && current < self.total_files {
            let avg_time_per_file = elapsed.as_secs_f64() / current as f64;
            let remaining_files = self.total_files - current;
            Some(Duration::from_secs_f64(avg_time_per_file * remaining_files as f64))
        } else {
            None
        };

        #[cfg(feature = "python")]
        {
            if let Some(ref callback) = self.callback {
                self.call_python_callback(callback, filename, current, percentage, elapsed, eta);
            }
        }

        // If no callback, just log (or do nothing in release builds)
        #[cfg(not(feature = "python"))]
        {
            let _ = (filename, current, percentage, elapsed, eta); // Silence unused warnings
        }
    }

    /// Call the Python callback with progress data
    #[cfg(feature = "python")]
    fn call_python_callback(
        &self,
        callback: &pyo3::PyObject,
        filename: String,
        current: usize,
        percentage: f64,
        elapsed: Duration,
        eta: Option<Duration>,
    ) {
        use pyo3::prelude::*;
        use pyo3::types::PyDict;

        let result = Python::with_gil(|py| -> PyResult<()> {
            let dict = PyDict::new_bound(py);

            dict.set_item("filename", filename)?;
            dict.set_item("current", current)?;
            dict.set_item("total", self.total_files)?;
            dict.set_item("percentage", percentage)?;
            dict.set_item("elapsed_seconds", elapsed.as_secs_f64())?;

            if let Some(eta_duration) = eta {
                dict.set_item("eta_seconds", eta_duration.as_secs_f64())?;
            }

            callback.call1(py, (dict,))?;
            Ok(())
        });

        // Handle errors gracefully - don't crash indexing if callback fails
        if let Err(e) = result {
            eprintln!("Warning: Progress callback failed: {}", e);
        }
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
