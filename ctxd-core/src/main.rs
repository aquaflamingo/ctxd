//! ctxd-rs CLI entry point

use clap::Parser;
use env_logger::Env;
use std::process;

use ctxd_core::cli::{Cli, execute_command};

fn main() {
    // Parse command-line arguments
    let cli = Cli::parse();

    // Initialize logger
    let log_level = if cli.debug { "debug" } else { "info" };
    env_logger::Builder::from_env(Env::default().default_filter_or(log_level))
        .format_timestamp(None)
        .format_module_path(false)
        .init();

    // Execute command
    if let Err(e) = execute_command(cli.command) {
        eprintln!("Error: {:#}", e);
        process::exit(1);
    }
}
