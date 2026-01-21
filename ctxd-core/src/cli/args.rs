//! Command-line argument definitions

use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// ctxd - Local-first semantic code search for AI coding assistants
#[derive(Parser, Debug)]
#[command(name = "ctxd")]
#[command(version, about, long_about = None)]
pub struct Cli {
    /// Enable debug logging
    #[arg(long, global = true)]
    pub debug: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Initialize ctxd in the current project
    Init {
        /// Project root path
        #[arg(short, long, default_value = ".")]
        path: PathBuf,
    },

    /// Index a codebase for semantic search
    Index {
        /// Path to index (file or directory)
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Force re-indexing of all files
        #[arg(short, long)]
        force: bool,

        /// Git branch to tag chunks with (auto-detected if not specified)
        #[arg(short, long)]
        branch: Option<String>,

        /// Use serial processing (disable parallelism)
        #[arg(long)]
        serial: bool,
    },

    /// Search the indexed codebase semantically
    Search {
        /// Search query
        query: String,

        /// Maximum number of results
        #[arg(short = 'n', long, default_value = "10")]
        limit: usize,

        /// Filter results by file pattern (glob)
        #[arg(short, long)]
        file: Option<String>,

        /// Filter results by git branch
        #[arg(short, long)]
        branch: Option<String>,

        /// Filter by file extension (e.g., .py, .js)
        #[arg(short, long = "ext")]
        extensions: Vec<String>,

        /// Filter by directory prefix (e.g., src/, lib/)
        #[arg(short, long = "dir")]
        directories: Vec<String>,

        /// Filter by chunk type (function, class, block)
        #[arg(short = 't', long = "type")]
        chunk_types: Vec<String>,

        /// Filter by language (python, javascript, etc.)
        #[arg(short, long = "lang")]
        languages: Vec<String>,

        /// Search mode: vector, fts, or hybrid
        #[arg(short, long, value_parser = ["vector", "fts", "hybrid"])]
        mode: Option<String>,

        /// Disable de-duplication of overlapping chunks
        #[arg(long)]
        no_dedup: bool,

        /// Expand results with surrounding context lines
        #[arg(long)]
        expand: bool,

        /// Minimum similarity score threshold (0.0-1.0)
        #[arg(long)]
        min_score: Option<f32>,
    },

    /// Show indexing statistics
    Status,

    /// Remove all indexed data
    Clean {
        /// Skip confirmation prompt
        #[arg(short, long)]
        yes: bool,
    },

    /// Check system health and configuration
    Health,

    /// Show ctxd version
    Version,
}
