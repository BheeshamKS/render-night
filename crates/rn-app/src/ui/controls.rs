// Render Night - shared toggle button with fixed label + active state
// SPDX-License-Identifier: GPL-3.0-or-later

use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::Context;
use blenderui::{ParentElement, Styled};

use super::theme;
use super::tooltip::attach_tooltip;
use super::AppView;
use crate::state::AppState;

/// A fixed-label toggle. The label never flips; the active state is shown by
/// the accent fill, accent border and a dot, plus `aria-pressed`.
pub fn toggle_button(
    cx: &Context<AppView>,
    id: impl Into<String>,
    label: &'static str,
    active: bool,
    action: impl Fn(&mut AppState) + 'static,
) -> blenderui::element::Div {
    toggle_button_owned(cx, id, label.to_string(), active, action)
}

/// Fixed-label toggle with a runtime label string.
pub fn toggle_button_owned(
    cx: &Context<AppView>,
    id: impl Into<String>,
    label: String,
    active: bool,
    action: impl Fn(&mut AppState) + 'static,
) -> blenderui::element::Div {
    let id: String = id.into();
    let el = div()
        .id(id)
        .attr("role", "button")
        .attr("aria-pressed", if active { "true" } else { "false" })
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .px(px(7.0))
        .py(px(3.0))
        .rounded_sm()
        .bg(if active {
            theme::TOGGLE_ACTIVE_BG
        } else {
            theme::BG_PANEL_ALT
        })
        .border_1()
        .border_color(if active {
            theme::TOGGLE_ACTIVE_BORDER
        } else {
            theme::BORDER
        })
        .text_xs()
        .whitespace_nowrap()
        .text_color(if active {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_SECONDARY
        })
        .cursor_pointer()
        .on_click(cx.listener(move |this, _e, _w, cx| {
            action(&mut this.state);
            cx.notify();
        }));
    let el = el.child(div().size(px(5.0)).rounded_full().bg(if active {
        theme::ACCENT_BLUE_LIGHT
    } else {
        theme::TEXT_DIM
    }));
    el.child(span().child(label))
}

/// Same toggle, with a hover tooltip.
pub fn toggle_button_tip(
    cx: &Context<AppView>,
    id: impl Into<String>,
    label: &'static str,
    tooltip: &'static str,
    active: bool,
    action: impl Fn(&mut AppState) + 'static,
) -> blenderui::element::Div {
    let id: String = id.into();
    let tip_id = id.clone();
    attach_tooltip(
        toggle_button(cx, id, label, active, action),
        cx.weak_entity(),
        tip_id,
        tooltip,
    )
}
