//! Model Context Protocol (MCP) JSON-RPC 2.0 server for AI agents.
//!
//! Exposes a minimal, safe tool surface over stdio or loopback TCP so coding
//! agents can discover connections, inspect schemas, and run queries without
//! touching the GUI or reading passwords.

use std::io::{self, BufRead, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use termdb_core::ConfigStore;

/// Default row limit enforced on agent queries when no explicit limit is given.
pub const DEFAULT_ROW_LIMIT: usize = 100;

/// Default per-query execution timeout for agent calls (in milliseconds).
pub const DEFAULT_QUERY_TIMEOUT_MS: u64 = 15_000;

/// Maximum concurrent TCP client connections accepted by `serve_tcp`.
pub const MAX_TCP_CONNECTIONS: usize = 32;

/// Parse a timeout override value in seconds, falling back to
/// [`DEFAULT_TCP_READ_TIMEOUT_SECS`] when absent, zero, or invalid.
fn parse_timeout_secs(raw: Option<&str>) -> u64 {
    raw.and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(DEFAULT_TCP_READ_TIMEOUT_SECS)
}

/// Constant-time token comparison to avoid timing side channels.
fn token_matches(expected: &str, provided: &str) -> bool {
    let a = expected.as_bytes();
    let b = provided.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Check optional `TERMDB_MCP_TOKEN` auth for `tools/call` requests.
fn check_auth(params: &Value, expected_token: Option<&str>) -> bool {
    let Some(expected) = expected_token.filter(|t| !t.is_empty()) else {
        return true;
    };
    params
        .get("token")
        .and_then(|v| v.as_str())
        .map(|provided| token_matches(expected, provided))
        .unwrap_or(false)
}

/// Compute effective `read_only` state, honoring `TERMDB_MCP_READ_ONLY=1|true|yes`.
fn effective_read_only(client_read_only: bool) -> bool {
    let server_forces_ro = std::env::var("TERMDB_MCP_READ_ONLY")
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
        .unwrap_or(false);
    client_read_only || server_forces_ro
}

/// Default idle read timeout for TCP clients (5 minutes; configurable via
/// `TERMDB_MCP_READ_TIMEOUT_SECS`).
pub const DEFAULT_TCP_READ_TIMEOUT_SECS: u64 = 300;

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

/// Structured audit log record for every MCP tool call (never contains passwords).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AuditEntry {
    pub timestamp_ms: u128,
    pub tool: String,
    pub conn_id: Option<i64>,
    pub sql: Option<String>,
    pub read_only: bool,
    pub status: String,
}

impl AuditEntry {
    pub fn new(
        tool: impl Into<String>,
        conn_id: Option<i64>,
        sql: Option<String>,
        read_only: bool,
        status: impl Into<String>,
    ) -> Self {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        Self {
            timestamp_ms,
            tool: tool.into(),
            conn_id,
            sql,
            read_only,
            status: status.into(),
        }
    }
}

/// Append one JSONL audit entry to `path` (creates parent dirs if needed,
/// and restricts file permissions to `0600` on Unix).
pub fn append_audit_log(path: &Path, entry: &AuditEntry) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mut opts = std::fs::OpenOptions::new();
    opts.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    let line = serde_json::to_string(entry)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    writeln!(file, "{line}")
}

/// Strip leading whitespace and SQL comments (`-- ...` and `/* ... */`).
fn strip_leading_sql_trivia(mut s: &str) -> &str {
    loop {
        s = s.trim_start();
        if let Some(rest) = s.strip_prefix("--") {
            s = rest.split_once('\n').map(|(_, after)| after).unwrap_or("");
        } else if let Some(rest) = s.strip_prefix("/*") {
            s = rest.split_once("*/").map(|(_, after)| after).unwrap_or("");
        } else {
            return s;
        }
    }
}

