# termdb — AI Agent Guide

`termdb` is a native **Rust + Rune** multi-engine database client (MySQL & PostgreSQL) built to work cleanly with AI coding agents.

## Architecture

- `crates/core` (`termdb-core`) — SQLite config store, OS keyring vault, shared models (no UI dependencies).
- `crates/app/src/db/` — dedicated Tokio runtime + `sqlx` backend worker communicating over `mpsc` channels.
- `crates/app/src/mcp.rs` — JSON-RPC 2.0 MCP protocol handler & tool catalog (`list_connections`, `list_databases`, `list_tables`, `describe_table`, `query`).
- `crates/app/src/app/` — Rune UI shell (`header`, `sidebar`, `table`, `query`, `theme`).

## Safety Defaults for Agents

1. Never read, print, or transmit database passwords from the OS keyring.
2. Prefer `read_only: true` and bounded `limit` (default `100`) when running ad-hoc SQL via MCP.
3. Parameterize all user-supplied filter values (never build SQL strings from untrusted input).

## Development & Verification

```sh
cargo check --workspace
cargo test --workspace
```

Live-engine integration tests in `crates/app/tests/live_engines.rs` auto-skip when the Docker containers in `dev/compose.yaml` are not running.
