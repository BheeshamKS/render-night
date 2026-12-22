// Render Night - Floating Toast Notifications with Actions and Undo
// SPDX-License-Identifier: GPL-3.0-or-later

use blenderui::components::*;
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::Context;
use blenderui::{ParentElement, Styled};

use super::theme;
use super::AppView;
use crate::state::{AppState, ToastActionKind};

/// Toast widget with action buttons, Undo and close.
///
/// Worker 2 owns the final toast widget (auto-dismiss timer, stack limit,
/// repaint on timer). This renderer exposes the same state hooks that widget
/// consumes: `state.toasts` with `actions`, `state.apply_toast_action`,
/// `state.dismiss_toast` and `state.undo_removal`.
pub fn render_toasts(state: &AppState, cx: &Context<AppView>) -> blenderui::element::Div {
    if state.toasts.is_empty() {
        return div();
    }

    div()
        .styled()
        .absolute()
        .z_index(40)
        .bottom(px(45.0))
        .right(px(20.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .children(state.toasts.iter().map(|toast| {
            let has_undo = toast.undo_jobs.is_some();
            let toast_id = toast.id.clone();

            div()
                .id(format!("toast-{}", toast.id))
                .p(px(12.0))
                .min_w(px(280.0))
                .max_w(px(460.0))
                .bg(theme::BG_PANEL)
                .rounded_md()
                .border_1()
                .border_color(theme::ACCENT_BLUE)
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::TEXT_PRIMARY)
                                .child(toast.message.clone()),
                        )
                        .child({
                            let close_id = toast_id.clone();
                            Button()
                                .id(format!("btn-toast-close-{}", toast.id))
                                .child("×")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.dismiss_toast(&close_id);
                                    cx.notify();
                                }))
                        }),
                )
                .child(if !toast.actions.is_empty() || has_undo {
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .children(toast.actions.iter().enumerate().map(|(idx, action)| {
                            let action_c = action.clone();
                            let action_id = match &action.kind {
                                ToastActionKind::OpenFolder(_) => "btn-toast-open-folder",
                                ToastActionKind::ViewFrames(_) => "btn-toast-view-frames",
                                ToastActionKind::ConvertToVideo(_) => "btn-toast-convert",
                            };
                            Button()
                                .id(format!("{}-{}", action_id, idx))
                                .child(action.label.clone())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    crate::trace_event!(
                                        "UI_EVENT",
                                        "click -> toast action '{}' [HANDLED]",
                                        action_c.label
                                    );
                                    this.state.apply_toast_action(&action_c);
                                    cx.notify();
                                }))
                        }))
                        .child(if has_undo {
                            let toast_id = toast_id.clone();
                            Button()
                                .id(format!("btn-toast-undo-{}", toast.id))
                                .child("Undo")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.undo_removal(&toast_id);
                                    cx.notify();
                                }))
                        } else {
                            div()
                        })
                } else {
                    div()
                })
        }))
}
