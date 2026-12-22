// Render Night - UI Root View & Subsystem Modules
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod bulk_bar;
pub mod context_menu;
pub mod grade_edit;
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

use blenderui::events::KeyDownEvent;
use blenderui::geometry::px;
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

/// Root desktop application view
pub struct AppView {
    pub state: AppState,
}

impl AppView {
    pub fn new(state: AppState) -> Self {
        Self { state }
    }
}

impl Render for AppView {
    fn render(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl blenderui::element::IntoElement {
        crate::watchdog::record_ui_tick();
        self.state.poll_file_picker();
        self.state.poll_inspect_results();
        self.state.poll_queue_events();
        self.state.poll_grade_preview();
        let now = std::time::Instant::now();
        self.state.toasts.retain(|t| t.expires_at > now);
        html()
            .styled()
            .child(
                head()
                    .child(title().child("Render Night"))
                    .child(style().child(
                        "html, body { margin: 0; padding: 0; width: 100%; height: 100%; background: #181818; overflow: hidden; }",
                    )),
            )
            .child(
                body()
                    .styled()
                    .w_full()
                    .h_full()
                    .bg(theme::BG_WINDOW)
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .relative()
                    .on_key_down(cx.listener(|this, e: &KeyDownEvent, _w, cx| {
                        if let Some(g) = this.state.grade.as_mut() {
                            let ks = &e.keystroke;
                            if g.handle_key(
                                &ks.key,
                                ks.key_char.as_deref(),
                                ks.modifiers.control,
                                ks.modifiers.shift,
                                ks.modifiers.alt,
                            ) {
                                cx.notify();
                            }
                        }
                    }))
                    // Top Toolbar
                    .child(render_toolbar(&self.state, cx))
                    // Center Work Area (Quick Grade OR Nav Rail + views)
                    .child(if self.state.grade.is_some() {
                        div()
                            .flex_1()
                            .w_full()
                            .min_h(px(0.0))
                            .flex()
                            .overflow_hidden()
                            .child(grade_edit::render_grade_view(&self.state, cx))
                    } else if self.state.is_sequence_player_open {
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
                    // Bottom Slim Monitor Bar or Full Dock (hidden in Quick Grade)
                    .child(if self.state.grade.is_some() {
                        div()
                    } else {
                        render_monitor_dock(&self.state, cx)
                    })
                    // Floating Context Menu (if any)
                    .child(render_context_menu(&self.state))
                    // Floating Toasts with Undo (if any)
                    .child(render_toasts(&self.state))
                    // Top-Level Modal Dialogs (if any)
                    .child(render_modal_overlay(&self.state, cx)),
            )
    }
}
