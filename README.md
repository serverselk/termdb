# termdb

A lightweight, native multi-engine database client for **MySQL** and
**PostgreSQL** (with `SQLite` model/config support).

termdb is a fast, no-electron alternative to heavy DB GUIs: a single native
binary powered by **Rune** (`anomalyco/rune`), with all database work off the
UI thread and first-class MCP support for AI coding agents.

## Features

- **Multi-engine** — MySQL and PostgreSQL via `sqlx` with typed, prepared
  statements (no string-built SQL for user values).
- **Connection manager** — server config in a local SQLite store, passwords in
  the OS keyring (Secret Service / Keychain / DPAPI) with a chmod-0600
  plaintext fallback when no keyring is available.
- **Browse** — sidebar tree of connections → databases → tables, favorite
  stars, click-to-connect.
- **Data grid** — virtualized, resizable columns, pagination
  (25/50/100/200 per page), typed headers from `information_schema` describe
  (Field / Type / Null / Key / Default / Extra), stable primary-key ordering.
- **Filters** — `+ Add Filter` WHERE builder (column + operator + value, always
  parametrized).
- **Row editing** — add / edit / delete rows from centered dialogs, auto-increment
  & serial-aware, with delete confirmations.
- **SQL editor** — syntax-highlighted query editor with persistent history and
  CSV / JSON export via native save dialogs.
- **Live themes** — a dark slate theme by default; on Linux it follows your
  [Omarchy](https://omarchy.org/) theme and repaints when you switch
  (`omarchy theme set`). Fully read-only, safe fallback to the default palette,
  and a no-op on macOS/Windows.

## Requirements

- Rust (stable, 1.8x+) — `cargo`
- A display + GPU/windowing libraries on Linux (Wayland/X11 via **Rune**)

## Quick start

```sh
cargo build --release
cargo run
```

1. Click **+ NEW CONNECTION** in the top bar and save a MySQL/Postgres server.
2. Click the connection to connect, expand a database, pick a table.
3. Browse pages, add filters, edit rows, or run ad-hoc SQL in the **QUERY EDITOR**.

Passwords are stored in the OS keyring and never written into the UI log.

## AI Agent & MCP Support

`termdb` ships with a built-in JSON-RPC 2.0 MCP server and headless CLI mode:

```sh
termdb --mcp                         # stdio MCP server
termdb --mcp-tcp 127.0.0.1:7777      # loopback-only TCP MCP server
termdb connections list              # JSON list of saved connections (no passwords)
```

Environment variables for hardening MCP access:

- `TERMDB_MCP_TOKEN` — optional shared token required on `tools/call` (`params.token`).
- `TERMDB_MCP_READ_ONLY=1` — forces `read_only=true` server-side regardless of client input.
- `TERMDB_MCP_READ_TIMEOUT_SECS` — idle read timeout for TCP clients (default `300`).

All MCP `tools/call` requests are logged to `mcp-audit.jsonl` (mode `0600` on Unix) with SQL truncated on a UTF-8 character boundary. See [AGENTS.md](AGENTS.md) for agent safety defaults.

## Architecture

Rune runs on the UI thread and never touches the network. A dedicated thread
hosts a tokio runtime (sqlx pools); the two sides talk over `mpsc` channels
drained on each poll tick.

```
UI thread (Rune)  ──requests──▶  tokio runtime  ──sqlx──▶  MySQL / PostgreSQL
      ▲                             │
      └───────────── events / results ─┘
```

- `crates/app` — the native GUI (`src/app/ui/{header,sidebar,table,query}`),
  the backend worker (`src/db`), MCP server (`src/mcp.rs`), theme & Omarchy sync (`src/theme.rs`)
- `crates/core` — shared repos: `rusqlite` config store, `keyring` vault,
  models (no UI dependencies)

## Development

```sh
cargo build
cargo test             # unit + live-engine integration tests
cargo clippy --workspace --all-targets
cargo fmt --check
cargo run
```

Live-engine tests spin up containers via `dev/compose.yaml`
(Postgres on `:5433`, MySQL on `:3306`) and auto-skip with a note when a
container is unreachable:

```sh
docker compose -f dev/compose.yaml up -d
cargo test --workspace
```

### Project layout

```
crates/
  app/
    src/
      app.rs            # app state & event handling
      app/ui/           # header bar, sidebar, table, query/results cards
      db/               # backend worker + sqlx engine
      theme.rs          # palette + Omarchy ThemeWatcher
      export.rs         # CSV/JSON serializers (unit-tested)
      record.rs         # form defaults (unit-tested)
    tests/live_engines.rs
  core/                 # config store, vault, models
dev/compose.yaml        # local test databases
```

## Roadmap

- **Full live SQLite pool & more engines** (SQL Server, Oracle, CockroachDB…)
- **Interactive Rune text inputs** for the query editor, filters, and record modal
- **Live Backend execution** inside MCP `tools/call` (`list_databases`, `list_tables`, `describe_table`, `query`, `explain_query`)
- SSH tunnels, ERD view, and schema/DDL helpers

## Contributing

Open an issue or pull request. Keep changes focused and run the check list
above (`fmt`, `clippy`, `test`) before submitting.

## License

MIT — see [LICENSE](LICENSE).