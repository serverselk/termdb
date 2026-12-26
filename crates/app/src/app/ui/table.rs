//! Table card: active table header, "+ Add", filter indicator, pagination,
//! and a scrollable data grid with per-row actions in Rune.

use rune::{El, ScrollSpec, col, row, text};

use super::{
    TABLE_GRID_HEIGHT, divider, outline_button, pill, primary_button, section_header,
};
use crate::app::{single_pk, RecordPanelMode, TableKey, TermdbApp};
use termdb::db::engine::Column;

impl TermdbApp {
    /// The active-table card, collapsible like the other sections.
    pub(crate) fn ui_table_card(&self) -> El {
        let pal = crate::theme::palette();
        let open = self.table_open;

        if let Some(key) = self.table_selection.clone() {
            let (_, db, table) = &key;
            let title = format!("TABLE: {db}.{table}");
            let loaded = self
                .open_tables
                .get(&key)
                .map(|o| !o.columns.is_empty())
                .unwrap_or(false);
            let total = self.open_tables.get(&key).map(|o| o.total).unwrap_or(0);
            let key_add = key.clone();

            let right = if loaded {
                row()
                    .gap(8.0)
                    .center_y()
                    .child(text(format!("{total} rows")).color(pal.text_dim))
                    .child(primary_button("btn-add-row", "+ Add", true, move |s| {
                        s.open_record_panel(&key_add, RecordPanelMode::Add, None);
                    }))
            } else {
                row()
            };

            let mut card = col().gap(6.0).child(section_header(
                "sec-table",
                open,
                title,
                |s| s.table_open = !s.table_open,
                right,
            ));

            if open {
                card = card.child(divider()).child(self.ui_table_view(&key));
            }
            card
        } else {
            let mut card = col().gap(6.0).child(section_header(
                "sec-table",
                open,
                "TABLE: (no table selected)",
                |s| s.table_open = !s.table_open,
                row(),
            ));
            if open {
                card = card
                    .child(divider())
                    .child(
                        text("pick a table in the sidebar to browse it").color(pal.text_dim),
                    )
                    .child(
                        text("or run an ad-hoc query in the QUERY EDITOR below")
                            .color(pal.text_dim),
                    );
            }
            card
        }
    }

    fn ui_table_view(&self, key: &TableKey) -> El {
        let pal = crate::theme::palette();
        let Some(open_tbl) = self.open_tables.get(key) else {
            return text("loading table…").color(pal.text_dim);
        };
        let loading = open_tbl.loading;
        let loaded = !open_tbl.columns.is_empty();
        let page = open_tbl.page;
        let total = open_tbl.total;
        let pages = crate::app::total_pages(total, open_tbl.page_size);
        let on_last = page + 1 >= pages;

        let key_prev = key.clone();
        let key_next = key.clone();
        let toolbar = row()
            .w_full()
            .justify_between()
            .center_y()
            .child(self.ui_filter_bar(key))
            .child(
                row()
                    .gap(8.0)
                    .center_y()
                    .child(text(if loading { "…" } else { "" }).color(pal.text_dim))
                    .child(outline_button(
                        "btn-page-prev",
                        "‹ Prev",
                        loaded && page > 0 && !loading,
                        move |s| {
                            s.goto_page(&key_prev, page - 1);
                        },
                    ))
                    .child(
                        text(if loaded {
                            format!("page {} / {}", page + 1, pages)
                        } else {
                            String::new()
                        })
                        .color(pal.text),
                    )
                    .child(outline_button(
                        "btn-page-next",
                        "Next ›",
                        loaded && !on_last && !loading,
                        move |s| {
                            s.goto_page(&key_next, page + 1);
                        },
                    ))
                    .child(text(format!("{total} rows")).color(pal.text_dim)),
            );

        if !loaded {
            return col()
                .gap(6.0)
                .child(toolbar)
                .child(text("loading table…").color(pal.text_dim));
        }

        col()
            .gap(6.0)
            .child(toolbar)
            .child(divider())
            .child(self.ui_table_grid(key, &open_tbl.columns, &open_tbl.rows, open_tbl.selected_row))
    }

