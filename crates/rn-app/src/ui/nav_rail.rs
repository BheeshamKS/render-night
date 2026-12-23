// Render Night - Left Icon + Label Navigation Rail
// SPDX-License-Identifier: GPL-3.0-or-later

use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::Context;
use blenderui::{ParentElement, Styled};

use super::theme;
use super::AppView;
use crate::state::{AppState, NavItem};

#[derive(Debug, Clone, Copy)]
enum NavIcon {
    Queue,
    History,
    Tools,
    Settings,
}

pub fn render_nav_rail(state: &AppState, cx: &Context<AppView>) -> blenderui::element::Div {
    let job_count = state.queue_state.jobs.len();

    div()
        .styled()
        .flex_none()
        .w(px(78.0))
        .h_full()
        .bg(theme::BG_PANEL)
        .border_r_1()
        .border_color(theme::BORDER)
        .flex()
        .flex_col()
        .items_center()
        .py(px(10.0))
        .gap(px(6.0))
        .child(render_nav_item(
            "nav-queue",
            NavIcon::Queue,
            "Queue",
            Some(job_count),
            state.active_nav_item == NavItem::Queue,
            cx.listener(|this, _, _, cx| {
                this.state.set_nav_item(NavItem::Queue);
                cx.notify();
            }),
        ))
        .child(render_nav_item(
            "nav-history",
            NavIcon::History,
            "History",
            None,
            state.active_nav_item == NavItem::History,
            cx.listener(|this, _, _, cx| {
                this.state.set_nav_item(NavItem::History);
                cx.notify();
            }),
        ))
        .child(render_nav_item(
            "nav-tools",
            NavIcon::Tools,
            "Tools",
            None,
            state.active_nav_item == NavItem::Tools,
            cx.listener(|this, _, _, cx| {
                this.state.set_nav_item(NavItem::Tools);
                cx.notify();
            }),
        ))
        .child(render_nav_item(
            "nav-settings",
            NavIcon::Settings,
            "Settings",
            None,
            state.active_nav_item == NavItem::Settings,
            cx.listener(|this, _, _, cx| {
                this.state.set_nav_item(NavItem::Settings);
                cx.notify();
            }),
        ))
}

fn settings_slider(col: blenderui::color::Rgba, knob_at: f32) -> blenderui::element::Div {
    div()
        .h(px(2.0))
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .child(div().w(px(knob_at)).h(px(2.0)).bg(col))
        .child(div().size(px(3.0)).rounded_full().bg(col))
        .child(div().flex_1().h(px(2.0)).bg(col))
}

fn render_nav_item(
    id: &'static str,
    icon: NavIcon,
    label: &'static str,
    badge: Option<usize>,
    is_active: bool,
    click_fn: impl Fn(
            &blenderui::events::ClickEvent,
            &mut blenderui::window::Window,
            &mut blenderui::window::App,
        ) + 'static,
) -> blenderui::element::Div {
    let bg = if is_active {
        theme::BG_SELECTED
    } else {
        theme::BG_PANEL
    };
    let border = if is_active {
        theme::ACCENT_BLUE
    } else {
        theme::BG_PANEL
    };
    let text_col = if is_active {
        theme::TEXT_PRIMARY
    } else {
        theme::TEXT_MUTED
    };
    let icon_col = if is_active {
        theme::ACCENT_BLUE
    } else {
        theme::TEXT_SECONDARY
    };

    let icon_element = match icon {
        NavIcon::Queue => div()
            .w(px(18.0))
            .h(px(14.0))
            .flex()
            .flex_col()
            .justify_between()
            .child(div().w_full().h(px(2.5)).bg(icon_col).rounded_sm())
            .child(div().w_full().h(px(2.5)).bg(icon_col).rounded_sm())
            .child(div().w(px(12.0)).h(px(2.5)).bg(icon_col).rounded_sm()),
        // Clock face with two hands, so it reads as "history" rather than a
        // stopwatch or an alert dot.
        NavIcon::History => div()
            .size(px(15.0))
            .rounded_full()
            .border_2()
            .border_color(icon_col)
            .relative()
            .child(
                div()
                    .absolute()
                    .left(px(5.5))
                    .top(px(3.0))
                    .w(px(1.5))
                    .h(px(4.5))
                    .bg(icon_col),
            )
            .child(
                div()
                    .absolute()
                    .left(px(6.0))
                    .top(px(6.0))
                    .w(px(3.5))
                    .h(px(1.5))
                    .bg(icon_col),
            ),
        NavIcon::Tools => div()
            .size(px(15.0))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(3.0))
            .child(div().w_full().h(px(2.5)).bg(icon_col).rounded_sm())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(3.0))
                    .child(div().size(px(4.0)).rounded_full().bg(icon_col))
                    .child(div().size(px(4.0)).rounded_full().bg(icon_col)),
            ),
        // Slider bank: three tracks with the knob in a different place. The old
        // glyph was three identical lines and was indistinguishable from Queue.
        NavIcon::Settings => div()
            .size(px(15.0))
            .flex()
            .flex_col()
            .justify_between()
            .py(px(0.5))
            .child(settings_slider(icon_col, 5.0))
            .child(settings_slider(icon_col, 2.0))
            .child(settings_slider(icon_col, 8.0)),
    };

    div()
        .id(id)
        .styled()
        .w(px(66.0))
        .h(px(58.0))
        .rounded_md()
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .cursor_pointer()
        .on_click(click_fn)
        .child(icon_element)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(3.0))
                .child(
                    span()
                        .text_xs()
                        .font_medium()
                        .text_color(text_col)
                        .child(label),
                )
                .child(if let Some(count) = badge {
                    span()
                        .text_xs()
                        .px(px(3.0))
                        .rounded_sm()
                        .bg(theme::BG_PANEL_ALT)
                        .text_color(theme::TEXT_SECONDARY)
                        .child(format!("{}", count))
                } else {
                    span()
                }),
        )
}
