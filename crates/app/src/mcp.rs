//! Model Context Protocol (MCP) JSON-RPC 2.0 server helpers for AI agents.
//!
//! Exposes a minimal, safe tool surface over stdio or loopback TCP so coding
//! agents can discover connections, inspect schemas, and run queries without
//! touching the GUI or reading passwords.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Incoming JSON-RPC 2.0 request.
#[derive(Debug, Clone, Deserialize)]
pub struct RpcRequest {
    pub jsonrpc: String,
    #[serde(default)]
    pub id: Value,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

/// Outgoing JSON-RPC 2.0 response.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RpcResponse {
    pub jsonrpc: &'static str,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RpcError {
    pub code: i32,
    pub message: String,
}

impl RpcResponse {
    pub fn ok(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: Value, code: i32, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(RpcError {
                code,
                message: message.into(),
            }),
        }
    }
}

/// Handle a single MCP JSON-RPC request line.
pub fn handle_request(req: &RpcRequest) -> RpcResponse {
    if req.jsonrpc != "2.0" {
        return RpcResponse::err(req.id.clone(), -32600, "invalid jsonrpc version");
    }
    match req.method.as_str() {
        "initialize" => RpcResponse::ok(
            req.id.clone(),
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "termdb",
                    "version": env!("CARGO_PKG_VERSION"),
                }
            }),
        ),
        "tools/list" => RpcResponse::ok(req.id.clone(), json!({ "tools": tool_definitions() })),
        "ping" => RpcResponse::ok(req.id.clone(), json!({})),
        other => RpcResponse::err(
            req.id.clone(),
            -32601,
            format!("method not found: {other}"),
        ),
    }
}

/// Structured MCP tool catalog exposed to AI agents.
pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "list_connections",
            "description": "List saved database connections (passwords are never returned).",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "list_databases",
            "description": "List databases available on a connection.",
            "inputSchema": {
                "type": "object",
                "properties": { "conn_id": { "type": "integer" } },
                "required": ["conn_id"]
            }
        }),
        json!({
            "name": "list_tables",
            "description": "List tables inside a database.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "conn_id": { "type": "integer" },
                    "database": { "type": "string" }
                },
                "required": ["conn_id", "database"]
            }
        }),
        json!({
            "name": "describe_table",
            "description": "Return column definitions (name, type, nullable, key, default, extra).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "conn_id": { "type": "integer" },
                    "database": { "type": "string" },
                    "table": { "type": "string" }
                },
                "required": ["conn_id", "database", "table"]
            }
        }),
        json!({
            "name": "query",
            "description": "Execute a SQL query and return structured JSON rows. Use read_only=true by default for safety.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "conn_id": { "type": "integer" },
                    "sql": { "type": "string" },
                    "limit": { "type": "integer", "default": 100 },
                    "read_only": { "type": "boolean", "default": true }
                },
                "required": ["conn_id", "sql"]
            }
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_returns_capabilities() {
        let req = RpcRequest {
            jsonrpc: "2.0".into(),
            id: json!(1),
            method: "initialize".into(),
            params: json!({}),
        };
        let resp = handle_request(&req);
        assert!(resp.error.is_none());
        let result = resp.result.unwrap();
        assert_eq!(result["serverInfo"]["name"], "termdb");
        assert!(result["capabilities"]["tools"].is_object());
    }

    #[test]
    fn tools_list_exposes_core_db_tools() {
        let req = RpcRequest {
            jsonrpc: "2.0".into(),
            id: json!(2),
            method: "tools/list".into(),
            params: json!({}),
        };
        let resp = handle_request(&req);
        let tools = resp.result.unwrap()["tools"].as_array().unwrap().clone();
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        assert!(names.contains(&"list_connections"));
        assert!(names.contains(&"describe_table"));
        assert!(names.contains(&"query"));
    }

    #[test]
    fn unknown_method_returns_32601() {
        let req = RpcRequest {
            jsonrpc: "2.0".into(),
            id: json!(3),
            method: "does_not_exist".into(),
            params: json!({}),
        };
        let resp = handle_request(&req);
        assert_eq!(resp.error.unwrap().code, -32601);
    }
}
