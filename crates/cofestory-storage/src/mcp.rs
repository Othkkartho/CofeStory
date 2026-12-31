use serde_json::{Value, json};

use crate::ai_tools::{cofestory_tool_specs, execute_cofestory_tool};
use crate::sqlite::SqliteRepository;

pub const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

/// Result of processing a single MCP JSON-RPC 2.0 request.
#[derive(Debug, Clone)]
pub struct McpDispatchResult {
    /// `None` for notifications (no response should be emitted).
    pub response: Option<Value>,
    /// `true` when a tool call mutated the SQLite database.
    pub mutated: bool,
}

/// Handles a single MCP (Model Context Protocol) JSON-RPC 2.0 message against `repo`.
pub async fn handle_mcp_request(repo: &SqliteRepository, payload: &Value) -> McpDispatchResult {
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
        "initialize" => McpDispatchResult {
            response: Some(json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": {
                    "protocolVersion": MCP_PROTOCOL_VERSION,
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
        },
        "ping" => McpDispatchResult {
            response: Some(json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": {}
            })),
            mutated: false,
        },
        "tools/list" => {
            let tools: Vec<Value> = cofestory_tool_specs()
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
            let outcome = execute_cofestory_tool(repo, tool_name, args).await;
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
