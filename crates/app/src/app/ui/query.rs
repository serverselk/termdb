//! Query-editor card, query history, and read-only results grid in Rune.

use rune::{Cx, El, ScrollSpec, col, row, text};

use super::{divider, outline_button, primary_button, section_header, RESULTS_GRID_HEIGHT};
use crate::app::TermdbApp;
use termdb::db::Request;

impl TermdbApp {
    /// Collapsible QUERY EDITOR card with a right-aligned ▶ RUN button.
    pub(crate) fn ui_query_card(&self, _cx: &mut Cx<TermdbApp>) -> El {
        let pal = crate::theme::palette();
        let open = self.query_open;
        let live = self
            .selected_id
            .map(|id| self.live.contains_key(&id))
            .unwrap_or(false);
        let run_enabled = live && !self.query_text.trim().is_empty();

        let right = primary_button("btn-run-query", "▶ RUN", run_enabled, |s| {
            s.run_query();
        });

        let mut card = col().gap(6.0).child(section_header(
            "sec-query",
            open,
            "QUERY EDITOR",
            |s| s.query_open = !s.query_open,
            right,
        ));

        if open {
            let preview = if self.query_text.trim().is_empty() {
                "SELECT * FROM table_name;".to_owned()
            } else {
                self.query_text.clone()
            };
            let preview_color = if self.query_text.trim().is_empty() {
                pal.text_dim
            } else {
                pal.text
            };
            card = card
                .child(divider())
                .child(
                    col()
                        .key("query-editor-box")
                        .w_full()
                        .min_h(96.0)
                        .padding(10.0)
                        .fill(pal.raised)
                        .border(1.0, pal.border_strong)
                        .child(text(preview).color(preview_color)),
                )
                .child(
                    text("ad-hoc SQL runs on the selected connection (results below)")
                        .color(pal.text_dim),
                );
        }
        card
    }

    /// Collapsible QUERY HISTORY card.
    pub(crate) fn ui_history_card(&self) -> El {
        let pal = crate::theme::palette();
        let open = self.history_open;

        let right = if !self.history.is_empty() {
            outline_button("btn-clear-history", "Clear", true, |s| {
                s.backend.send(Request::ClearHistory {});
            })
        } else {
            row()
        };

        let mut card = col().gap(6.0).child(section_header(
            "sec-history",
            open,
            "QUERY HISTORY",
            |s| s.history_open = !s.history_open,
            right,
        ));

        if open {
            card = card.child(divider());
            if self.history.is_empty() {
                card = card.child(text("No query history").color(pal.text_dim));
            } else {
                for (i, entry) in self.history.iter().enumerate() {
                    let sql = entry.sql.clone();
                    card = card.child(
                        row()
                            .key(format!("hist-{i}"))
                            .w_full()
                            .px(6.0)
                            .py(3.0)
                            .hover(pal.hover)
                            .focusable(true)
                            .on_press(move |s: &mut TermdbApp| {
                                s.query_text = sql.clone();
                                s.run_query();
                            })
                            .child(text(crate::app::short(&entry.sql)).color(pal.text)),
                    );
                }
            }
        }
        card
    }

    /// Collapsible RESULTS card: last query output + CSV/JSON export.
    pub(crate) fn ui_results_card(&self) -> El {
        let pal = crate::theme::palette();
        let open = self.results_open;

        let right = if let Some(state) = &self.query_state {
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text(format!(
                        "{} column(s) · {} row(s)",
                        state.columns.len(),
                        state.rows.len()
                    ))
                    .color(pal.text_dim),
                )
                .child(outline_button("btn-export-json", "JSON", true, |s| {
                    s.export_snapshot("json");
                }))
                .child(outline_button("btn-export-csv", "CSV", true, |s| {
                    s.export_snapshot("csv");
                }))
        } else {
            row()
        };

        let mut card = col().gap(6.0).child(section_header(
            "sec-results",
            open,
            "RESULTS",
            |s| s.results_open = !s.results_open,
            right,
        ));

        if open {
            card = card.child(divider());
            if let Some(state) = &self.query_state {
                card = card.child(ui_result_grid(&state.columns, &state.rows));
            } else {
                card = card.child(text("Execute a query to see results").color(pal.text_dim));
            }
        }
        card
    }
}

/// Read-only scrollable grid for ad-hoc query results.
fn ui_result_grid(columns: &[String], rows: &[Vec<Option<String>>]) -> El {
    let pal = crate::theme::palette();

    let mut hdr = row()
        .key("res-hdr")
        .w_full()
        .px(6.0)
        .py(4.0)
        .gap(12.0)
        .fill(pal.raised)
        .border(1.0, pal.grid);
    for name in columns {
        hdr = hdr.child(row().w(140.0).child(text(name.clone()).color(pal.text)));
    }

    let mut body = col()
        .key("res-body")
        .w_full()
        .h(RESULTS_GRID_HEIGHT)
        .scroll(ScrollSpec::default());
    for (i, cells) in rows.iter().enumerate() {
        let bg = if i % 2 == 1 { pal.raised } else { pal.card };
        let mut r = row()
            .key(format!("res-row-{i}"))
            .w_full()
            .px(6.0)
            .py(3.0)
            .gap(12.0)
            .fill(bg);
        for cell in cells {
            let (label, color) = match cell {
                Some(v) => (v.clone(), pal.text),
                None => ("NULL".to_owned(), pal.text_dim),
            };
            r = r.child(row().w(140.0).child(text(label).color(color)));
        }
        body = body.child(r);
    }

    col().w_full().child(hdr).child(body)
}
