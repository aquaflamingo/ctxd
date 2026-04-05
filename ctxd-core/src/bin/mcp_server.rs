//! MCP server binary
//!
//! Entry point for the ctxd MCP server using the rmcp SDK.

use std::path::PathBuf;
use clap::Parser;
use std::sync::Arc;
use serde_json::Value;

use ctxd_core::{
    Config,
    storage::tantivy_store::TantivyStorage,
    storage::VectorStorage,  // Import trait for ensure_initialized
    mcp::CtxdMcpServer,
};

#[derive(Parser)]
#[command(name = "ctxd-mcp")]
#[command(about = "ctxd MCP server for semantic code search", version)]
struct Args {
    /// Root directory of the project
    #[arg(long, default_value = ".")]
    project_root: PathBuf,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize logging (to stderr, not stdout which is for MCP protocol)
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("ctxd=info"))
        )
        .init();

    let args = Args::parse();
    let project_root = args.project_root.canonicalize()?;

    // Check for .ctxd directory
    let ctxd_dir = project_root.join(".ctxd");
    if !ctxd_dir.exists() {
        eprintln!("Error: No .ctxd directory found in {}.", project_root.display());
        eprintln!("Please run 'ctxd init' first to initialize the project.");
        std::process::exit(1);
    }

    tracing::info!("Initializing ctxd MCP server for project: {:?}", project_root);

    // Load configuration
    let config_path = ctxd_dir.join("config.toml");
    let config = if config_path.exists() {
        Config::from_file(&config_path)?
    } else {
        tracing::warn!("No config.toml found, using defaults");
        Config::default()
    };

    // Initialize storage
    let db_path = ctxd_dir.join("data");
    let mut storage = TantivyStorage::new(&db_path, "chunks")?;
    storage.ensure_initialized()?;

    tracing::info!("Storage initialized");

    // Create MCP server
    let server = Arc::new(CtxdMcpServer::new(config, project_root, storage));

    // Run MCP server with stdio transport
    tracing::info!("Starting MCP server on stdio...");
    run_mcp_server(server).await?;

    Ok(())
}

/// Run the MCP server with stdio transport
async fn run_mcp_server(server: Arc<CtxdMcpServer>) -> anyhow::Result<()> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use serde_json::{json, Value};

    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut reader = BufReader::new(stdin);
    let mut line = String::new();

    tracing::info!("MCP server ready, waiting for requests...");

    loop {
        line.clear();
        let bytes_read = reader.read_line(&mut line).await?;

        if bytes_read == 0 {
            // EOF reached
            tracing::info!("EOF received, shutting down");
            break;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        tracing::debug!("Received: {}", trimmed);

        // Parse JSON-RPC request
        let request: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                tracing::error!("Failed to parse JSON: {}", e);
                let error_response = json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": {
                        "code": -32700,
                        "message": "Parse error"
                    }
                });
                let response_line = serde_json::to_string(&error_response)? + "\n";
                stdout.write_all(response_line.as_bytes()).await?;
                stdout.flush().await?;
                continue;
            }
        };

        // Handle request
        let response = handle_request(&server, &request).await;

        // Send response
        let response_line = serde_json::to_string(&response)? + "\n";
        stdout.write_all(response_line.as_bytes()).await?;
        stdout.flush().await?;

        tracing::debug!("Sent: {}", serde_json::to_string(&response)?);
    }

    Ok(())
}

