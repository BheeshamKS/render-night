// Render Night - Blender-style draggable pane dividers
// SPDX-License-Identifier: GPL-3.0-or-later
//
// A divider is a 5 px hit strip with a 1 px hairline that highlights in the
// accent colour on hover or drag. Drag updates the persisted config field;
// double-click resets it to the default size; bounds come from
// `rn_core::config::SPLITTERS`.

use blenderui::events::{MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent};
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::Context;
use blenderui::{ParentElement, Styled};

use super::theme;
use super::AppView;
use crate::state::AppState;

#[derive(Clone, Copy)]
struct Drag {
    key: &'static str,
    start_pos: f32,
    start_size: f32,
    axis_x: bool,
    /// +1: size grows as the pointer moves right/down; -1: shrinks.
    sign: f32,
}

thread_local! {
    static DRAG: std::cell::RefCell<Option<Drag>> = const { std::cell::RefCell::new(None) };
    static HOVER: std::cell::RefCell<Option<&'static str>> = const { std::cell::RefCell::new(None) };
}

pub fn is_dragging() -> bool {
    DRAG.with(|d| d.borrow().is_some())
}

/// Pointer movement anywhere in the window drives an active splitter drag.
pub fn handle_drag(state: &mut AppState, pos_x: f32, pos_y: f32, window_h: f32) -> bool {
    let drag = DRAG.with(|d| *d.borrow());
    let Some(drag) = drag else {
        return false;
    };
    let pos = if drag.axis_x { pos_x } else { pos_y };
    let delta = (pos - drag.start_pos) * drag.sign;
    let next = drag.start_size + delta;
    let clamped = rn_core::config::clamp_splitter(drag.key, next, window_h);
    if (state.ui_config.splitter(drag.key) - clamped).abs() > 0.01 {
        state.ui_config.set_splitter(drag.key, clamped, window_h);
        return true;
    }
    false
}

/// Call on mouse-up: ends the drag and persists the config.
pub fn end_drag(state: &mut AppState) -> bool {
    if DRAG.with(|d| d.borrow_mut().take()).is_some() {
        state.save_ui_config();
        true
    } else {
        false
    }
}

/// Hover state is read at render time by the divider builder.
pub fn set_hover(key: Option<&'static str>) {
    HOVER.with(|h| *h.borrow_mut() = key);
}

fn is_hovered_or_dragged(key: &str) -> bool {
    let hovered = HOVER.with(|h| *h.borrow() == Some(key));
    let dragged = DRAG.with(|d| d.borrow().map(|d| d.key == key).unwrap_or(false));
    hovered || dragged
}

/// Vertical divider between columns. `sign` is +1 when the panel is on the
/// left (drag right grows it) and -1 when the panel is on the right.
pub fn vertical_divider(
    id: &'static str,
    key: &'static str,
    sign: f32,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    let active_hover = is_hovered_or_dragged(key);
    let hover_key = hover_key(key);
    div()
        .id(id)
        .flex_none()
        .w(px(5.0))
        .h_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .bg(if active_hover {
            theme::BG_SELECTED
        } else {
            theme::BG_WINDOW
        })
        .style("cursor: col-resize;")
        .on_hover(cx.listener(move |_this, entered: &bool, _w, cx| {
            set_hover(if *entered { Some(hover_key) } else { None });
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, e: &MouseDownEvent, _w, cx| {
                if e.click_count >= 2 {
                    this.state.ui_config.reset_splitter(key);
                    this.state.save_ui_config();
                    DRAG.with(|d| *d.borrow_mut() = None);
                    cx.notify();
                    return;
                }
                DRAG.with(|d| {
                    *d.borrow_mut() = Some(Drag {
                        key,
                        start_pos: e.position.x.0,
                        start_size: this.state.ui_config.splitter(key),
                        axis_x: true,
                        sign,
                    })
                });
                cx.notify();
            }),
        )
        .child(
            div()
                .w(px(if active_hover { 2.0 } else { 1.0 }))
                .h_full()
                .bg(if active_hover {
                    theme::DIVIDER_HOVER
                } else {
                    theme::DIVIDER
                }),
        )
}

/// Horizontal divider between rows. `sign` is +1 when the panel is above
/// (drag down grows it) and -1 when the panel is below.
pub fn horizontal_divider(
    id: &'static str,
    key: &'static str,
    sign: f32,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    let active_hover = is_hovered_or_dragged(key);
    let hover_key = hover_key(key);
    div()
        .id(id)
        .flex_none()
        .w_full()
        .h(px(5.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .bg(if active_hover {
            theme::BG_SELECTED
        } else {
            theme::BG_WINDOW
        })
        .style("cursor: row-resize;")
        .on_hover(cx.listener(move |_this, entered: &bool, _w, cx| {
            set_hover(if *entered { Some(hover_key) } else { None });
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, e: &MouseDownEvent, _w, cx| {
                if e.click_count >= 2 {
                    this.state.ui_config.reset_splitter(key);
                    this.state.save_ui_config();
                    DRAG.with(|d| *d.borrow_mut() = None);
                    cx.notify();
                    return;
                }
                DRAG.with(|d| {
                    *d.borrow_mut() = Some(Drag {
                        key,
                        start_pos: e.position.y.0,
                        start_size: this.state.ui_config.splitter(key),
                        axis_x: false,
                        sign,
                    })
                });
                cx.notify();
            }),
        )
        .child(
            div()
                .w_full()
                .h(px(if active_hover { 2.0 } else { 1.0 }))
                .bg(if active_hover {
                    theme::DIVIDER_HOVER
                } else {
                    theme::DIVIDER
                }),
        )
}

fn hover_key(key: &'static str) -> &'static str {
    key
}

/// Root-level mouse-move handler shared by the viewer and the app body.
pub fn root_mouse_move(
    state: &mut AppState,
    e: &MouseMoveEvent,
    window: &blenderui::window::Window,
) -> bool {
    if !is_dragging() {
        return false;
    }
    let h = window.viewport_size().height.0;
    handle_drag(state, e.position.x.0, e.position.y.0, h)
}

/// Root-level mouse-up handler shared by the viewer and the app body.
pub fn root_mouse_up(state: &mut AppState) -> bool {
    end_drag(state)
}

// Keep the import used when the app compiles without the viewer feature.
#[allow(dead_code)]
fn _touch(_: &MouseUpEvent) {}
