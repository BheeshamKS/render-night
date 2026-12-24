// Render Night - Minimal Header Toolbar
// SPDX-License-Identifier: GPL-3.0-or-later

use blenderui::components::*;
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::Context;
use blenderui::{ParentElement, Styled};

use super::theme;
use super::tooltip::attach_tooltip;
use super::AppView;
use crate::state::{AppState, ModalState};
use rn_core::queue::QueueStatus;
use rn_core::schemas::queue_state::PostAction;

pub fn render_toolbar(state: &AppState, cx: &Context<AppView>) -> blenderui::element::Div {
    let warning_count = state
        .preflight_report
        .as_ref()
        .map(|r| r.warnings.len())
        .unwrap_or(0);

    let is_running = state.queue_status == QueueStatus::Running;
    let is_paused = state.queue_status == QueueStatus::Paused;
    let is_stopping = state.queue_status == QueueStatus::Stopping;
    let has_jobs = !state.queue_state.jobs.is_empty();

    let version_str = format!("v{}", env!("CARGO_PKG_VERSION"));

    div()
        .styled()
        .flex_none()
        .w_full()
        .min_h(px(44.0))
        .bg(theme::BG_HEADER)
        .border_b_1()
        .border_color(theme::BORDER)
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .px(px(14.0))
        .py(px(6.0))
        // Left section: App Brand + Primary Controls
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .flex_shrink_0()
                        .child(
                            span()
                                .text_sm()
                                .font_bold()
                                .whitespace_nowrap()
                                .text_color(theme::TEXT_PRIMARY)
                                .child("RENDER NIGHT"),
                        )
                        .child(
                            span()
                                .text_xs()
                                .whitespace_nowrap()
                                .px(px(4.0))
                                .py(px(1.0))
                                .rounded_sm()
                                .bg(theme::BG_PANEL_ALT)
                                .text_color(theme::TEXT_MUTED)
                                .child(version_str),
                        ),
                )
                .child(
                    div()
                        .h(px(18.0))
                        .w(px(1.0))
                        .bg(theme::BORDER_LIGHT)
                        .mx(px(4.0)),
                )
                .child(
                    Button()
                        .id("btn-add-blend")
                        .child("+ Add .blend")
                        .on_click(cx.listener(|this, _, _, cx| {
                            crate::trace_event!(
                                "UI_EVENT",
                                "click -> node: btn-add-blend -> handler: prompt_add_blend_files [HANDLED]"
                            );
                            this.state.prompt_add_blend_files();
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .child(if is_running {
                            Button()
                                .id("btn-pause-queue")
                                .child("|| Pause")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    crate::trace_event!(
                                        "UI_EVENT",
                                        "click -> node: btn-pause-queue -> handler: pause_queue [HANDLED]"
                                    );
                                    this.state.pause_queue();
                                    cx.notify();
                                }))
                        } else if is_paused {
                            Button()
                                .id("btn-resume-queue")
                                .child("▶ Resume")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    crate::trace_event!(
                                        "UI_EVENT",
                                        "click -> node: btn-resume-queue -> handler: start_queue [HANDLED]"
                                    );
                                    this.state.start_queue();
                                    cx.notify();
                                }))
                        } else if is_stopping {
                            Button()
                                .id("btn-queue-stopping")
                                .child("Stopping…")
                        } else {
                            // An empty queue shows a disabled Start button. The
                            // tooltip says why, instead of a click that does
                            // nothing.
                            let start_btn = Button()
                                .id("btn-start-queue")
                                .child("▶ Start Queue")
                                .disabled(!has_jobs)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    crate::trace_event!(
                                        "UI_EVENT",
                                        "click -> node: btn-start-queue -> handler: start_queue [HANDLED]"
                                    );
                                    this.state.start_queue();
                                    cx.notify();
                                }));
                            div().flex_none().child(attach_tooltip(
                                div().id("btn-start-queue-wrap").child(start_btn),
                                cx.weak_entity(),
                                "btn-start-queue-wrap",
                                if has_jobs {
                                    "Start rendering the queue"
                                } else {
                                    "Add at least one .blend file to start"
                                },
                            ))
                        })
                        .child(if is_running || is_paused {
                            Button()
                                .id("btn-stop-queue")
                                .child("Stop")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    crate::trace_event!(
                                        "UI_EVENT",
                                        "click -> node: btn-stop-queue -> handler: stop_queue [HANDLED]"
                                    );
                                    this.state.stop_queue();
                                    cx.notify();
                                }))
                        } else {
                            div()
                        }),
                ),
        )
        // Right section: When finished + Warning indicators + Overflow
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            span()
                                .text_xs()
                                .whitespace_nowrap()
                                .text_color(theme::TEXT_MUTED)
                                .child("When finished:"),
                        )
                        .child(
                            Dropdown()
                                .id("dropdown-when-finished")
                                .on_change(cx.listener(
                                    |this, e: &blenderui::events::ChangeEvent, _, cx| {
                                        let action = match e.value.as_str() {
                                            "sleep" => PostAction::Sleep,
                                            "hibernate" => PostAction::Hibernate,
                                            "shutdown" => PostAction::Shutdown,
                                            "restart" => PostAction::Restart,
                                            "close_app" => PostAction::CloseApp,
                                            _ => PostAction::None,
                                        };
                                        this.state.set_when_finished(action);
                                        cx.notify();
                                    },
                                ))
                                .child(
                                    option()
                                        .value("none")
                                        .selected(state.when_finished == PostAction::None)
                                        .child("Do nothing"),
                                )
                                .child(
                                    option()
                                        .value("sleep")
                                        .selected(state.when_finished == PostAction::Sleep)
                                        .child("Sleep"),
                                )
                                .child(
                                    option()
                                        .value("hibernate")
                                        .selected(state.when_finished == PostAction::Hibernate)
                                        .child("Hibernate"),
                                )
                                .child(
                                    option()
                                        .value("shutdown")
                                        .selected(state.when_finished == PostAction::Shutdown)
                                        .child("Shutdown"),
                                )
                                .child(
                                    option()
                                        .value("restart")
                                        .selected(state.when_finished == PostAction::Restart)
                                        .child("Restart"),
                                )
                                .child(
                                    option()
                                        .value("close_app")
                                        .selected(state.when_finished == PostAction::CloseApp)
                                        .child("Close App"),
                                ),
                        ),
                )
                .child(if warning_count > 0 {
                    // A real control: it shows the Queue and opens the
                    // preflight warnings banner.
                    attach_tooltip(
                        div()
                            .id("btn-warnings-chip")
                            .cursor_pointer()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.0))
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded_sm()
                            .bg(theme::WARNING_BG)
                            .border_1()
                            .border_color(theme::WARNING_BORDER)
                            .child(
                                span()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(theme::WARNING_TEXT)
                                    .child(format!("! {} warnings", warning_count)),
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                crate::trace_event!(
                                    "UI_EVENT",
                                    "click -> node: btn-warnings-chip -> handler: open_topbar_warnings [HANDLED]"
                                );
                                this.state.open_topbar_warnings();
                                cx.notify();
                            })),
                        cx.weak_entity(),
                        "btn-warnings-chip",
                        "Show pre-flight warnings in the Queue",
                    )
                } else {
                    div()
                })
                .child(attach_tooltip(
                    div()
                        .id("btn-overflow-menu")
                        .styled()
                        .w(px(28.0))
                        .h(px(28.0))
                        .rounded_sm()
                        .bg(theme::BG_PANEL_ALT)
                        .border_1()
                        .border_color(theme::BORDER)
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(3.0))
                        .cursor_pointer()
                        .child(div().size(px(3.0)).rounded_full().bg(theme::TEXT_PRIMARY))
                        .child(div().size(px(3.0)).rounded_full().bg(theme::TEXT_PRIMARY))
                        .child(div().size(px(3.0)).rounded_full().bg(theme::TEXT_PRIMARY))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.active_modal = Some(ModalState::ShortcutsCheatSheet);
                            cx.notify();
                        })),
                    cx.weak_entity(),
                    "btn-overflow-menu",
                    "Keyboard shortcuts (?)",
                )),
        )
}
