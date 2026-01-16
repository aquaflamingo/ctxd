//! Command-line interface for ctxd-rs
//!
//! Provides all CLI commands and argument parsing.

pub mod args;
pub mod commands;
pub mod output;
pub mod progress;
pub mod syntax;
pub mod formatter;

pub use args::{Cli, Commands};
pub use commands::execute_command;
