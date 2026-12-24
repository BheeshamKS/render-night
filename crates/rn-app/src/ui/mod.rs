// Render Night - UI Root View & Subsystem Modules
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod bulk_bar;
pub mod context_menu;
pub mod controls;
pub mod converter;
pub mod grade_edit;
pub mod grade_export;
pub mod history_view;
pub mod job_editor;
pub mod job_row;
pub mod modals;
pub mod monitor_dock;
pub mod nav_rail;
pub mod preflight_banner;
pub mod proxy_adapter;
pub mod queue_view;
pub mod sequence_player;
pub mod settings_view;
pub mod sparkline;
pub mod splitter;
pub mod theme;
pub mod toasts;
pub mod toolbar;
pub mod tools_view;
pub mod tooltip;

use blenderui::events::KeyDownEvent;
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::{Context, Render, Window};
use blenderui::{ParentElement, Styled};

use crate::layout_lint::{MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH};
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
    view.state.dismiss_tooltip();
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
        if tooltip::prune_tooltip(&mut self.state) {
            cx.notify();
        }
        // A tooltip whose control was removed or rebuilt must not linger. The
        // first frame has no bounds yet, so only clear after the target was seen.
        if let Some(h) = self.state.hovered_tooltip.as_mut() {
            if window.bounds_of(&h.target_id).is_some() {
                h.target_seen = true;
            } else if h.target_seen {
                self.state.hovered_tooltip = None;
            }
        }
        if tooltip::tooltip_animation_pending(&self.state) {
            window.request_animation_frame();
        }
        self.state.prune_toasts();
        self.state.poll_file_picker();
        self.state.poll_inspect_results();
        self.state.poll_deps_setup();
        self.state.poll_queue_events();
        self.state.poll_grade_preview();
        self.state.poll_video_open();
        let grade_playing = self
            .state
            .grade
            .as_ref()
            .map(|g| g.timeline.playing)
            .unwrap_or(false);
        if grade_playing {
            if let Some(g) = self.state.grade.as_mut() {
                g.tick_playback(std::time::Instant::now());
            }
            window.request_animation_frame();
        }
        self.state.poll_preview_decode();
        // The Sequence Player advances on each repaint while it is open (the
        // repaint thread asks for a frame every 16 ms).
        if self.state.is_sequence_player_open {
            if let Some(player) = self.state.sequence_player.as_mut() {
                player.tick(std::time::Instant::now());
            }
        }
        let vp = window.viewport_size();
        let (vw, vh) = (vp.width.0, vp.height.0);

        // Below the minimum usable size, show only a resize hint. Never draw
        // the normal layout where panels would overlap and clip.
        if vw + 0.5 < MIN_WINDOW_WIDTH || vh + 0.5 < MIN_WINDOW_HEIGHT {
            return html()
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
                        .id("app-root")
                        .styled()
                        .w_full()
                        .h_full()
                        .bg(theme::BG_WINDOW)
                        .flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .child(
                            div()
                                .id("layer-resize-hint")
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap(px(8.0))
                                .p(px(24.0))
                                .text_center()
                                .bg(theme::BG_PANEL)
                                .rounded_md()
                                .border_1()
                                .border_color(theme::BORDER)
                                .child(
                                    span()
                                        .text_base()
                                        .font_bold()
                                        .text_color(theme::TEXT_PRIMARY)
                                        .child("Window is too small"),
                                )
                                .child(
                                    span()
                                        .text_xs()
                                        .text_color(theme::TEXT_SECONDARY)
                                        .child(format!(
                                            "Resize the window to at least {:.0} x {:.0} (now {:.0} x {:.0}).",
                                            MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT, vw, vh
                                        )),
                                ),
                        ),
                );
        }

        let viewport_w = vw;
        // Seam: the grade viewer follows the real layout. Pass the painted
        // viewport edge (Auto proxy) and the filmstrip window to the session
        // before the frame is built. Cached bounds are one paint old, which
        // is correct for the next frame.
        if self.state.grade.is_some() {
            self.state.sync_grade_viewport(vw, vh);
        }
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
                    .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                        // Keys are dispatched once from the root html listener
                        // above (to state.handle_key_event -> grade.handle_key).
                        // Do not handle grade keys here again or every key
                        // would fire twice.
                        if e.keystroke.key == "Escape" && this.state.context_menu.is_some() {
                            this.state.close_context_menu();
                            window.refresh();
                            cx.notify();
                        }
                    }))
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
                    // Any mouse press clears the tooltip, so a click on a hovered
                    // control does not leave its tooltip on screen.
                    .on_any_mouse_down(cx.listener(|this, _e, _window, cx| {
                        if this.state.dismiss_tooltip() {
                            cx.notify();
                        }
                    }))
                    // Draggable dividers (monitor dock, job drawer) track the
                    // pointer on the root so the drag survives leaving the 5 px strip.
                    .on_mouse_move(cx.listener(
                        |this, e: &blenderui::events::MouseMoveEvent, window, cx| {
                            if splitter::root_mouse_move(&mut this.state, e, window) {
                                cx.notify();
                            }
                        },
                    ))
                    .on_mouse_up(
                        blenderui::events::MouseButton::Left,
                        cx.listener(|this, _e, _window, cx| {
                            if splitter::root_mouse_up(&mut this.state) {
                                cx.notify();
                            }
                        }),
                    )
                    // Top Toolbar
                    .child(render_toolbar(&self.state, cx))
                    // Center Work Area (Quick Grade OR Sequence Player OR Nav Rail + views)
                    .child(if self.state.grade.is_some() {
                        div()
                            .flex_1()
                            .w_full()
                            .min_h(px(0.0))
                            .min_w(px(0.0))
                            .flex()
                            .overflow_hidden()
                            .child(grade_edit::render_grade_view(&self.state, cx, vw, vh))
                    } else if self.state.is_sequence_player_open {
                        div()
                            .flex_1()
                            .min_h(px(0.0))
                            .min_w(px(0.0))
                            .w_full()
                            .overflow_hidden()
                            .child(render_sequence_player_view(&self.state, cx))
                    } else {
                        div()
                            .flex_1()
                            .min_h(px(0.0))
                            .min_w(px(0.0))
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
                        render_monitor_dock(&self.state, cx, vh)
                    })
                    // Floating Context Menu (if any)
                    .child(render_context_menu(&self.state, cx.weak_entity()))
                    // Floating Toasts with Undo (if any)
                    .child(render_toasts(&self.state, cx, viewport_w, vh))
                    // Top-Level Modal Dialogs (if any)
                    .child(render_modal_overlay(&self.state, cx))
                    // Icon tooltip layer, above popups and modals, inside window bounds
                    .child(render_tooltip(&self.state, window)),
            )
    }
}
