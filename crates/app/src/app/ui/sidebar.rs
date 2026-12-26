//! Left sidebar: connections list, favorites, database/table tree, bottom
//! MCP dock, and the new-connection modal (opened from the header).

use rune::{El, ScrollSpec, col, row, text};

use super::{divider, ghost_button, icon_button, outline_button, pill, primary_button, status_dot};
use crate::app::{TableKey, TermdbApp};
use termdb::db::Request;
use termdb_core::Engine;

pub(crate) fn ui_sidebar(app: &TermdbApp) -> El {
    let pal = crate::theme::palette();

    let scroll_body = col()
        .key("sidebar-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(10.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .gap(4.0)
                .child(text("CONNECTIONS").color(pal.text_dim))
                .child(ui_connection_list(app)),
        )
        .child(
            col()
                .gap(4.0)
                .child(text("FAVORITES").color(pal.text_dim))
                .child(ui_favorites_section(app)),
        )
        .child(
            col()
                .gap(4.0)
                .child(text("DATABASES").color(pal.text_dim))
                .child(ui_database_tree(app)),
        );

    let dock = row()
        .key("sidebar-dock")
        .w_full()
        .py(8.0)
        .center()
        .border(1.0, pal.grid)
        .child(pill("mcp-pill", "MCP: Stopped", pal.text_dim, None));

    col()
        .key("sidebar")
        .w(264.0)
        .h_full()
        .fill(pal.bg)
        .border(1.0, pal.grid)
        .child(scroll_body)
        .child(dock)
}

fn ui_connection_list(app: &TermdbApp) -> El {
    let pal = crate::theme::palette();
    if app.connections.is_empty() {
        return col()
            .gap(2.0)
            .child(text("no saved connections").color(pal.text_dim))
            .child(text("use \"+ NEW CONNECTION\" above").color(pal.text_dim));
    }

    let mut list = col().gap(2.0);
    for cfg in &app.connections {
        let Some(id) = cfg.id else {
            continue;
        };
        let connected = app.live.contains_key(&id);
        let connecting = app.live.get(&id).map(|l| l.connecting).unwrap_or(false);
        let selected = app.selected_id == Some(id);
        let name = cfg.name.clone();
        let name_del = name.clone();
        let dot_color = if connecting {
            pal.amber
        } else if connected {
            pal.green
        } else {
            pal.border_strong
        };
        let bg = if selected { pal.blue_soft } else { pal.bg };

        let mut actions = row().gap(2.0).center_y();
        if connected {
            actions = actions.child(icon_button(format!("conn-disc-{id}"), "×", move |s| {
                s.backend.send(Request::Disconnect { conn_id: id });
            }));
        }
        actions = actions.child(icon_button(format!("conn-del-{id}"), "🗑", move |s| {
            s.request_delete_connection(id, &name_del);
        }));

        let item = row()
            .key(format!("conn-{id}"))
            .w_full()
            .px(6.0)
            .py(4.0)
            .justify_between()
            .center_y()
            .fill(bg)
            .hover(pal.hover)
            .child(
                row()
                    .gap(6.0)
                    .center_y()
                    .grow(1.0)
                    .focusable(true)
                    .on_press(move |s: &mut TermdbApp| {
                        s.selected_id = Some(id);
                        let is_live = s.live.contains_key(&id);
                        let is_conn = s.live.get(&id).map(|l| l.connecting).unwrap_or(false);
                        if !is_live && !is_conn {
                            s.connect_to(id);
                        }
                    })
                    .child(status_dot(dot_color))
                    .child(text(name).color(pal.text)),
            )
            .child(actions);

        list = list.child(item);
    }
    list
}

fn ui_favorites_section(app: &TermdbApp) -> El {
    let pal = crate::theme::palette();
    if app.favorites.is_empty() {
        return text("no favourites — star a table below").color(pal.text_dim);
    }

    let mut list = col().gap(2.0);
    for key in &app.favorites {
        let key_open: TableKey = key.clone();
        let key_unstar: TableKey = key.clone();
        let active = app.table_selection.as_ref() == Some(key);
        let bg = if active { pal.blue_soft } else { pal.bg };
        let label = format!("{}.{}", key.1, key.2);
        let item = row()
            .key(format!("fav-{}-{}-{}", key.0, key.1, key.2))
            .w_full()
            .px(6.0)
            .py(3.0)
            .justify_between()
            .center_y()
            .fill(bg)
            .hover(pal.hover)
            .child(
                row()
                    .grow(1.0)
                    .focusable(true)
                    .on_press(move |s: &mut TermdbApp| {
                        s.open_table(key_open.clone());
                    })
                    .child(text(label).color(pal.text)),
            )
            .child(ghost_button(
                format!("fav-star-{}-{}-{}", key.0, key.1, key.2),
                "★",
                pal.amber,
                move |s| {
                    s.toggle_favorite(key_unstar.clone());
                },
            ));
        list = list.child(item);
    }
    list
}

