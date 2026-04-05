//! MCP (Model Context Protocol) server module
//!
//! This module implements an MCP server that exposes ctxd functionality
//! to Claude Code and other MCP clients.

pub mod server;
mod tools;  // Tool implementations (private, accessed via CtxdMcpServer methods)

pub use server::CtxdMcpServer;
