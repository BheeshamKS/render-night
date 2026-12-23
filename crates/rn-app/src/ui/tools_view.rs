// Render Night - Creative & Production Tools View
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The card grid is driven by `crate::tool_kinds::TOOL_SPECS` so the grid and
// the handlers never drift apart. Worker 3's grid only needs to map over
// `TOOL_SPECS` and call `state.open_tool(spec.kind)`.

use blenderui::components::*;
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::Context;
use blenderui::{ParentElement, Styled};

use super::theme;
use crate::state::AppState;
use crate::tool_kinds::{ToolKind, TOOL_SPECS};
use crate::AppView;

pub fn render_tools_view(state: &AppState, cx: &Context<AppView>) -> blenderui::element::Div {
    let preset_count = state.presets.len();
    div()
        .styled()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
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
                .children(TOOL_SPECS.iter().map(|spec| {
                    let description = match spec.kind {
                        ToolKind::Presets => format!(
                            "{} {preset_count} preset(s) available.",
                            spec.description
                        ),
                        ToolKind::Converter => spec.description.to_string(),
                    };
                    let badge_color = match spec.kind {
                        ToolKind::Converter => theme::ACCENT_BLUE,
                        ToolKind::Presets => theme::ACCENT_GREEN,
                    };
                    let kind = spec.kind;
                    render_tool_card(spec.badge, badge_color, spec.title, &description).child(
                        Button()
                            .id(spec.button_id)
                            .child(spec.button_label)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                crate::trace_event!(
                                    "UI_EVENT",
                                    "click -> node: {} -> handler: open_tool({:?}) [HANDLED]",
                                    spec.button_id,
                                    kind
                                );
                                this.state.open_tool(kind);
                                cx.notify();
                            })),
                    )
                })),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme::TEXT_MUTED)
                .child("Not in this build: Sequence Player. See docs/KNOWN_LIMITATIONS.md."),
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
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .flex_1()
                .min_w(px(220.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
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
                        .min_w(px(0.0))
                        .child(description.to_string()),
                ),
        )
}
