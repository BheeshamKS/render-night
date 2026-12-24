// Render Night - Multi-Selection Bulk Action Bar
// SPDX-License-Identifier: GPL-3.0-or-later

use blenderui::components::*;
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::{ParentElement, Styled};

use super::theme;
use super::AppView;
use crate::state::AppState;
use blenderui::window::Context;

pub fn render_bulk_bar(state: &AppState, cx: &Context<AppView>) -> blenderui::element::Div {
    let count = state.selected_job_ids.len();
    if count == 0 {
        return div();
    }

    // The bar wraps instead of overflowing: with the Job Settings drawer open
    // the queue column is narrow, and a single non-wrapping row pushed the last
    // buttons behind the drawer.
    div()
        .styled()
        .w_full()
        .min_w(px(0.0))
        .bg(theme::BG_PANEL_ALT)
        .border_1()
        .border_color(theme::ACCENT_BLUE)
        .rounded_md()
        .px(px(12.0))
        .py(px(6.0))
        .mb(px(8.0))
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .flex_none()
                .child(
                    span()
                        .text_sm()
                        .font_semibold()
                        .whitespace_nowrap()
                        .text_color(theme::TEXT_PRIMARY)
                        .child(format!("✓ {} job(s) selected", count)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_end()
                .gap(px(6.0))
                .flex_1()
                .min_w(px(0.0))
                .child(bulk_button("bulk-cycles", "Set Cycles", state, cx, |s| {
                    s.bulk_set_engine("CYCLES")
                }))
                .child(bulk_button("bulk-eevee", "Set EEVEE", state, cx, |s| {
                    s.bulk_set_engine("BLENDER_EEVEE_NEXT")
                }))
                .child(bulk_button(
                    "bulk-samples",
                    "Set Samples: 256",
                    state,
                    cx,
                    |s| s.bulk_set_samples(256),
                ))
                .child(bulk_button("bulk-res", "Set Res: 100%", state, cx, |s| {
                    s.bulk_set_resolution_percentage(100.0)
                }))
                .child(bulk_button(
                    "bulk-reset",
                    "Reset Overrides",
                    state,
                    cx,
                    |s| s.bulk_reset_overrides(),
                ))
                .child(bulk_button(
                    "bulk-remove",
                    "Remove Selected",
                    state,
                    cx,
                    |s| s.bulk_remove_with_undo(),
                ))
                .child(bulk_button("bulk-deselect", "Deselect", state, cx, |s| {
                    s.deselect_all()
                })),
        )
}

fn bulk_button(
    id: &'static str,
    label: &'static str,
    _state: &AppState,
    cx: &Context<AppView>,
    action: fn(&mut AppState),
) -> blenderui::element::Div {
    div()
        .flex_none()
        .child(
            Button()
                .id(id)
                .child(label)
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    action(&mut this.state);
                    cx.notify();
                })),
        )
}
