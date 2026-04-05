//! Retry logic for handling transient failures
//!
//! Provides utilities for retrying operations that may fail temporarily,
//! such as network requests, disk I/O, or GPU operations.

use std::time::Duration;
use std::thread;

/// Retry configuration
#[derive(Debug, Clone)]
pub struct RetryConfig {
    /// Maximum number of retry attempts
    pub max_attempts: usize,
    /// Initial delay between retries
    pub initial_delay: Duration,
    /// Backoff multiplier for exponential backoff
    pub backoff_multiplier: f32,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            initial_delay: Duration::from_millis(500),
            backoff_multiplier: 2.0,
        }
    }
}

/// Retry a fallible operation with exponential backoff
///
/// # Arguments
/// * `config` - Retry configuration
/// * `operation` - The operation to retry (must be FnMut to allow multiple calls)
///
/// # Returns
/// * `Ok(T)` if the operation succeeds
/// * `Err(E)` if all retry attempts fail
///
/// # Example
/// ```
/// use ctxd_core::retry::{retry_with_backoff, RetryConfig};
///
/// let config = RetryConfig::default();
/// let result = retry_with_backoff(config, || {
///     // Some operation that might fail transiently
///     Ok::<_, std::io::Error>(42)
/// });
/// assert_eq!(result.unwrap(), 42);
/// ```
pub fn retry_with_backoff<T, E, F>(config: RetryConfig, mut operation: F) -> Result<T, E>
where
    F: FnMut() -> Result<T, E>,
    E: std::fmt::Display,
{
    let mut last_error: Option<E> = None;
    let mut delay = config.initial_delay;

    for attempt in 1..=config.max_attempts {
        match operation() {
            Ok(value) => return Ok(value),
            Err(e) => {
                if attempt < config.max_attempts {
                    eprintln!(
                        "Attempt {}/{} failed: {}. Retrying in {:?}...",
                        attempt, config.max_attempts, e, delay
                    );
                    thread::sleep(delay);
                    delay = Duration::from_secs_f32(delay.as_secs_f32() * config.backoff_multiplier);
                }
                last_error = Some(e);
            }
        }
    }

    Err(last_error.unwrap())
}

/// Retry a fallible operation with a simple retry count (no backoff)
///
/// # Arguments
/// * `max_attempts` - Maximum number of attempts
/// * `operation` - The operation to retry
///
/// # Returns
/// * `Ok(T)` if the operation succeeds
/// * `Err(E)` if all attempts fail
pub fn retry_simple<T, E, F>(max_attempts: usize, mut operation: F) -> Result<T, E>
where
    F: FnMut() -> Result<T, E>,
{
    let mut last_error: Option<E> = None;

    for _attempt in 1..=max_attempts {
        match operation() {
            Ok(value) => return Ok(value),
            Err(e) => {
                last_error = Some(e);
            }
        }
    }

    Err(last_error.unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn test_retry_success_first_attempt() {
        let config = RetryConfig::default();
        let result = retry_with_backoff(config, || Ok::<i32, String>(42));
        assert_eq!(result.unwrap(), 42);
    }

    #[test]
    fn test_retry_success_after_failures() {
        let attempts = Arc::new(Mutex::new(0));
        let attempts_clone = Arc::clone(&attempts);

        let config = RetryConfig {
            max_attempts: 3,
            initial_delay: Duration::from_millis(10),
            backoff_multiplier: 1.5,
        };

        let result = retry_with_backoff(config, || {
            let mut count = attempts_clone.lock().unwrap();
            *count += 1;

            if *count < 3 {
                Err("Temporary failure".to_string())
            } else {
                Ok(42)
            }
        });

        assert_eq!(result.unwrap(), 42);
        assert_eq!(*attempts.lock().unwrap(), 3);
    }

    #[test]
    fn test_retry_all_attempts_fail() {
        let config = RetryConfig {
            max_attempts: 3,
            initial_delay: Duration::from_millis(10),
            backoff_multiplier: 1.5,
        };

        let result = retry_with_backoff(config, || Err::<i32, String>("Persistent failure".to_string()));

        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "Persistent failure");
    }

    #[test]
    fn test_retry_simple() {
        let attempts = Arc::new(Mutex::new(0));
        let attempts_clone = Arc::clone(&attempts);

        let result = retry_simple(3, || {
            let mut count = attempts_clone.lock().unwrap();
            *count += 1;

            if *count < 2 {
                Err("Temporary failure")
            } else {
                Ok(42)
            }
        });

        assert_eq!(result.unwrap(), 42);
        assert_eq!(*attempts.lock().unwrap(), 2);
    }
}
