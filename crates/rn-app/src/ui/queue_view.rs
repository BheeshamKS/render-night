// Render Night - Main Queue View (List, Empty State, Bulk Bar, Drawer)
// SPDX-License-Identifier: GPL-3.0-or-later

use blenderui::components::*;
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::Context;
use blenderui::{ParentElement, Styled};

use super::bulk_bar::render_bulk_bar;
use super::job_editor::render_job_editor;
use super::job_row::render_job_row;
use super::preflight_banner::render_preflight_banner;
use super::splitter::vertical_divider;
use super::theme;
use super::AppView;
use crate::state::AppState;

pub fn render_queue_view(state: &AppState, cx: &Context<AppView>) -> blenderui::element::Div {
    let has_jobs = !state.queue_state.jobs.is_empty();
    let editing_job = state
        .editing_job_id
        .as_ref()
        .and_then(|id| state.queue_state.jobs.iter().find(|j| &j.id == id));
    let weak = cx.weak_entity();

    div()
        .styled()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .h_full()
        .flex()
        .flex_row()
        .overflow_hidden()
        // Center queue column
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .h_full()
                .p(px(14.0))
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(render_preflight_banner(state, cx))
                .child(render_tools_hint(state, cx))
                .child(render_bulk_bar(state, cx))
                .child(if !has_jobs {
                    div()
                        .w_full()
                        .flex_1()
                        .min_h(px(0.0))
                        .child(render_empty_drop_zone(cx))
                } else {
                    // Content-measured rows in a scroll column (no fixed-height
                    // uniform_list): a wrapped row or a scaled font can grow the
                    // row instead of being clipped.
                    div()
                        .id("queue-jobs-list")
                        .w_full()
                        .flex_1()
                        .min_h(px(0.0))
                        .min_w(px(0.0))
                        .overflow_y_scroll()
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .pb(px(4.0))
                                .children(
                                    state
                                        .queue_state
                                        .jobs
                                        .iter()
                                        .map(|job| render_job_row(job, state, weak)),
                                ),
                        )
                }),
        )
        // Slide-Over Job Editor Drawer (when a job is being edited)
        .child(if editing_job.is_some() {
            vertical_divider("splitter-job-drawer", "job_drawer_w", -1.0, cx)
        } else {
            div()
        })
        .child(if let Some(job) = editing_job {
            render_job_editor(job, state, cx)
        } else {
            div()
        })
}

/// First-run hint on the Queue screen: the Tools page holds the Sequence
/// Viewer (preview, grade, video export) and Render Presets Manager.
fn render_tools_hint(state: &AppState, cx: &Context<AppView>) -> blenderui::element::Div {
    if state.tools_hint_dismissed {
        return div();
    }
    div()
        .id("tools-hint")
        .styled()
        .w_full()
        .mb(px(8.0))
        .px(px(10.0))
        .py(px(6.0))
        .bg(theme::BG_PANEL_ALT)
        .border_1()
        .border_color(theme::ACCENT_BLUE)
        .rounded_sm()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            span()
                .text_xs()
                .text_color(theme::TEXT_SECONDARY)
                .child("New: open the Tools page for Sequence Viewer (player, color grade & export) and Render Presets Manager."),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(
                    Button()
                        .id("btn-open-tools-hint")
                        .child("Open Tools")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.set_nav_item(crate::state::NavItem::Tools);
                            cx.notify();
                        })),
                )
                .child(
                    Button()
                        .id("btn-dismiss-tools-hint")
                        .child("×")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.dismiss_tools_hint();
                            cx.notify();
                        })),
                ),
        )
}

fn render_empty_drop_zone(cx: &Context<AppView>) -> blenderui::element::Div {
    div()
        .styled()
        .w_full()
        .min_h(px(200.0))
        .bg(theme::BG_PANEL)
        .border_2()
        .border_dashed()
        .border_color(theme::BORDER_LIGHT)
        .rounded_lg()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .gap(px(12.0))
        // Clean vector icon for drop zone
        .child(
            div()
                .w(px(40.0))
                .h(px(32.0))
                .border_2()
                .border_color(theme::TEXT_MUTED)
                .rounded_sm()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(20.0))
                        .h(px(2.0))
                        .bg(theme::TEXT_MUTED)
                        .mb(px(3.0)),
                )
                .child(div().w(px(12.0)).h(px(2.0)).bg(theme::TEXT_MUTED)),
        )
        .child(
            span()
                .text_base()
                .font_semibold()
                .text_color(theme::TEXT_PRIMARY)
                .child("Add Blender projects to render"),
        )
        .child(
            span()
                .text_xs()
                .text_color(theme::TEXT_MUTED)
                .text_center()
                .child("Opens your system's file browser to pick .blend files"),
        )
        .child(
            div()
                .mt(px(8.0))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    Button()
                        .id("btn-browse-blend")
                        .child("Choose .blend files…")
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            crate::trace_event!(
                                "UI_EVENT",
                                "click -> node: btn-browse-blend -> handler: prompt_add_blend_files [HANDLED]",
                            );
                            this.state.prompt_add_blend_files();
                            cx.notify();
                        })),
                ),
        )
}
