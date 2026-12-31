use std::sync::Arc;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::ai_client::AiService;
use crate::ai_tools::{cofestory_tool_specs, execute_cofestory_tool};
use crate::error::StorageError;
use crate::sqlite::SqliteRepository;
use crate::sync::SyncManager;

pub const MCP_PROTOCOL_VERSION_LATEST: &str = "2025-03-26";
pub const MCP_PROTOCOL_VERSION_LEGACY: &str = "2024-11-05";

/// Result of processing a single MCP JSON-RPC 2.0 request.
#[derive(Debug, Clone)]
pub struct McpDispatchResult {
    /// `None` for notifications (no response should be emitted).
    pub response: Option<Value>,
    /// `true` when a tool call mutated the SQLite database.
    pub mutated: bool,
}

fn negotiate_protocol_version(params: &Value) -> &'static str {
    match params.get("protocolVersion").and_then(Value::as_str) {
        Some(MCP_PROTOCOL_VERSION_LEGACY) => MCP_PROTOCOL_VERSION_LEGACY,
        _ => MCP_PROTOCOL_VERSION_LATEST,
    }
}

/// Handles a single MCP (Model Context Protocol) JSON-RPC 2.0 message against `repo`.
pub async fn handle_mcp_request(
    repo: &SqliteRepository,
    read_only: bool,
    payload: &Value,
) -> McpDispatchResult {
    if !payload.is_object() {
        return McpDispatchResult {
            response: Some(json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": { "code": -32600, "message": "Invalid Request: expected JSON object" }
            })),
            mutated: false,
        };
    }

    let id = payload.get("id").cloned();
    let method = payload
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();

    // JSON-RPC notifications (no `id`) do not expect a response body.
    if id.is_none() || method.starts_with("notifications/") {
        return McpDispatchResult {
            response: None,
            mutated: false,
        };
    }

    let id_val = id.unwrap_or(Value::Null);
    match method {
        "initialize" => {
            let params = payload.get("params").unwrap_or(&Value::Null);
            let version = negotiate_protocol_version(params);
            McpDispatchResult {
                response: Some(json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "result": {
                        "protocolVersion": version,
                        "capabilities": {
                            "tools": { "listChanged": false }
                        },
                        "serverInfo": {
                            "name": "cofestory-mcp",
                            "version": env!("CARGO_PKG_VERSION")
                        }
                    }
                })),
                mutated: false,
            }
        }
        "ping" => McpDispatchResult {
            response: Some(json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": {}
            })),
            mutated: false,
        },
        "tools/list" => {
            let tools: Vec<Value> = cofestory_tool_specs(read_only)
                .into_iter()
                .map(|spec| {
                    json!({
                        "name": spec.name,
                        "description": spec.description,
                        "inputSchema": spec.input_schema
                    })
                })
                .collect();
            McpDispatchResult {
                response: Some(json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "result": { "tools": tools }
                })),
                mutated: false,
            }
        }
        "tools/call" => {
            let params = payload.get("params").unwrap_or(&Value::Null);
            let Some(tool_name) = params.get("name").and_then(Value::as_str) else {
                return McpDispatchResult {
                    response: Some(json!({
                        "jsonrpc": "2.0",
                        "id": id_val,
                        "error": { "code": -32602, "message": "Missing params.name" }
                    })),
                    mutated: false,
                };
            };
            let args = params.get("arguments").unwrap_or(&Value::Null);
            let outcome = execute_cofestory_tool(repo, read_only, tool_name, args).await;
            let text =
                serde_json::to_string_pretty(&outcome.result_json).unwrap_or_else(|_| "{}".into());
            McpDispatchResult {
                response: Some(json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "result": {
                        "content": [{ "type": "text", "text": text }],
                        "isError": outcome.is_error
                    }
                })),
                mutated: outcome.mutated,
            }
        }
        other => McpDispatchResult {
            response: Some(json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "error": {
                    "code": -32601,
                    "message": format!("Method not found: {other}")
                }
            })),
            mutated: false,
        },
    }
}

/// Runs the newline-delimited MCP JSON-RPC 2.0 stdio transport loop.
///
/// Re-checks `ai.is_read_only()` on every request so live Settings updates take effect immediately.
pub async fn run_mcp_stdio(
    repo: Arc<SqliteRepository>,
    sync: Arc<SyncManager>,
    ai: Arc<AiService>,
) -> Result<(), StorageError> {
    let stdin = BufReader::new(tokio::io::stdin());
    let mut lines = stdin.lines();
    let mut stdout = tokio::io::stdout();

    while let Some(line) = lines.next_line().await? {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let payload: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(err) => {
                let resp = json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("Parse error: {err}") }
                });
                stdout.write_all(resp.to_string().as_bytes()).await?;
                stdout.write_all(b"\n").await?;
                stdout.flush().await?;
                continue;
            }
        };
        let read_only = ai.is_read_only().await;
        let result = handle_mcp_request(&repo, read_only, &payload).await;
        if result.mutated {
            sync.trigger_on_save_if_enabled();
        }
        if let Some(resp) = result.response {
            stdout.write_all(resp.to_string().as_bytes()).await?;
            stdout.write_all(b"\n").await?;
            stdout.flush().await?;
        }
    }
    Ok(())
}