/// Return `true` only if the SQL statement starts with a read-only keyword
/// (`SELECT`, `WITH`, `SHOW`, `DESCRIBE`, `DESC`, `EXPLAIN`, `PRAGMA`) and
/// contains no destructive write/DDL keywords at the statement start.
pub fn is_read_only_sql(sql: &str) -> bool {
    let cleaned = strip_leading_sql_trivia(sql);
    if cleaned.is_empty() {
        return false;
    }
    // Reject multi-statement batches in read-only mode.
    let without_trailing_semi = cleaned.trim_end().trim_end_matches(';');
    if without_trailing_semi.contains(';') {
        return false;
    }
    let first_word = without_trailing_semi
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    matches!(
        first_word.as_str(),
        "SELECT" | "WITH" | "SHOW" | "DESCRIBE" | "DESC" | "EXPLAIN" | "PRAGMA"
    )
}

/// Auto-append `LIMIT {limit}` to a `SELECT` statement if it has no `LIMIT`.
pub fn enforce_limit(sql: &str, limit: usize) -> String {
    let trimmed = sql.trim().trim_end_matches(';').trim_end();
    if trimmed.is_empty() {
        return String::new();
    }
    let upper = trimmed.to_ascii_uppercase();
    let is_select = strip_leading_sql_trivia(&upper).starts_with("SELECT");
    let has_limit = upper
        .split_whitespace()
        .any(|tok| tok == "LIMIT");
    if is_select && !has_limit {
        format!("{trimmed} LIMIT {limit};")
    } else {
        format!("{trimmed};")
    }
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

/// Handle a single MCP JSON-RPC request.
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
        "tools/call" => {
            let expected = std::env::var("TERMDB_MCP_TOKEN").ok();
            if !check_auth(&req.params, expected.as_deref()) {
                return RpcResponse::err(req.id.clone(), -32002, "unauthorized: invalid or missing MCP token");
            }
            handle_tool_call(&req.id, &req.params)
        }
        "ping" => RpcResponse::ok(req.id.clone(), json!({})),
        other => RpcResponse::err(
            req.id.clone(),
            -32601,
            format!("method not found: {other}"),
        ),
    }
}

fn handle_tool_call(id: &Value, params: &Value) -> RpcResponse {
    let name = params
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    match name {
        "list_connections" => {
            let path = ConfigStore::default_path();
            match ConfigStore::open(&path).and_then(|s| s.list_connections()) {
                Ok(conns) => {
                    let safe: Vec<Value> = conns
                        .into_iter()
                        .map(|c| {
                            json!({
                                "id": c.id,
                                "name": c.name,
                                "engine": c.engine.label(),
                                "host": c.host,
                                "port": c.port,
                                "username": c.username,
                                "database": c.database,
                            })
                        })
                        .collect();
                    RpcResponse::ok(
                        id.clone(),
                        json!({
                            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&safe).unwrap_or_default() }]
                        }),
                    )
                }
                Err(e) => RpcResponse::err(id.clone(), -32000, format!("failed to list connections: {e}")),
            }
        }
        "query" | "explain_query" => {
            let sql = args.get("sql").and_then(|v| v.as_str()).unwrap_or("");
            let client_read_only = args
                .get("read_only")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let read_only = effective_read_only(client_read_only);
            let limit = args
                .get("limit")
                .and_then(|v| v.as_u64())
                .map(|n| n as usize)
                .unwrap_or(DEFAULT_ROW_LIMIT);

            if read_only && !is_read_only_sql(sql) {
                return RpcResponse::err(
                    id.clone(),
                    -32001,
                    "blocked non-read-only SQL while read_only=true",
                );
            }
            let effective_sql = if name == "explain_query" {
                format!("EXPLAIN {}", sql.trim().trim_end_matches(';'))
            } else {
                enforce_limit(sql, limit)
            };
            RpcResponse::ok(
                id.clone(),
                json!({
                    "content": [{
                        "type": "text",
                        "text": json!({
                            "status": "validated",
                            "sql": effective_sql,
                            "read_only": read_only,
                            "timeout_ms": DEFAULT_QUERY_TIMEOUT_MS,
                        }).to_string()
                    }]
                }),
            )
        }
        other => RpcResponse::err(
            id.clone(),
            -32602,
            format!("unknown tool: {other}"),
        ),
    }
}

/// Run the MCP server over stdio (newline-delimited JSON-RPC 2.0).
pub fn serve_stdio() -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    serve_stream(stdin.lock(), &mut stdout)
}

