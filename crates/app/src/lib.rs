//! termdb library crate: backend logic only (no egui), so tests and headless
//! tooling can exercise engines without a GUI.

pub mod db;
pub mod export;
pub mod mcp;
pub mod record;
