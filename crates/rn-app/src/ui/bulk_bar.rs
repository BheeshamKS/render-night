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

    div()
        .styled()
        .w_full()
        .bg(theme::BG_PANEL_ALT)
        .border_1()
        .border_color(theme::ACCENT_BLUE)
        .rounded_md()
        .px(px(12.0))
        .py(px(6.0))
        .mb(px(8.0))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            div().flex().flex_row().items_center().gap(px(8.0)).child(
                span()
                    .text_sm()
                    .font_semibold()
                    .text_color(theme::TEXT_PRIMARY)
                    .child(format!("✓ {} job(s) selected", count)),
            ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(
                    Button()
                        .id("bulk-cycles")
                        .child("Set Cycles")
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            this.state.bulk_set_engine("CYCLES");
                            cx.notify();
                        })),
                )
                .child(
                    Button()
                        .id("bulk-eevee")
                        .child("Set EEVEE")
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            this.state.bulk_set_engine("BLENDER_EEVEE_NEXT");
                            cx.notify();
                        })),
                )
                .child(
                    Button()
                        .id("bulk-samples")
                        .child("Samples: 256")
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            this.state.bulk_set_samples(256);
                            cx.notify();
                        })),
                )
                .child(
                    Button()
                        .id("bulk-res")
                        .child("Res: 100%")
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            this.state.bulk_set_resolution_percentage(100.0);
                            cx.notify();
                        })),
                )
                .child(
                    Button()
                        .id("bulk-reset")
                        .child("Reset Overrides")
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            this.state.bulk_reset_overrides();
                            cx.notify();
                        })),
                )
                .child(
                    Button()
                        .id("bulk-remove")
                        .child("Remove Selected")
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            this.state.bulk_remove_with_undo();
                            cx.notify();
                        })),
                )
                .child(
                    Button()
                        .id("bulk-deselect")
                        .child("Deselect")
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            this.state.deselect_all();
                            cx.notify();
                        })),
                ),
        )
}
