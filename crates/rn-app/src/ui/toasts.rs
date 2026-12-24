// Render Night - Floating Toast Notifications with Undo
// SPDX-License-Identifier: GPL-3.0-or-later

use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::Context;
use blenderui::{ParentElement, Styled};

use super::theme;
use super::AppView;
use crate::state::{AppState, ToastNotification, ToastSeverity, VISIBLE_TOASTS};

/// Width of the top-center toast column; the stack is centered on it.
/// BUI 0.5.1 repaints the bounding box of an absolutely positioned overlay
/// from the window background, so the stack must hug the opaque toast boxes.
/// A transparent full-width wrapper erased every row under it until toast
/// expiry (seen on the first frame after "Add .blend").
const STACK_W: f32 = 420.0;

/// Toasts sit bottom-centre just above the monitor dock: never over the
/// toolbar, the bulk bar, the nav rail, the Job Settings drawer or the dock
/// (Render Metrics). The stack hugs the toast boxes because BUI 0.5.1
/// repaints the bounding box of an absolutely positioned overlay from the
/// window background.
pub fn render_toasts(
    state: &AppState,
    cx: &Context<AppView>,
    viewport_w: f32,
    viewport_h: f32,
) -> blenderui::element::Div {
    if state.toasts.is_empty() {
        return div();
    }

    let len = state.toasts.len();
    let older_count = len.saturating_sub(VISIBLE_TOASTS);
    let recent = &state.toasts[older_count..];

    // Toasts stack top-right under the header, away from the viewer transport
    // bar and divider handles (and clear of the preview dock).
    let in_viewer = state.grade.is_some();
    let top = if in_viewer { 92.0 } else { 52.0 };
    let w = STACK_W.min((viewport_w - 24.0).max(200.0));
    let max_h = (viewport_h - top - 24.0).max(80.0);
    let mut stack = div()
        .id("layer-toast")
        .styled()
        .absolute()
        .top(px(top))
        .right(px(12.0))
        .w(px(w))
        .max_h(px(max_h))
        .z_index(40)
        .flex()
        .flex_col()
        .gap(px(4.0));

    if older_count > 0 {
        stack = stack.child(
            div()
                .id("toast-older-group")
                .px(px(10.0))
                .py(px(4.0))
                .bg(theme::BG_PANEL_ALT)
                .rounded_md()
                .border_1()
                .border_color(theme::BORDER)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .cursor_pointer()
                .on_click(cx.listener(|this, _e, w, cx| {
                    w.focus_id("app-root");
                    this.state.dismiss_older_toasts(VISIBLE_TOASTS);
                    cx.notify();
                }))
                .child(
                    span()
                        .text_xs()
                        .text_color(theme::TEXT_MUTED)
                        .child(format!(
                            "{} older notification(s) — click to clear",
                            older_count
                        )),
                ),
        );
    }

    for toast in recent {
        stack = stack.child(render_toast(toast, cx));
    }

    stack
}

fn render_toast(toast: &ToastNotification, cx: &Context<AppView>) -> blenderui::element::Div {
    let accent = match toast.severity {
        ToastSeverity::Info => theme::ACCENT_BLUE,
        ToastSeverity::Warning => theme::ACCENT_ORANGE,
        ToastSeverity::Error => theme::ACCENT_RED,
    };
    let toast_id = toast.id.clone();
    let toast_id_close = toast.id.clone();

    let mut row = div()
        .id(format!("toast-{}", toast.id))
        .p(px(10.0))
        .w_full()
        .min_w(px(280.0))
        .max_w(px(420.0))
        .bg(theme::BG_PANEL)
        .rounded_md()
        .border_1()
        .border_color(accent)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _e, w, cx| {
            w.focus_id("app-root");
            this.state.dismiss_toast(&toast_id);
            cx.notify();
        }))
        .child(
            span()
                .text_xs()
                .text_color(theme::TEXT_PRIMARY)
                .flex_1()
                .min_w(px(0.0))
                .child(toast.message.clone()),
        );

    let mut controls = div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(px(6.0));

    // Plain clickable elements, not BUI buttons: a Button takes keyboard focus,
    // and removing a focused toast would leave focus on a dead node, which
    // swallows the next Esc. Clickable divs never take focus.
    for (index, action) in toast.actions.iter().enumerate() {
        let tid = toast.id.clone();
        let button_id = format!("btn-toast-{}-{}", action.id, index);
        controls = controls.child(
            div()
                .id(button_id)
                .cursor_pointer()
                .px(px(6.0))
                .py(px(2.0))
                .rounded_sm()
                .bg(theme::BG_PANEL_ALT)
                .border_1()
                .border_color(theme::BORDER_LIGHT)
                .text_xs()
                .text_color(theme::TEXT_PRIMARY)
                .child(action.label.clone())
                .on_click(cx.listener(move |this, _e, w, cx| {
                    w.focus_id("app-root");
                    this.state.dispatch_toast_action(&tid, index);
                    cx.notify();
                })),
        );
    }

    controls = controls.child(
        div()
            .id(format!("btn-toast-close-{}", toast.id))
            .cursor_pointer()
            .px(px(6.0))
            .py(px(1.0))
            .rounded_sm()
            .bg(theme::BG_PANEL_ALT)
            .border_1()
            .border_color(theme::BORDER_LIGHT)
            .text_xs()
            .text_color(theme::TEXT_PRIMARY)
            .child("×")
            .on_click(cx.listener(move |this, _e, w, cx| {
                w.focus_id("app-root");
                this.state.dismiss_toast(&toast_id_close);
                cx.notify();
            })),
    );

    row = row.child(controls);
    row
}
