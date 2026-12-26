//! termdb — a lightweight multi-engine database tool rendered with Rune.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod theme;

use app::TermdbApp;
use rune::{AppSpec, Tx};

fn main() {
    rune::run(AppSpec::<TermdbApp> {
        min_size: Some((800.0, 500.0)),
        poll: Some(|app: &mut TermdbApp, _dt: f64, _tx: &mut Tx| app.poll()),
        ..AppSpec::new("termdb", (1200.0, 800.0), TermdbApp::new, app::view)
    });
}
