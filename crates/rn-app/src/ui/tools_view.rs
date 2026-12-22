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
    div()
        .styled()
        .flex_1()
        .h_full()
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(20.0))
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
                        .child("Production Tools"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::TEXT_MUTED)
                        .child("Only tools that work in this build are listed here. Everything else is in docs/KNOWN_LIMITATIONS.md."),
                ),
        )
        // Cards Grid
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                // Quick Grade Edit panel: non-destructive LightCraft grading.
                .child(
                    render_tool_card(
                        "GRADE",
                        theme::ACCENT_BLUE_LIGHT,
                        "Quick Grade",
                        "Grade a sequence folder in the Edit panel: presets, curves, wheels, mixer, clipping, before/after and A/B versions. Source frames are never modified; settings stay in a sidecar under .rn-grade/.",
                    )
                    .child(
                        Button()
                            .id("btn-open-grade")
                            .child("Open Folder...")
                            .on_click(cx.listener(|this, _, _, cx| {
                                crate::trace_event!(
                                    "UI_EVENT",
                                    "click -> node: btn-open-grade -> handler: prompt_grade_folder [HANDLED]"
                                );
                                this.state.prompt_grade_folder();
                                cx.notify();
                            })),
                    ),
                )
                // Render Presets Manager: a real modal with real presets.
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
        .child(
            div()
                .text_xs()
                .text_color(theme::TEXT_MUTED)
                .child("Not in this build: Sequence Player and Format/Proxy Converter. See docs/KNOWN_LIMITATIONS.md."),
        )
}

fn render_tool_card(
    badge: &'static str,
    badge_color: blenderui::color::Rgba,
    title: &'static str,
    description: &str,
) -> blenderui::element::Div {
    div()
        .styled()
        .w_full()
        .bg(theme::BG_PANEL)
        .rounded_md()
        .border_1()
        .border_color(theme::BORDER)
        .p(px(18.0))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(24.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .flex_1()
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
                        .max_w(px(680.0))
                        .child(description.to_string()),
                ),
        )
}
