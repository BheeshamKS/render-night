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

/// Quick Grade (Edit panel, branch `rn/grade-g0`) is not merged into this
/// base branch, so no Grade card is shown. The entry point is reserved in
/// [`AppState::open_converter`]'s docs and in docs/f4-tools.md.
pub const QUICK_GRADE_ENTRY_AVAILABLE: bool = false;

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
                        .child("Sequence Player, Converter and Presets Manager. Every card here has a working handler."),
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
                // Sequence Player
                .child(
                    render_tool_card(
                        "PLAY",
                        theme::ACCENT_BLUE,
                        "Sequence Player",
                        "Step and play a rendered frame sequence from any folder: decode pool, read-ahead ring buffer and RAM frame cache. Opens from History rows, finished job rows, the Preview dock and completion toasts too.",
                    )
                    .child(
                        Button()
                            .id("btn-open-sequence-player")
                            .child("Choose Frames Folder…")
                            .on_click(cx.listener(|this, _, _, cx| {
                                crate::trace_event!(
                                    "UI_EVENT",
                                    "click -> node: btn-open-sequence-player -> handler: prompt_sequence_folder [HANDLED]"
                                );
                                this.state.prompt_sequence_folder();
                                cx.notify();
                            })),
                    ),
                )
                // Converter (worker 4's converter, job kind `rn.f4-convert`)
                .child(
                    render_tool_card(
                        "CONVERT",
                        theme::ACCENT_ORANGE,
                        "Converter",
                        "Turn a rendered frame sequence into a video file. Routes through job kind rn.f4-convert; pick the frames folder to hand it to the converter.",
                    )
                    .child(
                        Button()
                            .id("btn-open-converter")
                            .child("Convert to Video…")
                            .on_click(cx.listener(|this, _, _, cx| {
                                crate::trace_event!(
                                    "UI_EVENT",
                                    "click -> node: btn-open-converter -> handler: open_converter [HANDLED]"
                                );
                                this.state.open_converter();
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
                        .child("View Frames")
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
