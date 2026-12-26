//! Top header bar, Settings modal, and Logs modal in Rune.

use rune::{El, ScrollSpec, col, row, text};

use super::{divider, icon_button, outline_button, primary_button};
use crate::app::{BackendStatus, TermdbApp};

pub(crate) fn ui_header_bar(_app: &TermdbApp) -> El {
    let pal = crate::theme::palette();
    let title = text("TERMDB").key("hdr-title").color(pal.text);
    let actions = row()
        .gap(8.0)
        .center_y()
        .child(icon_button("btn-settings", "⚙", |s| {
            s.show_settings = true;
        }))
        .child(primary_button(
            "btn-new-conn",
            "+ NEW CONNECTION",
            true,
            |s| {
                s.show_new_connection = true;
            },
        ));
    row()
        .key("header")
        .w_full()
        .h(48.0)
        .px(12.0)
        .justify_between()
        .center_y()
        .fill(pal.bg)
        .border(1.0, pal.grid)
        .child(title)
        .child(actions)
}

/// Settings modal overlay: config/store paths, vault kind, backend round-trip.
pub(crate) fn ui_settings_window(app: &TermdbApp) -> Option<El> {
    if !app.show_settings {
        return None;
    }
    let pal = crate::theme::palette();
    let backend_text = match &app.backend_status {
        BackendStatus::Starting => "starting…".to_owned(),
        BackendStatus::Ready {
            version,
            vault_kind,
            last_pong,
        } => {
            let mut s = format!("ready v{version} · {}", vault_kind.label());
            if let Some(pong) = last_pong {
                s.push_str(&format!(
                    " · last ping \"{}\": {}ms",
                    pong.payload, pong.latency_ms
                ));
            }
            s
        }
    };
    let ready = matches!(app.backend_status, BackendStatus::Ready { .. });

    let kv = |k: &'static str, label: &'static str, val: String| {
        row()
            .key(k)
            .w_full()
            .justify_between()
            .gap(12.0)
            .child(text(label).color(pal.text_dim))
            .child(text(val).color(pal.text))
    };

    let footer = row()
        .w_full()
        .justify_between()
        .center_y()
        .child(
            row()
                .gap(8.0)
                .child(outline_button("btn-ping", "Ping backend", ready, |s| {
                    s.backend.send(termdb::db::Request::Ping {
                        payload: "hello".into(),
                    });
                    s.push_log("ping sent".into());
                }))
                .child(outline_button("btn-logs", "Logs", true, |s| {
                    s.show_logs = true;
                })),
        )
        .child(outline_button("btn-settings-close", "Close", true, |s| {
            s.show_settings = false;
        }));

    let panel = col()
        .key("settings-modal")
        .w(520.0)
        .padding(16.0)
        .gap(10.0)
        .fill(pal.card)
        .border(1.0, pal.border_strong)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(text("Settings").color(pal.text))
                .child(icon_button("btn-settings-x", "×", |s| {
                    s.show_settings = false;
                })),
        )
        .child(divider())
        .child(kv(
            "cfg-path",
            "Config store",
            termdb_core::ConfigStore::default_path()
                .display()
                .to_string(),
        ))
        .child(kv(
            "cfg-count",
            "Saved connections",
            format!("{}", app.connections.len()),
        ))
        .child(kv("cfg-backend", "Backend", backend_text))
        .child(divider())
        .child(footer);

    Some(
        col()
            .key("settings-backdrop")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .center()
            .fill(pal.bg.alpha(0.75))
            .child(panel),
    )
}

/// Logs modal overlay, opened from Settings → Logs.
pub(crate) fn ui_logs_window(app: &TermdbApp) -> Option<El> {
    if !app.show_logs {
        return None;
    }
    let pal = crate::theme::palette();
    let mut lines = col()
        .key("logs-list")
        .w_full()
        .h(300.0)
        .gap(2.0)
        .scroll(ScrollSpec::stick_bottom());
    if app.log.is_empty() {
        lines = lines.child(text("no log entries").color(pal.text_dim));
    } else {
        for (i, line) in app.log.iter().enumerate() {
            lines = lines.child(text(line.clone()).key(format!("log-{i}")).color(pal.text));
        }
    }

    let panel = col()
        .key("logs-modal")
        .w(620.0)
        .padding(16.0)
        .gap(8.0)
        .fill(pal.card)
        .border(1.0, pal.border_strong)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(text(format!("Logs ({} entries)", app.log.len())).color(pal.text))
                .child(
                    row()
                        .gap(8.0)
                        .child(outline_button("btn-logs-clear", "Clear", true, |s| {
                            s.log.clear();
                        }))
                        .child(icon_button("btn-logs-x", "×", |s| {
                            s.show_logs = false;
                        })),
                ),
        )
        .child(divider())
        .child(lines);

    Some(
        col()
            .key("logs-backdrop")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .center()
            .fill(pal.bg.alpha(0.75))
            .child(panel),
    )
}