/// Handle a single JSON-RPC request
async fn handle_request(server: &CtxdMcpServer, request: &Value) -> Value {
    use serde_json::json;

    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let method = match request.get("method").and_then(|v| v.as_str()) {
        Some(m) => m,
        None => {
            return json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {
                    "code": -32600,
                    "message": "Invalid request: missing method"
                }
            });
        }
    };

    tracing::info!("Handling method: {}", method);

    match method {
        "initialize" => {
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "ctxd",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            })
        }
        "tools/list" => {
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "tools": [
                        {
                            "name": "ctx_search",
                            "description": "Search for code snippets semantically similar to the query",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "query": {
                                        "type": "string",
                                        "description": "Natural language search query"
                                    },
                                    "limit": {
                                        "type": "number",
                                        "description": "Maximum number of results (default: 10)",
                                        "default": 10
                                    },
                                    "mode": {
                                        "type": "string",
                                        "enum": ["vector", "fts", "hybrid"],
                                        "description": "Search mode"
                                    }
                                },
                                "required": ["query"]
                            }
                        },
                        {
                            "name": "ctx_status",
                            "description": "Get statistics about the indexed codebase",
                            "inputSchema": {
                                "type": "object",
                                "properties": {}
                            }
                        },
                        {
                            "name": "ctx_index",
                            "description": "Index a file or directory",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "path": {
                                        "type": "string",
                                        "description": "Path to index (default: '.')",
                                        "default": "."
                                    },
                                    "force": {
                                        "type": "boolean",
                                        "description": "Force re-indexing (default: false)",
                                        "default": false
                                    },
                                    "branch": {
                                        "type": "string",
                                        "description": "Git branch name (auto-detected if not specified)"
                                    }
                                },
                                "required": []
                            }
                        }
                    ]
                }
            })
        }
        "tools/call" => {
            let params = request.get("params").and_then(|p: &Value| p.as_object());
            if params.is_none() {
                return json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {
                        "code": -32602,
                        "message": "Invalid params"
                    }
                });
            }

            let params = params.unwrap();
            let tool_name = params.get("name").and_then(|v: &Value| v.as_str());
            let arguments = params.get("arguments");

            match tool_name {
                Some("ctx_search") => {
                    match arguments.and_then(|a: &Value| serde_json::from_value(a.clone()).ok()) {
                        Some(search_params) => {
                            match server.ctx_search(search_params) {
                                Ok(response) => {
                                    json!({
                                        "jsonrpc": "2.0",
                                        "id": id,
                                        "result": {
                                            "content": [{
                                                "type": "text",
                                                "text": serde_json::to_string_pretty(&response).unwrap_or_default()
                                            }]
                                        }
                                    })
                                }
                                Err(e) => {
                                    json!({
                                        "jsonrpc": "2.0",
                                        "id": id,
                                        "result": {
                                            "content": [{
                                                "type": "text",
                                                "text": format!("Error: {}", e)
                                            }],
                                            "isError": true
                                        }
                                    })
                                }
                            }
                        }
                        None => {
                            json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "error": {
                                    "code": -32602,
                                    "message": "Invalid search parameters"
                                }
                            })
                        }
                    }
                }
                Some("ctx_status") => {
                    match server.ctx_status() {
                        Ok(response) => {
                            json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": {
                                    "content": [{
                                        "type": "text",
                                        "text": serde_json::to_string_pretty(&response).unwrap_or_default()
                                    }]
                                }
                            })
                        }
                        Err(e) => {
                            json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": {
                                    "content": [{
                                        "type": "text",
                                        "text": format!("Error: {}", e)
                                    }],
                                    "isError": true
                                }
                            })
                        }
                    }
                }
                Some("ctx_index") => {
                    match arguments.and_then(|a: &Value| serde_json::from_value(a.clone()).ok()) {
                        Some(index_params) => {
                            match server.ctx_index(index_params) {
                                Ok(response) => {
                                    json!({
                                        "jsonrpc": "2.0",
                                        "id": id,
                                        "result": {
                                            "content": [{
                                                "type": "text",
                                                "text": serde_json::to_string_pretty(&response).unwrap_or_default()
                                            }]
                                        }
                                    })
                                }
                                Err(e) => {
                                    json!({
                                        "jsonrpc": "2.0",
                                        "id": id,
                                        "result": {
                                            "content": [{
                                                "type": "text",
                                                "text": format!("Error: {}", e)
                                            }],
                                            "isError": true
                                        }
                                    })
                                }
                            }
                        }
                        None => {
                            json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "error": {
                                    "code": -32602,
                                    "message": "Invalid index parameters"
                                }
                            })
                        }
                    }
                }
                _ => {
                    json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": {
                            "code": -32601,
                            "message": format!("Unknown tool: {:?}", tool_name)
                        }
                    })
                }
            }
        }
        _ => {
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {
                    "code": -32601,
                    "message": format!("Method not found: {}", method)
                }
            })
        }
    }
}