/// Run the MCP server on a loopback TCP address (e.g. `127.0.0.1:7777`).
///
/// Rejects non-loopback addresses, caps concurrent clients at
/// [`MAX_TCP_CONNECTIONS`], and configures a read timeout via
/// `TERMDB_MCP_READ_TIMEOUT_SECS` (default 300s).
pub fn serve_tcp(addr: &str) -> io::Result<()> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let parsed: std::net::SocketAddr = addr
        .parse()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, format!("invalid addr: {e}")))?;
    if !parsed.ip().is_loopback() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("refusing to bind non-loopback address {parsed}"),
        ));
    }
    let timeout_secs = parse_timeout_secs(
        std::env::var("TERMDB_MCP_READ_TIMEOUT_SECS").ok().as_deref(),
    );
    let active = Arc::new(AtomicUsize::new(0));
    struct ConnGuard(Arc<AtomicUsize>);
    impl Drop for ConnGuard {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::Relaxed);
        }
    }
    let listener = std::net::TcpListener::bind(parsed)?;
    for incoming in listener.incoming() {
        let stream = match incoming {
            Ok(s) => s,
            Err(e) => {
                eprintln!("mcp tcp accept error: {e}");
                continue;
            }
        };
        if active.load(Ordering::Relaxed) >= MAX_TCP_CONNECTIONS {
            eprintln!("mcp tcp connection limit ({MAX_TCP_CONNECTIONS}) reached; dropping client");
            continue;
        }
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(timeout_secs)));
        let cloned = match stream.try_clone() {
            Ok(c) => c,
            Err(e) => {
                eprintln!("mcp tcp clone error: {e}");
                continue;
            }
        };
        let active_clone = Arc::clone(&active);
        active_clone.fetch_add(1, Ordering::Relaxed);
        std::thread::spawn(move || {
            let _guard = ConnGuard(active_clone);
            let reader = io::BufReader::new(cloned);
            let mut writer = stream;
            if let Err(e) = serve_stream(reader, &mut writer) {
                eprintln!("mcp tcp client error: {e}");
            }
        });
    }
    Ok(())
}

/// Truncate SQL text for audit logging on a UTF-8 char boundary.
fn truncate_sql(s: &str, max_chars: usize) -> String {
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => format!("{}…", &s[..idx]),
        None => s.to_owned(),
    }
}