fn ui_database_tree(app: &TermdbApp) -> El {
    let pal = crate::theme::palette();
    if app.live.is_empty() {
        return text("connect to a server to browse databases").color(pal.text_dim);
    }

    let mut tree = col().gap(6.0);
    for (&conn_id, live) in &app.live {
        if live.connecting || live.databases.is_empty() {
            continue;
        }
        for db in &live.databases {
            let db_name = db.clone();
            let db_click = db.clone();
            let expanded = live.selected_database.as_deref() == Some(db.as_str());
            let tables = live.tables.get(db);
            let loading = live.loading_tables.contains(db);
            let arrow = if expanded { "▾" } else { "▸" };

            let header = row()
                .key(format!("db-{conn_id}-{db}"))
                .w_full()
                .px(4.0)
                .py(3.0)
                .gap(6.0)
                .center_y()
                .hover(pal.hover)
                .focusable(true)
                .on_press(move |s: &mut TermdbApp| {
                    if let Some(l) = s.live.get_mut(&conn_id) {
                        if l.selected_database.as_deref() == Some(db_click.as_str()) {
                            l.selected_database = None;
                        } else {
                            l.selected_database = Some(db_click.clone());
                            if !l.tables.contains_key(&db_click)
                                && !l.loading_tables.contains(&db_click)
                            {
                                l.loading_tables.insert(db_click.clone());
                                s.backend.send(Request::ListTables {
                                    conn_id,
                                    database: db_click.clone(),
                                });
                            }
                        }
                    }
                })
                .child(text(format!("{arrow} {db_name}")).color(pal.text));

            let mut node = col().gap(2.0).child(header);
            if expanded {
                let mut children = col().pl(14.0).gap(2.0);
                if let Some(ts) = tables {
                    for table in ts {
                        let key = (conn_id, db.clone(), table.clone());
                        let key_open = key.clone();
                        let key_star = key.clone();
                        let active = live.selected_table.as_deref() == Some(table.as_str())
                            && live.selected_database.as_deref() == Some(db.as_str());
                        let starred = app.favorites.contains(&key);
                        let bg = if active { pal.blue_soft } else { pal.bg };
                        let star_glyph = if starred { "★" } else { "☆" };
                        let star_color = if starred { pal.amber } else { pal.text_dim };

                        children = children.child(
                            row()
                                .key(format!("tbl-{conn_id}-{db}-{table}"))
                                .w_full()
                                .px(6.0)
                                .py(2.0)
                                .justify_between()
                                .center_y()
                                .fill(bg)
                                .hover(pal.hover)
                                .child(
                                    row()
                                        .grow(1.0)
                                        .focusable(true)
                                        .on_press(move |s: &mut TermdbApp| {
                                            s.open_table(key_open.clone());
                                        })
                                        .child(text(table.clone()).color(pal.text)),
                                )
                                .child(ghost_button(
                                    format!("star-{conn_id}-{db}-{table}"),
                                    star_glyph,
                                    star_color,
                                    move |s| {
                                        s.toggle_favorite(key_star.clone());
                                    },
                                )),
                        );
                    }
                } else if loading {
                    children = children.child(text("loading…").color(pal.text_dim));
                } else {
                    children = children.child(text("click to load").color(pal.text_dim));
                }
                node = node.child(children);
            }
            tree = tree.child(node);
        }
    }
    tree
}

/// New-connection modal overlay (opened from the header "+ NEW CONNECTION").
pub(crate) fn ui_new_connection_window(app: &TermdbApp) -> Option<El> {
    if !app.show_new_connection {
        return None;
    }
    let pal = crate::theme::palette();
    let engine_row = row()
        .w_full()
        .justify_between()
        .center_y()
        .child(text("Engine").color(pal.text_dim))
        .child(
            row()
                .gap(6.0)
                .child(outline_button(
                    "conn-eng-pg",
                    if app.form.engine == Engine::Postgres {
                        "● PostgreSQL"
                    } else {
                        "PostgreSQL"
                    },
                    true,
                    |s| {
                        s.form.engine = Engine::Postgres;
                        s.form.port = Engine::Postgres.default_port();
                    },
                ))
                .child(outline_button(
                    "conn-eng-my",
                    if app.form.engine == Engine::Mysql {
                        "● MySQL"
                    } else {
                        "MySQL"
                    },
                    true,
                    |s| {
                        s.form.engine = Engine::Mysql;
                        s.form.port = Engine::Mysql.default_port();
                    },
                )),
        );

    let field_row = |label: &'static str, value: &str| {
        row()
            .w_full()
            .justify_between()
            .center_y()
            .gap(12.0)
            .child(text(label).color(pal.text_dim))
            .child(
                row()
                    .w(260.0)
                    .px(8.0)
                    .py(4.0)
                    .fill(pal.raised)
                    .border(1.0, pal.border_strong)
                    .child(text(if value.is_empty() { "—" } else { value }).color(pal.text)),
            )
    };

    let problem = app.form.first_problem();
    let can_save = !app.saving && problem.is_none();

    let mut panel = col()
        .key("new-conn-modal")
        .w(460.0)
        .padding(16.0)
        .gap(8.0)
        .fill(pal.card)
        .border(1.0, pal.border_strong)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(text("New Connection").color(pal.text))
                .child(icon_button("btn-new-conn-x", "×", |s| {
                    s.show_new_connection = false;
                })),
        )
        .child(divider())
        .child(field_row("Name", &app.form.name))
        .child(engine_row)
        .child(field_row("Host", &app.form.host))
        .child(field_row("Port", &app.form.port.to_string()))
        .child(field_row("Username", &app.form.username))
        .child(field_row(
            "Password",
            if app.form.password.is_empty() {
                ""
            } else {
                "••••••••"
            },
        ))
        .child(field_row("Database", &app.form.database));

    if let Some(err) = problem {
        panel = panel.child(text(err).color(pal.red));
    }

    panel = panel.child(divider()).child(
        row()
            .w_full()
            .justify_between()
            .child(outline_button("btn-conn-cancel", "Cancel", true, |s| {
                s.show_new_connection = false;
            }))
            .child(primary_button(
                "btn-conn-save",
                "Save connection",
                can_save,
                |s| {
                    s.save_form();
                },
            )),
    );

    Some(
        col()
            .key("new-conn-backdrop")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .center()
            .fill(pal.bg.alpha(0.75))
            .child(panel),
    )
}
