//! Schema definitions for storage
//!
//! NOTE: Arrow schema support is temporarily disabled due to dependency conflicts.
//! This module will be re-enabled once LanceDB integration is fully implemented.
//!
//! For now, storage uses serde_json for serialization.

// Placeholder for future Arrow schema implementation
// This will be uncommented once LanceDB dependencies are resolved

/// Get the schema version for compatibility checking
pub fn schema_version() -> &'static str {
    "1.0.0-simplified"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_schema_version() {
        assert!(!schema_version().is_empty());
    }
}