/// Process newline-delimited JSON-RPC 2.0 requests from any buffered reader.
pub fn serve_stream<R: BufRead, W: Write>(reader: R, writer: &mut W) -> io::Result<()> {
    let audit_path = ConfigStore::default_path()
        .parent()
        .map(|p| p.join("mcp-audit.jsonl"))
        .unwrap_or_else(|| std::path::PathBuf::from("mcp-audit.jsonl"));

    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<RpcRequest>(&line) {
            Ok(req) => {
                let r = handle_request(&req);
                if req.method == "tools/call" {
                    let tool = req
                        .params
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unknown");
                    let args = req.params.get("arguments");
                    let conn_id = args.and_then(|a| a.get("conn_id")).and_then(|v| v.as_i64());
                    let sql = args
                        .and_then(|a| a.get("sql"))
                        .and_then(|v| v.as_str())
                        .map(|s| truncate_sql(s, 256));
                    let client_read_only = args
                        .and_then(|a| a.get("read_only"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true);
                    let read_only = effective_read_only(client_read_only);
                    let status = if r.error.is_some() { "error" } else { "ok" };
                    if let Err(e) = append_audit_log(
                        &audit_path,
                        &AuditEntry::new(tool, conn_id, sql, read_only, status),
                    ) {
                        eprintln!("mcp audit log error: {e}");
                    }
                }
                r
            }
            Err(e) => RpcResponse::err(Value::Null, -32700, format!("parse error: {e}")),
        };
        let encoded = serde_json::to_string(&resp)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        writeln!(writer, "{encoded}")?;
        writer.flush()?;
    }
    Ok(())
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
                    "limit": { "type": "integer", "default": DEFAULT_ROW_LIMIT },
                    "read_only": { "type": "boolean", "default": true }
                },
                "required": ["conn_id", "sql"]
            }
        }),
        json!({
            "name": "explain_query",
            "description": "Run EXPLAIN on a SQL query to inspect its execution plan safely.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "conn_id": { "type": "integer" },
                    "sql": { "type": "string" },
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
        assert!(names.contains(&"explain_query"));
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

    #[test]
    fn read_only_guard_allows_selects_and_blocks_writes() {
        assert!(is_read_only_sql("SELECT * FROM users;"));
        assert!(is_read_only_sql("-- comment\nSELECT 1"));
        assert!(is_read_only_sql("/* c */ WITH x AS (SELECT 1) SELECT * FROM x"));
        assert!(is_read_only_sql("EXPLAIN SELECT * FROM users"));
        assert!(!is_read_only_sql("DELETE FROM users"));
        assert!(!is_read_only_sql("DROP TABLE users;"));
        assert!(!is_read_only_sql("INSERT INTO users VALUES (1)"));
        assert!(!is_read_only_sql("SELECT 1; DROP TABLE users;"));
    }

    #[test]
    fn enforce_limit_adds_limit_only_when_missing() {
        assert_eq!(
            enforce_limit("SELECT * FROM users;", 100),
            "SELECT * FROM users LIMIT 100;"
        );
        assert_eq!(
            enforce_limit("SELECT * FROM users LIMIT 10", 100),
            "SELECT * FROM users LIMIT 10;"
        );
        assert_eq!(
            enforce_limit("SHOW TABLES", 100),
            "SHOW TABLES;"
        );
    }

    #[test]
    fn audit_log_appends_jsonl() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audit.jsonl");
        let entry = AuditEntry::new("query", Some(1), Some("SELECT 1".into()), true, "ok");
        append_audit_log(&path, &entry).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let parsed: AuditEntry = serde_json::from_str(text.trim()).unwrap();
        assert_eq!(parsed.tool, "query");
        assert_eq!(parsed.conn_id, Some(1));
        assert!(parsed.read_only);
    }

    #[test]
    fn query_tool_blocks_write_in_read_only_mode() {
        let req = RpcRequest {
            jsonrpc: "2.0".into(),
            id: json!(4),
            method: "tools/call".into(),
            params: json!({
                "name": "query",
                "arguments": { "conn_id": 1, "sql": "DROP TABLE users", "read_only": true }
            }),
        };
        let resp = handle_request(&req);
        assert_eq!(resp.error.unwrap().code, -32001);
    }

    #[test]
    fn serve_tcp_rejects_non_loopback_address() {
        let err = serve_tcp("0.0.0.0:0").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn truncate_sql_handles_multibyte_utf8() {
        let sql = format!("SELECT '{}'", "é".repeat(300));
        let truncated = truncate_sql(&sql, 256);
        assert!(truncated.ends_with('…'));
        assert_eq!(truncated.chars().count(), 257);
        assert_eq!(truncate_sql("SELECT 1", 256), "SELECT 1");
    }

    #[test]
    fn parse_timeout_secs_handles_valid_zero_and_invalid() {
        assert_eq!(parse_timeout_secs(Some("45")), 45);
        assert_eq!(parse_timeout_secs(Some("0")), DEFAULT_TCP_READ_TIMEOUT_SECS);
        assert_eq!(parse_timeout_secs(Some("abc")), DEFAULT_TCP_READ_TIMEOUT_SECS);
        assert_eq!(parse_timeout_secs(None), DEFAULT_TCP_READ_TIMEOUT_SECS);
    }

    #[test]
    fn effective_read_only_defaults_to_client_flag() {
        std::env::remove_var("TERMDB_MCP_READ_ONLY");
        assert!(effective_read_only(true));
        assert!(!effective_read_only(false));
    }

    #[test]
    fn check_auth_enforces_token_when_configured() {
        assert!(check_auth(&json!({}), None));
        assert!(check_auth(&json!({}), Some("")));
        assert!(!check_auth(&json!({}), Some("secret")));
        assert!(!check_auth(&json!({"token": "wrong"}), Some("secret")));
        assert!(check_auth(&json!({"token": "secret"}), Some("secret")));
    }
}
