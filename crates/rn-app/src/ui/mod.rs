// Render Night - UI Root View & Subsystem Modules
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod bulk_bar;
pub mod context_menu;
pub mod history_view;
pub mod job_editor;
pub mod job_row;
pub mod modals;
pub mod monitor_dock;
pub mod nav_rail;
pub mod preflight_banner;
pub mod queue_view;
pub mod sequence_player;
pub mod settings_view;
pub mod sparkline;
pub mod theme;
pub mod toasts;
pub mod toolbar;
pub mod tools_view;
pub mod tooltip;

use blenderui::html::*;
use blenderui::window::{Context, Render, Window};
use blenderui::{ParentElement, Styled};

use crate::state::{AppState, NavItem};
use context_menu::render_context_menu;
use history_view::render_history_view;
use modals::render_modal_overlay;
use monitor_dock::render_monitor_dock;
use nav_rail::render_nav_rail;
use queue_view::render_queue_view;
use sequence_player::render_sequence_player_view;
use settings_view::render_settings_view;
use toasts::render_toasts;
use toolbar::render_toolbar;
use tools_view::render_tools_view;
use tooltip::render_tooltip;

/// Root desktop application view
pub struct AppView {
    pub state: AppState,
}

impl AppView {
    pub fn new(state: AppState) -> Self {
        Self { state }
    }
}

fn dispatch_key(
    view: &mut AppView,
    event: &blenderui::events::KeyDownEvent,
    cx: &mut Context<AppView>,
) {
    let ks = &event.keystroke;
    crate::trace_event!(
        "INPUT",
        "key down key='{}' char={:?} ctrl={} shift={} alt={}",
        ks.key,
        ks.key_char,
        ks.modifiers.control,
        ks.modifiers.shift,
        ks.modifiers.alt
    );
    let key = match ks.key.as_str() {
        "Return" => "Enter".to_string(),
        "BackSpace" => "Backspace".to_string(),
        "Escape" | "Delete" | "Tab" => ks.key.clone(),
        _ => ks.key_char.clone().unwrap_or_else(|| ks.key.clone()),
    };
    view.state.handle_key_event(
        &key,
        ks.modifiers.control,
        ks.modifiers.shift,
        ks.modifiers.alt,
    );
    cx.notify();
}

impl Render for AppView {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl blenderui::element::IntoElement {
        crate::watchdog::record_ui_tick();
        if tooltip::tooltip_delay_pending(&self.state) {
            window.request_animation_frame();
        }
        self.state.prune_toasts();
        self.state.poll_file_picker();
        self.state.poll_inspect_results();
        self.state.poll_queue_events();
        self.state.poll_preview_decode();
        let viewport_w = window.viewport_size().width.0;
        html()
            .styled()
            // Every key event bubbles to the html root when a hovered or
            // focused element exists, and the root itself is the target when
            // none does. One listener here covers all cases exactly once.
            .on_key_down(cx.listener(|this, event: &blenderui::events::KeyDownEvent, _w, cx| {
                dispatch_key(this, event, cx);
            }))
            .child(
                head()
                    .child(title().child("Render Night"))
                    .child(style().child(
                        "html, body { margin: 0; padding: 0; width: 100%; height: 100%; background: #181818; overflow: hidden; }",
                    )),
            )
            .child(
                body()
                    .id("app-root")
                    .styled()
                    .w_full()
                    .h_full()
                    .bg(theme::BG_WINDOW)
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .relative()
                    .on_key_down(cx.listener(
                        |this, e: &blenderui::events::KeyDownEvent, window, cx| {
                            if e.keystroke.key == "Escape" && this.state.context_menu.is_some() {
                                this.state.close_context_menu();
                                window.refresh();
                                cx.notify();
                            }
                        },
                    ))
                    // A left click anywhere dismisses the context menu. Right
                    // clicks never produce a click event, and a click on a
                    // menu item runs its own handler first (it also closes).
                    .on_click(cx.listener(|this, _e, window, cx| {
                        if this.state.context_menu.is_some() {
                            this.state.close_context_menu();
                            window.refresh();
                            cx.notify();
                        }
                    }))
                    // Top Toolbar
                    .child(render_toolbar(&self.state, cx))
                    // Center Work Area (Nav Rail + Queue / History / Tools / Settings OR Sequence Player)
                    .child(if self.state.is_sequence_player_open {
                        if let Some(ref player) = self.state.sequence_player {
                            div()
                                .flex_1()
                                .w_full()
                                .h_full()
                                .child(render_sequence_player_view(player))
                        } else {
                            div()
                        }
                    } else {
                        div()
                            .flex_1()
                            .w_full()
                            .flex()
                            .flex_row()
                            .overflow_hidden()
                            .child(render_nav_rail(&self.state, cx))
                            .child(match self.state.active_nav_item {
                                NavItem::Queue => render_queue_view(&self.state, cx),
                                NavItem::History => render_history_view(&self.state, cx),
                                NavItem::Tools => render_tools_view(&self.state, cx),
                                NavItem::Settings => render_settings_view(&self.state, cx),
                            })
                    })
                    // Bottom Slim Monitor Bar or Full Dock
                    .child(render_monitor_dock(&self.state, cx))
                    // Floating Context Menu (if any)
                    .child(render_context_menu(&self.state, cx.weak_entity()))
                    // Floating Toasts with Undo (if any)
                    .child(render_toasts(&self.state, cx, viewport_w))
                    // Top-Level Modal Dialogs (if any)
                    .child(render_modal_overlay(&self.state, cx))
                    // Icon tooltip layer, above popups and modals, inside window bounds
                    .child(render_tooltip(&self.state, window)),
            )
    }
}