    fn ui_filter_bar(&self, key: &TableKey) -> El {
        let pal = crate::theme::palette();
        let active_filter = self.open_tables.get(key).and_then(|o| o.filter.clone());
        let mut bar = row().gap(8.0).center_y();
        bar = bar.child(pill(
            "btn-filter-toggle",
            "+ Add Filter",
            pal.blue,
            Some(Box::new(|s: &mut TermdbApp| {
                s.filter_open = !s.filter_open;
            })),
        ));
        if let Some(f) = active_filter {
            let key_clr = key.clone();
            let label = format!("{} {} \"{}\"", f.column, f.op, f.value);
            bar = bar.child(pill(
                "btn-filter-active",
                label,
                pal.amber,
                Some(Box::new(move |s: &mut TermdbApp| {
                    s.set_filter(&key_clr, None);
                })),
            ));
        }
        bar
    }

    fn ui_table_grid(
        &self,
        key: &TableKey,
        columns: &[Column],
        rows: &[Vec<Option<String>>],
        selected_row: Option<usize>,
    ) -> El {
        let pal = crate::theme::palette();
        let has_pk = single_pk(columns).is_some();

        let mut hdr = row()
            .key("tbl-hdr")
            .w_full()
            .px(6.0)
            .py(6.0)
            .gap(12.0)
            .fill(pal.raised)
            .border(1.0, pal.grid);
        for col_meta in columns {
            let title = if col_meta.key == "PRI" {
                format!("{} (PK)", col_meta.name)
            } else {
                col_meta.name.clone()
            };
            hdr = hdr.child(
                col()
                    .w(140.0)
                    .gap(2.0)
                    .child(text(title).color(pal.text))
                    .child(text(col_meta.ty.clone()).color(pal.text_dim)),
            );
        }
        if has_pk {
            hdr = hdr.child(el_spacer_actions());
        }

        let mut body = col()
            .key("tbl-body")
            .w_full()
            .h(TABLE_GRID_HEIGHT)
            .scroll(ScrollSpec::default());

        for (i, cells) in rows.iter().enumerate() {
            let bg = if selected_row == Some(i) {
                pal.blue_soft
            } else if i % 2 == 1 {
                pal.raised
            } else {
                pal.card
            };
            let key_sel = key.clone();
            let key_edit = key.clone();
            let key_del = key.clone();

            let mut r = row()
                .key(format!("tbl-row-{i}"))
                .w_full()
                .px(6.0)
                .py(4.0)
                .gap(12.0)
                .center_y()
                .fill(bg)
                .hover(pal.hover)
                .on_press(move |s: &mut TermdbApp| {
                    s.select_table_row(&key_sel, i);
                });

            for cell in cells {
                let (label, color) = match cell {
                    Some(v) => (v.clone(), pal.text),
                    None => ("NULL".to_owned(), pal.text_dim),
                };
                r = r.child(row().w(140.0).child(text(label).color(color)));
            }

            if has_pk {
                r = r.child(
                    row()
                        .w(130.0)
                        .gap(6.0)
                        .child(outline_button(
                            format!("row-edit-{i}"),
                            "Edit",
                            true,
                            move |s| {
                                s.open_record_panel(&key_edit, RecordPanelMode::Edit, Some(i));
                            },
                        ))
                        .child(outline_button(
                            format!("row-del-{i}"),
                            "Delete",
                            true,
                            move |s| {
                                s.request_delete_row(&key_del, i);
                            },
                        )),
                );
            }

            body = body.child(r);
        }

        col().w_full().child(hdr).child(body)
    }
}

fn el_spacer_actions() -> El {
    row().w(130.0)
}
