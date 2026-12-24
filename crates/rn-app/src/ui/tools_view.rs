// Render Night - Creative & Production Tools View
// SPDX-License-Identifier: GPL-3.0-or-later

use blenderui::components::*;
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::Context;
use blenderui::{ParentElement, Styled};

use super::theme;
use crate::state::AppState;
use crate::AppView;

pub fn render_tools_view(state: &AppState, cx: &Context<AppView>) -> blenderui::element::Div {
    let preset_count = state.presets.len();
    let last_frames = state
        .last_frames_dir
        .as_ref()
        .map(|d| d.display().to_string());

    div()
        .styled()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .p(px(20.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .overflow_y_scroll()
        // Header
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_lg()
                        .font_bold()
                        .text_color(theme::TEXT_PRIMARY)
                        .child("Tools"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::TEXT_MUTED)
                        .child("Sequence Viewer (view, grade, convert and video export in one place) and Render Presets Manager. Every card here has a working handler."),
                ),
        )
        // Card grid: wraps to as many columns as the window fits.
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(14.0))
                // Sequence Viewer: one tool for viewing, grading, converting
                // and video export.
                .child(
                    render_tool_card(
                        "VIEW",
                        theme::ACCENT_BLUE_LIGHT,
                        "Sequence Viewer",
                        "Open a rendered frame sequence or video: timeline, transport, graded preview, LightCraft grade panel, and export to graded frames or a video (ffmpeg). Source frames are never modified; settings stay in a sidecar under .rn-grade/.",
                    )
                    .child(
                        Button()
                            .id("btn-open-sequence")
                            .child("Open Sequence…")
                            .on_click(cx.listener(|this, _, _, cx| {
                                crate::trace_event!(
                                    "UI_EVENT",
                                    "click -> node: btn-open-sequence -> handler: prompt_sequence_folder [HANDLED]"
                                );
                                this.state.prompt_sequence_folder();
                                cx.notify();
                            })),
                    ),
                )
                // Render Presets Manager
                .child(
                    render_tool_card(
                        "PROFILES",
                        theme::ACCENT_GREEN,
                        "Render Presets Manager",
                        &format!(
                            "Create, export and import reusable override profiles across scenes, and copy overrides between jobs with engine compatibility checks. {preset_count} preset(s) available."
                        ),
                    )
                    .child(
                        Button()
                            .id("btn-open-presets")
                            .child("Manage Presets")
                            .on_click(cx.listener(|this, _, _, cx| {
                                crate::trace_event!(
                                    "UI_EVENT",
                                    "click -> node: btn-open-presets -> handler: open_presets_manager [HANDLED]"
                                );
                                this.state.open_presets_manager();
                                cx.notify();
                            })),
                    ),
                ),
        )
        .child(if let Some(dir) = last_frames {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::TEXT_SECONDARY)
                        .child(format!("Last finished render: {dir}")),
                )
                .child(
                    Button()
                        .id("btn-tools-view-last-frames")
                        .child("View Sequence")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(d) = this.state.last_frames_dir.clone() {
                                this.state.open_sequence_folder(&d);
                            }
                            cx.notify();
                        })),
                )
        } else {
            div()
        })
}

fn render_tool_card(
    badge: &'static str,
    badge_color: blenderui::color::Rgba,
    title: &'static str,
    description: &str,
) -> blenderui::element::Div {
    div()
        .styled()
        .w(px(400.0))
        .min_h(px(150.0))
        .bg(theme::BG_PANEL)
        .rounded_md()
        .border_1()
        .border_color(theme::BORDER)
        .p(px(16.0))
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded_xs()
                                .bg(badge_color)
                                .text_color(theme::TEXT_PRIMARY)
                                .text_xs()
                                .font_bold()
                                .child(badge),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_bold()
                                .text_color(theme::TEXT_PRIMARY)
                                .child(title),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::TEXT_SECONDARY)
                        .child(description.to_string()),
                ),
        )
}
