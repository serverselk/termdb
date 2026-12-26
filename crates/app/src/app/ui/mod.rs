//! Reusable Rune widget "lego" (action buttons, pills, cards) plus the
//! assembly of the central workspace from the per-area modules.

pub(crate) mod header;
pub(crate) mod query;
pub(crate) mod sidebar;
pub(crate) mod table;

use rune::{Color, Cx, El, ScrollSpec, col, el, row, text};

use crate::app::TermdbApp;

/// Fixed heights for the scrollable grids inside the scrolling workspace.
pub(crate) const TABLE_GRID_HEIGHT: f32 = 420.0;
pub(crate) const RESULTS_GRID_HEIGHT: f32 = 260.0;

/// Blue primary action button ("+ NEW CONNECTION", "▶ RUN", "Save", "+ Add").
pub(crate) fn primary_button(
    key: impl Into<String>,
    label: impl Into<String>,
    enabled: bool,
    on_press: impl Fn(&mut TermdbApp) + 'static,
) -> El {
    let p = crate::theme::palette();
    let bg = if enabled { p.blue } else { p.raised };
    let fg = if enabled {
        Color::srgb(0xffffff)
    } else {
        p.text_dim
    };
    let border = if enabled { p.blue_dark } else { p.grid };
    let mut b = row()
        .key(key.into())
        .px(10.0)
        .py(5.0)
        .center()
        .fill(bg)
        .border(1.0, border)
        .child(text(label.into()).color(fg));
    if enabled {
        b = b.hover(p.blue_dark).focusable(true).on_press(on_press);
    }
    b
}

/// Outline/ghost button ("Settings", "Cancel", "Close", "Logs").
pub(crate) fn outline_button(
    key: impl Into<String>,
    label: impl Into<String>,
    enabled: bool,
    on_press: impl Fn(&mut TermdbApp) + 'static,
) -> El {
    let p = crate::theme::palette();
    let fg = if enabled { p.text } else { p.text_dim };
    let mut b = row()
        .key(key.into())
        .px(10.0)
        .py(4.0)
        .center()
        .fill(Color::srgba_u8(0, 0, 0, 0))
        .border(1.0, p.border_strong)
        .child(text(label.into()).color(fg));
    if enabled {
        b = b.hover(p.hover).focusable(true).on_press(on_press);
    }
    b
}

/// Borderless text button, mostly for inline chips.
pub(crate) fn ghost_button(
    key: impl Into<String>,
    label: impl Into<String>,
    color: Color,
    on_press: impl Fn(&mut TermdbApp) + 'static,
) -> El {
    let p = crate::theme::palette();
    row()
        .key(key.into())
        .px(4.0)
        .py(2.0)
        .center()
        .hover(p.hover)
        .focusable(true)
        .on_press(on_press)
        .child(text(label.into()).color(color))
}

/// Compact uniform icon button (× / 🗑 / ⚙).
pub(crate) fn icon_button(
    key: impl Into<String>,
    glyph: impl Into<String>,
    on_press: impl Fn(&mut TermdbApp) + 'static,
) -> El {
    let p = crate::theme::palette();
    row()
        .key(key.into())
        .px(6.0)
        .py(3.0)
        .center()
        .hover(p.hover)
        .focusable(true)
        .on_press(on_press)
        .child(text(glyph.into()).color(p.text))
}

/// Outlined tag pill ("MCP: Stopped", "+ Add Filter", active-filter chips).
pub(crate) fn pill(
    key: impl Into<String>,
    label: impl Into<String>,
    color: Color,
    on_press: Option<Box<dyn Fn(&mut TermdbApp) + 'static>>,
) -> El {
    let p = crate::theme::palette();
    let mut node = row()
        .key(key.into())
        .px(8.0)
        .py(3.0)
        .center()
        .border(1.0, p.border_strong)
        .child(text(label.into()).color(color));
    if let Some(handler) = on_press {
        node = node
            .hover(p.hover)
            .focusable(true)
            .on_press(move |s: &mut TermdbApp| handler(s));
    }
    node
}

/// Collapsible section header: `▾ TITLE` on the left, trailing widgets on the
/// right. Clicking the title toggles the section via `on_toggle`.
pub(crate) fn section_header(
    key: impl Into<String>,
    open: bool,
    title: impl Into<String>,
    on_toggle: impl Fn(&mut TermdbApp) + 'static,
    right: El,
) -> El {
    let p = crate::theme::palette();
    let arrow = if open { "▾" } else { "▸" };
    let k = key.into();
    let toggle = row()
        .key(format!("{k}-toggle"))
        .gap(6.0)
        .center_y()
        .hover(p.hover)
        .px(4.0)
        .py(2.0)
        .focusable(true)
        .on_press(on_toggle)
        .child(text(format!("{arrow} {}", title.into())).color(p.text));
    row()
        .key(format!("{k}-hdr"))
        .w_full()
        .justify_between()
        .center_y()
        .child(toggle)
        .child(right)
}

/// A framed card panel (card fill, hairline border).
pub(crate) fn card(key: impl Into<String>, body: El) -> El {
    let p = crate::theme::palette();
    col()
        .key(key.into())
        .w_full()
        .fill(p.card)
        .border(1.0, p.grid)
        .px(12.0)
        .py(8.0)
        .gap(6.0)
        .child(body)
}

/// A small colored status dot.
pub(crate) fn status_dot(color: Color) -> El {
    el().size(8.0, 8.0).radius(4.0).fill(color)
}

/// Thin horizontal divider.
pub(crate) fn divider() -> El {
    let p = crate::theme::palette();
    el().w_full().h(1.0).fill(p.grid)
}

/// The central workspace: a scrolling stack of cards.
pub(crate) fn workspace(app: &TermdbApp, cx: &mut Cx<TermdbApp>) -> El {
    col()
        .key("workspace")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .padding(10.0)
        .gap(10.0)
        .scroll(ScrollSpec::default())
        .child(card("card-table", app.ui_table_card()))
        .child(card("card-query", app.ui_query_card(cx)))
        .child(card("card-history", app.ui_history_card()))
        .child(card("card-results", app.ui_results_card()))
}
