// Render Night - Sequence Player UI View & Performance HUD
// SPDX-License-Identifier: GPL-3.0-or-later

use blenderui::components::*;
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::Context;
use blenderui::{ParentElement, Styled};

use super::theme;
use super::AppView;
use crate::player::PerformanceHudStats;
use crate::state::AppState;

pub fn render_sequence_player_view(
    state: &AppState,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    let Some(player) = state.sequence_player.as_ref() else {
        return div();
    };
    let stats = player.get_hud_stats();
    let current_f = player.clock.current_frame;
    let start_f = player.clock.start_frame;
    let end_f = player.clock.end_frame;
    let total_f = (end_f - start_f + 1).max(1);
    let progress_pct = ((current_f - start_f) as f32 / total_f as f32) * 100.0;
    let dir_label = player
        .sequence_dir
        .as_ref()
        .map(|d| d.display().to_string())
        .unwrap_or_else(|| "(no folder)".to_string());

    div()
        .styled()
        .flex_1()
        .h_full()
        .bg(theme::BG_WINDOW)
        .flex()
        .flex_col()
        .overflow_hidden()
        // Top Transport Header
        .child(
            div()
                .w_full()
                .h(px(46.0))
                .bg(theme::BG_HEADER)
                .border_b_1()
                .border_color(theme::BORDER)
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px(px(14.0))
                // Left: Sequence title & Frame counter
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .flex_shrink_0()
                        .child(
                            div()
                                .text_xs()
                                .font_bold()
                                .text_color(theme::TEXT_PRIMARY)
                                .child("SEQUENCE PLAYER"),
                        )
                        .child(
                            div()
                                .id("seq-frame-counter")
                                .px(px(6.0))
                                .py(px(2.0))
                                .bg(theme::BG_PANEL)
                                .rounded_xs()
                                .border_1()
                                .border_color(theme::BORDER)
                                .text_xs()
                                .font_bold()
                                .text_color(theme::ACCENT_BLUE_LIGHT)
                                .child(format!("Fra: {} / {} ({})", current_f, end_f, total_f)),
                        ),
                )
                // Center: Transport Buttons
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            Button()
                                .id("btn-seq-prev")
                                .child("|◀")
                                .on_click(cx.listener(|this, _e, _w, cx| {
                                    if let Some(p) = this.state.sequence_player.as_mut() {
                                        let target = p.clock.current_frame - 1;
                                        p.seek_and_load(target);
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button()
                                .id("btn-seq-play")
                                .child(if player.clock.is_playing {
                                    "|| Pause"
                                } else {
                                    "▶ Play"
                                })
                                .on_click(cx.listener(|this, _e, _w, cx| {
                                    if let Some(p) = this.state.sequence_player.as_mut() {
                                        p.clock.toggle_play();
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button()
                                .id("btn-seq-next")
                                .child("▶|")
                                .on_click(cx.listener(|this, _e, _w, cx| {
                                    if let Some(p) = this.state.sequence_player.as_mut() {
                                        let target = p.clock.current_frame + 1;
                                        p.seek_and_load(target);
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .h(px(16.0))
                                .w(px(1.0))
                                .bg(theme::BORDER_LIGHT)
                                .mx(px(4.0)),
                        )
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded_xs()
                                .bg(theme::BG_AREA)
                                .text_xs()
                                .text_color(theme::TEXT_SECONDARY)
                                .child(format!("Shuttle: {}x", player.clock.shuttle_speed)),
                        ),
                )
                // Right: View mode and Close
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .flex_shrink_0()
                        .child(
                            Button()
                                .id("btn-seq-fit")
                                .child(if player.zoom_level == 0.0 {
                                    "Scale: Fit (F)"
                                } else {
                                    "Scale: 100% (1)"
                                })
                                .on_click(cx.listener(|this, _e, _w, cx| {
                                    if let Some(p) = this.state.sequence_player.as_mut() {
                                        p.handle_key("f", false, false);
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button()
                                .id("btn-seq-hud")
                                .child(if player.show_hud {
                                    "HUD: ON (S)"
                                } else {
                                    "HUD: OFF (S)"
                                })
                                .on_click(cx.listener(|this, _e, _w, cx| {
                                    if let Some(p) = this.state.sequence_player.as_mut() {
                                        p.show_hud = !p.show_hud;
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button()
                                .id("btn-seq-choose-folder")
                                .child("Choose Folder…")
                                .on_click(cx.listener(|this, _e, _w, cx| {
                                    this.state.prompt_sequence_folder();
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button()
                                .id("btn-seq-close")
                                .child("Back to Queue")
                                .on_click(cx.listener(|this, _e, _w, cx| {
                                    this.state.close_sequence_player();
                                    cx.notify();
                                })),
                        ),
                ),
        )
        // Folder + status line
        .child(
            div()
                .w_full()
                .px(px(14.0))
                .py(px(4.0))
                .bg(theme::BG_PANEL)
                .border_b_1()
                .border_color(theme::BORDER)
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    span()
                        .id("seq-folder-label")
                        .text_xs()
                        .text_color(theme::TEXT_SECONDARY)
                        .truncate()
                        .child(format!(
                            "Folder: {} · Pattern: {} · {:.0} fps",
                            dir_label, player.file_pattern, player.clock.fps
                        )),
                )
                .child(
                    span()
                        .id("seq-missing-label")
                        .text_xs()
                        .text_color(if player.missing_frames.is_empty() {
                            theme::TEXT_MUTED
                        } else {
                            theme::ACCENT_ORANGE
                        })
                        .child(format!("Missing frames: {}", player.missing_frames.len())),
                ),
        )
        // Center: Main Image Viewport with Checkerboard & HUD
        .child(
            div()
                .flex_1()
                .w_full()
                .bg(theme::BG_WINDOW)
                .relative()
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(8.0))
                        .child(if let Some(ref frame) = player.current_frame_data {
                            img()
                                .id("seq-image")
                                .image_rgba(frame.width, frame.height, frame.rgba.as_slice())
                                .style("max-width: 860px; max-height: 400px; object-fit: contain;")
                        } else {
                            div()
                                .w(px(400.0))
                                .h(px(220.0))
                                .bg(theme::BG_AREA)
                                .border_1()
                                .border_color(theme::BORDER)
                                .rounded_sm()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child("Waiting for decoded frame…")
                        })
                        .child(if let Some(ref frame) = player.current_frame_data {
                            div()
                                .id("seq-frame-info")
                                .text_xs()
                                .font_bold()
                                .text_color(theme::TEXT_PRIMARY)
                                .child(format!(
                                    "Frame {} · {}×{} RGBA",
                                    frame.frame, frame.width, frame.height
                                ))
                        } else {
                            div()
                                .text_xs()
                                .text_color(theme::TEXT_MUTED)
                                .child("No frame decoded yet")
                        }),
                )
                // Performance HUD overlay (Top-Left inside viewport)
                .child(if player.show_hud {
                    render_performance_hud(&stats)
                } else {
                    div()
                }),
        )
        // Bottom: Scrub Timeline & Cache Bar
        .child(
            div()
                .w_full()
                .h(px(48.0))
                .bg(theme::BG_PANEL)
                .border_t_1()
                .border_color(theme::BORDER)
                .px(px(14.0))
                .py(px(6.0))
                .flex()
                .flex_col()
                .justify_between()
                // Frame ticks and cache bar line
                .child(
                    div()
                        .w_full()
                        .h(px(10.0))
                        .bg(theme::BG_INPUT)
                        .rounded_xs()
                        .relative()
                        .overflow_hidden()
                        // Cache bar (green)
                        .child(
                            div()
                                .h_full()
                                .style(format!(
                                    "width: {:.1}%;",
                                    stats.cached_count as f32 / total_f as f32 * 100.0
                                ))
                                .bg(theme::hex_rgb(0x1a452a)),
                        )
                        // Playhead indicator (vertical line)
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .h_full()
                                .w(px(4.0))
                                .bg(theme::ACCENT_BLUE_LIGHT)
                                .style(format!("left: {:.1}%;", progress_pct)),
                        ),
                )
                // Bottom timeline legend
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .text_xs()
                        .text_color(theme::TEXT_MUTED)
                        .child(format!("Start: {}", start_f))
                        .child(format!("Current: {} ({:.1}%)", current_f, progress_pct))
                        .child(format!("End: {}", end_f)),
                ),
        )
}

fn render_performance_hud(stats: &PerformanceHudStats) -> blenderui::element::Div {
    div()
        .styled()
        .absolute()
        .top(px(16.0))
        .left(px(16.0))
        .w(px(320.0))
        .bg(theme::hex_rgba(0x111111d0))
        .rounded_md()
        .border_1()
        .border_color(theme::BORDER_LIGHT)
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_bold()
                        .text_color(theme::ACCENT_BLUE_LIGHT)
                        .child("PERFORMANCE HUD"),
                )
                .child(
                    div()
                        .text_xs()
                        .font_bold()
                        .text_color(if stats.drop_rate_pct > 1.0 {
                            theme::ACCENT_ORANGE
                        } else {
                            theme::ACCENT_GREEN
                        })
                        .child(format!(
                            "{:.1} / {:.1} FPS",
                            stats.measured_fps, stats.target_fps
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .text_xs()
                .child(div().text_color(theme::TEXT_MUTED).child("Dropped Frames:"))
                .child(div().text_color(theme::TEXT_PRIMARY).child(format!(
                    "{} ({:.1}%)",
                    stats.dropped_frames, stats.drop_rate_pct
                ))),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .text_xs()
                .child(div().text_color(theme::TEXT_MUTED).child("RAM Cache:"))
                .child(div().text_color(theme::TEXT_PRIMARY).child(format!(
                    "{:.1} / {:.0} MB ({} frames)",
                    stats.ram_usage_mb, stats.budget_mb, stats.cached_count
                ))),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .text_xs()
                .child(div().text_color(theme::TEXT_MUTED).child("Decode / Scrub:"))
                .child(div().text_color(theme::TEXT_PRIMARY).child(format!(
                    "{:.2} ms / {:.2} ms",
                    stats.avg_decode_ms, stats.last_scrub_latency_ms
                ))),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .text_xs()
                .child(div().text_color(theme::TEXT_MUTED).child("Proxy Status:"))
                .child(
                    div()
                        .text_color(if stats.is_proxy_active {
                            theme::ACCENT_GREEN
                        } else {
                            theme::TEXT_SECONDARY
                        })
                        .child(if stats.is_proxy_active {
                            "Active (H.264 GOP 1)"
                        } else {
                            "Inactive (Direct RGBA)"
                        }),
                ),
        )
}
