//! Progress bar utilities
//!
//! Provides progress reporting with ETA for indexing operations.

use std::time::{Duration, Instant};
use indicatif::{ProgressBar, ProgressStyle};

/// Progress tracker for indexing
pub struct IndexProgress {
    bar: ProgressBar,
    start_time: Instant,
}

impl IndexProgress {
    /// Create a new progress tracker
    ///
    /// # Arguments
    /// * `total` - Total number of items to process
    pub fn new(total: usize) -> Self {
        let bar = ProgressBar::new(total as u64);
        bar.set_style(
            ProgressStyle::default_bar()
                .template("{spinner:.green} [{bar:40.cyan/blue}] {pos}/{len} ({percent}%) {msg} | ETA: {eta}")
                .unwrap()
                .progress_chars("=>-"),
        );

        Self {
            bar,
            start_time: Instant::now(),
        }
    }

    /// Update progress
    ///
    /// # Arguments
    /// * `current` - Current position
    /// * `message` - Status message
    pub fn update(&self, current: usize, message: &str) {
        self.bar.set_position(current as u64);
        self.bar.set_message(message.to_string());
    }

    /// Increment progress by one
    ///
    /// # Arguments
    /// * `message` - Status message
    pub fn inc(&self, message: &str) {
        self.bar.inc(1);
        self.bar.set_message(message.to_string());
    }

    /// Finish the progress bar
    pub fn finish(&self, message: &str) {
        self.bar.finish_with_message(message.to_string());
    }

    /// Get elapsed time
    pub fn elapsed(&self) -> Duration {
        self.start_time.elapsed()
    }
}

/// Spinner for operations without known duration
pub struct Spinner {
    spinner: ProgressBar,
}

impl Spinner {
    /// Create a new spinner
    pub fn new(message: &str) -> Self {
        let spinner = ProgressBar::new_spinner();
        spinner.set_style(
            ProgressStyle::default_spinner()
                .template("{spinner:.green} {msg}")
                .unwrap(),
        );
        spinner.set_message(message.to_string());
        spinner.enable_steady_tick(Duration::from_millis(100));

        Self { spinner }
    }

    /// Update spinner message
    pub fn set_message(&self, message: &str) {
        self.spinner.set_message(message.to_string());
    }

    /// Finish the spinner
    pub fn finish(&self, message: &str) {
        self.spinner.finish_with_message(message.to_string());
    }
}
