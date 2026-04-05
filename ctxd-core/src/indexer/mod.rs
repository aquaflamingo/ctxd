//! Indexing pipeline modules
//!
//! Provides file discovery, processing, and orchestration for code indexing.

pub mod discovery;
pub mod processor;
pub mod progress;
pub mod pipeline;

// Re-exports
pub use discovery::FileDiscovery;
pub use processor::{FileProcessor, FileProcessingResult};
pub use progress::ProgressReporter;
pub use pipeline::IndexingPipeline;
