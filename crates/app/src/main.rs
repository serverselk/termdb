//! termdb — a lightweight multi-engine database tool rendered with Rune.
//!
//! Run with no arguments to launch the GUI, `--mcp` to run the JSON-RPC 2.0
//! MCP server over stdio, or `connections list --json` for headless output.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod theme;

use app::TermdbApp;
use rune::{AppSpec, Tx};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(pos) = args.iter().position(|a| a == "--mcp-tcp") {
        let addr = args
            .get(pos + 1)
            .map(String::as_str)
            .unwrap_or("127.0.0.1:7777");
        if let Err(e) = termdb::mcp::serve_tcp(addr) {
            eprintln!("mcp tcp server error: {e}");
            std::process::exit(1);
        }
        return;
    }
    if args.iter().any(|a| a == "--mcp") {
        if let Err(e) = termdb::mcp::serve_stdio() {
            eprintln!("mcp server error: {e}");
            std::process::exit(1);
        }
        return;
    }

    if args.first().map(String::as_str) == Some("connections")
        && args.get(1).map(String::as_str) == Some("list")
    {
        let path = termdb_core::ConfigStore::default_path();
        match termdb_core::ConfigStore::open(&path).and_then(|s| s.list_connections()) {
            Ok(conns) => {
                let safe: Vec<serde_json::Value> = conns
                    .into_iter()
                    .map(|c| {
                        serde_json::json!({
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
                println!(
                    "{}",
                    serde_json::to_string_pretty(&safe).unwrap_or_else(|_| "[]".into())
                );
            }
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    rune::run(AppSpec::<TermdbApp> {
        min_size: Some((800.0, 500.0)),
        poll: Some(|app: &mut TermdbApp, _dt: f64, _tx: &mut Tx| app.poll()),
        ..AppSpec::new("termdb", (1200.0, 800.0), TermdbApp::new, app::view)
    });
}
