// Render Night - Slim Monitor Bar & Expandable Full Dock
// SPDX-License-Identifier: GPL-3.0-or-later

use blenderui::components::*;
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::list::uniform_list;
use blenderui::window::Context;
use blenderui::{ParentElement, Styled};

use super::sparkline::render_sparkline;
use super::splitter::horizontal_divider;
use super::theme;
use super::AppView;
use crate::state::{AppState, DockTab};
use rn_core::queue::QueueStatus;

pub fn render_monitor_dock(
    state: &AppState,
    cx: &Context<AppView>,
    viewport_h: f32,
) -> blenderui::element::Div {
    if !state.monitor_expanded {
        render_slim_bar(state, cx)
    } else {
        render_full_dock(state, cx, viewport_h)
    }
}

fn render_slim_bar(state: &AppState, cx: &Context<AppView>) -> blenderui::element::Div {
    let is_rendering = state.queue_status == QueueStatus::Running;
    let active_job_name = state
        .active_job_id
        .as_ref()
        .and_then(|id| state.queue_state.jobs.iter().find(|j| &j.id == id))
        .map(|j| j.name.clone())
        .unwrap_or_else(|| "Queue Idle".to_string());

    let sample_info = match state.current_sample {
        Some((cur, tot)) => format!("Sample {}/{}", cur, tot),
        None => "Samples: --".to_string(),
    };

    let frame_info = match state.current_frame {
        Some((cur, tot)) => format!("Frame {}/{}", cur, tot),
        None => "Frame: --".to_string(),
    };

    let eta_info = match state.eta_seconds {
        Some(s) => format!("ETA: {:02}m {:02}s", s / 60, s % 60),
        None => "ETA: --".to_string(),
    };

    div()
        .id("layer-preview-dock")
        .styled()
        .flex_none()
        .w_full()
        .min_h(px(34.0))
        .bg(theme::BG_HEADER)
        .border_t_1()
        .border_color(theme::BORDER)
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .px(px(14.0))
        .py(px(4.0))
        // Left: status indicator + active filename
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(8.0))
                .child(div().size(px(8.0)).rounded_full().bg(if is_rendering {
                    theme::ACCENT_GREEN
                } else if state.queue_status == QueueStatus::Paused {
                    theme::ACCENT_ORANGE
                } else {
                    theme::TEXT_DIM
                }))
                .child(
                    span()
                        .text_xs()
                        .font_medium()
                        .text_color(theme::TEXT_PRIMARY)
                        .truncate()
                        .child(active_job_name),
                ),
        )
        // Center: sample / frame / eta
        .child(
            div()
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .gap(px(14.0))
                .child(
                    span()
                        .text_xs()
                        .text_color(theme::TEXT_SECONDARY)
                        .child(frame_info),
                )
                .child(
                    span()
                        .text_xs()
                        .text_color(theme::TEXT_SECONDARY)
                        .child(sample_info),
                )
                .child(
                    span()
                        .text_xs()
                        .text_color(theme::TEXT_MUTED)
                        .child(eta_info),
                ),
        )
        // Right: expand toggle
        .child(
            Button()
                .id("btn-toggle-dock")
                .child("▲ Expand Monitor Dock")
                .on_click(cx.listener(|this, _event, _window, cx| {
                    this.state.monitor_expanded = true;
                    cx.notify();
                })),
        )
}

fn render_full_dock(
    state: &AppState,
    cx: &Context<AppView>,
    viewport_h: f32,
) -> blenderui::element::Div {
    let dock_h = rn_core::config::clamp_splitter(
        "monitor_dock_h",
        state.ui_config.splitter("monitor_dock_h"),
        viewport_h,
    );
    let active_job_name = state
        .active_job_id
        .as_ref()
        .and_then(|id| state.queue_state.jobs.iter().find(|j| &j.id == id))
        .map(|j| j.name.clone())
        .unwrap_or_else(|| "Queue Idle".to_string());

    div()
        .id("layer-preview-dock")
        .styled()
        .flex_none()
        .w_full()
        .h(px(dock_h))
        .bg(theme::BG_PANEL)
        .flex()
        .flex_col()
        .child(horizontal_divider(
            "splitter-monitor-dock",
            "monitor_dock_h",
            -1.0,
            cx,
        ))
        // Dock Header: Tabs + Info + Collapse
        .child(
            div()
                .w_full()
                .min_h(px(34.0))
                .flex_none()
                .bg(theme::BG_HEADER)
                .border_b_1()
                .border_color(theme::BORDER)
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .px(px(10.0))
                .py(px(4.0))
                // Tabs
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .child(render_dock_tab(
                            "Preview",
                            state.active_dock_tab == DockTab::Preview,
                            "btn-dock-tab-preview",
                            DockTab::Preview,
                            cx,
                        ))
                        .child(render_dock_tab(
                            "Frame Times",
                            state.active_dock_tab == DockTab::FrameTimes,
                            "btn-dock-tab-frametimes",
                            DockTab::FrameTimes,
                            cx,
                        ))
                        .child(render_dock_tab(
                            "Console & Log",
                            state.active_dock_tab == DockTab::Console,
                            "btn-dock-tab-console",
                            DockTab::Console,
                            cx,
                        )),
                )
                // Middle info
                .child(
                    span()
                        .text_xs()
                        .text_color(theme::TEXT_MUTED)
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .child(format!("Active: {}", active_job_name)),
                )
                // Collapse button
                .child(
                    Button()
                        .id("btn-toggle-dock")
                        .child("▼ Collapse Dock")
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.state.monitor_expanded = false;
                            cx.notify();
                        })),
                ),
        )
        // Dock Content Viewport
        .child(
            div()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .p(px(8.0))
                .overflow_y_scroll()
                .child(match state.active_dock_tab {
                    DockTab::Preview => render_preview_tab(state, cx),
                    DockTab::FrameTimes => render_sparkline(&state.frame_times),
                    DockTab::Console => render_console_tab(state),
                }),
        )
}

fn render_dock_tab(
    title: &'static str,
    is_active: bool,
    id_str: &'static str,
    tab: DockTab,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    let (bg, text_color, border) = if is_active {
        (theme::BG_SELECTED, theme::TEXT_PRIMARY, theme::ACCENT_BLUE)
    } else {
        (theme::BG_HEADER, theme::TEXT_MUTED, theme::BORDER)
    };

    div()
        .id(id_str)
        .px(px(10.0))
        .py(px(4.0))
        .rounded_sm()
        .bg(bg)
        .border_1()
        .border_color(border)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _event, _window, cx| {
            this.state.active_dock_tab = tab;
            cx.notify();
        }))
        .child(
            span()
                .text_xs()
                .font_medium()
                .text_color(text_color)
                .child(title),
        )
}

fn render_preview_tab(state: &AppState, cx: &Context<AppView>) -> blenderui::element::Div {
    let preview = &state.preview;
    let last_frames = state.last_frames_dir.clone();
    let sample_str = state
        .current_sample
        .map(|(cur, tot)| format!("Sample {}/{}", cur, tot));

    let mut canvas = div()
        .id("preview-frame")
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .h_full()
        .overflow_hidden()
        .bg(theme::BG_INPUT)
        .border_1()
        .border_color(theme::BORDER)
        .rounded_sm()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .p(px(8.0))
        .gap(px(4.0));

    if let Some(image) = &preview.image {
        canvas = canvas.on_click(cx.listener(|this, _e, _w, cx| {
            this.state.open_preview_in_sequence_player(None);
            cx.notify();
        }));
        canvas = canvas.child(
            img()
                .image(image.clone())
                .w_full()
                .h(px(88.0))
                .style("object-fit: contain;"),
        );
        let label = if preview.is_video {
            "Video preview (first frame, extracted with ffmpeg)"
        } else {
            "Last finished frame"
        };
        let mut title = span()
            .text_xs()
            .font_bold()
            .text_color(theme::TEXT_PRIMARY)
            .child(label);
        if preview.tone_mapped && !preview.is_video {
            title = title.child(" · tone-mapped preview");
        }
        canvas = canvas.child(title);
        let mut detail = preview
            .file_name
            .clone()
            .unwrap_or_else(|| "frame".to_string());
        if !preview.is_video {
            if let Some(frame) = preview.frame {
                let total = preview
                    .total_frames
                    .map(|t| format!(" of {}", t))
                    .unwrap_or_default();
                detail = format!("Frame {}{} · {}", frame, total, detail);
            }
        }
        if let Some(sample) = &sample_str {
            detail = format!("{} · {}", detail, sample);
        }
        canvas = canvas.child(
            span()
                .text_xs()
                .text_color(theme::TEXT_MUTED)
                .truncate()
                .child(detail),
        );
        canvas = canvas.child(
            span()
                .text_xs()
                .text_color(theme::TEXT_MUTED)
                .child("Click to open in Sequence Viewer"),
        );
    } else {
        let status = if preview.is_video && !preview.video_finished {
            "Video output: preview after the job finishes".to_string()
        } else if preview.decoding {
            match (preview.frame, &preview.file_name) {
                (Some(f), Some(name)) if f != crate::state::VIDEO_THUMB_FRAME => {
                    format!("Decoding frame {}: {}", f, name)
                }
                _ if preview.video_finished => {
                    "Extracting video thumbnail with ffmpeg...".to_string()
                }
                _ => "Decoding preview frame...".to_string(),
            }
        } else if let Some(err) = &preview.error {
            format!("Preview unavailable: {}", err)
        } else {
            "Waiting for the first frame".to_string()
        };
        canvas = canvas.child(
            span()
                .text_xs()
                .font_bold()
                .text_color(theme::TEXT_PRIMARY)
                .child(status),
        );
        if let Some(name) = &preview.file_name {
            canvas = canvas.child(
                span()
                    .text_xs()
                    .text_color(theme::TEXT_MUTED)
                    .truncate()
                    .child(name.clone()),
            );
        }
        if let Some(sample) = &sample_str {
            canvas = canvas.child(
                span()
                    .text_xs()
                    .text_color(theme::TEXT_MUTED)
                    .child(sample.clone()),
            );
        }
        let mut browse = div().flex().flex_row().items_center().gap(px(6.0)).child(
            Button()
                .id("btn-preview-choose-frames")
                .child("Choose Frames Folder…")
                .on_click(cx.listener(|this, _e, _w, cx| {
                    this.state.prompt_sequence_folder();
                    cx.notify();
                })),
        );
        if last_frames.is_some() {
            browse = browse.child(
                Button()
                    .id("btn-preview-view-frames")
                    .child("View Frames")
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        if let Some(dir) = this.state.last_frames_dir.clone() {
                            this.state.open_sequence_folder(&dir);
                        }
                        cx.notify();
                    })),
            );
        }
        canvas = canvas.child(browse);
    }

    // Real values only: no frame buffer exists in Blender background mode.
    let resolution = preview
        .resolution
        .map(|(w, h)| format!("Resolution: {} x {}", w, h))
        .unwrap_or_else(|| "Resolution: --".to_string());
    let engine = preview
        .engine
        .clone()
        .map(|e| format!("Engine: {}", e))
        .unwrap_or_else(|| "Engine: --".to_string());
    let job_name = preview
        .job_name
        .clone()
        .unwrap_or_else(|| "No active job".to_string());
    let metrics_h = state.ui_config.splitter("preview_metrics_h");
    let metrics = div()
        .id("render-metrics")
        .flex_none()
        .w_full()
        .h(px(metrics_h))
        .min_h(px(0.0))
        .overflow_y_scroll()
        .bg(theme::BG_PANEL)
        .border_1()
        .border_color(theme::BORDER)
        .rounded_sm()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            span()
                .text_xs()
                .font_bold()
                .text_color(theme::TEXT_PRIMARY)
                .child("Render Metrics"),
        )
        .child(
            span()
                .text_xs()
                .text_color(theme::TEXT_SECONDARY)
                .style("overflow-wrap: anywhere;")
                .child(format!("Job: {}", job_name)),
        )
        .child(
            span()
                .text_xs()
                .text_color(theme::TEXT_SECONDARY)
                .style("overflow-wrap: anywhere;")
                .child(resolution),
        )
        .child(
            span()
                .text_xs()
                .text_color(theme::TEXT_SECONDARY)
                .style("overflow-wrap: anywhere;")
                .child(engine),
        );
    let metrics = if let Some((cur, tot)) = state.current_sample {
        metrics.child(
            span()
                .text_xs()
                .text_color(theme::TEXT_MUTED)
                .child(format!("Sample {}/{}", cur, tot)),
        )
    } else {
        metrics
    };

    div()
        .styled()
        .h_full()
        .min_h(px(0.0))
        .w_full()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(canvas)
        .child(horizontal_divider(
            "splitter-preview-metrics",
            "preview_metrics_h",
            1.0,
            cx,
        ))
        .child(metrics)
}

fn render_console_tab(state: &AppState) -> blenderui::element::Div {
    // Cached snapshot: rebuilt only when a new log line arrives, so this frame
    // costs one Arc clone instead of copying the whole log.
    let logs_clone = state.console_view();
    let count = logs_clone.len();

    div()
        .styled()
        .w_full()
        .h_full()
        .bg(theme::BG_INPUT)
        .border_1()
        .border_color(theme::BORDER)
        .rounded_sm()
        .p(px(6.0))
        .overflow_y_scroll()
        .child(
            uniform_list("console_logs", count, move |range, _window, _cx| {
                range
                    .filter_map(|i| logs_clone.get(i))
                    .map(|log| {
                        let color = if log.is_error {
                            theme::ACCENT_RED
                        } else {
                            theme::TEXT_SECONDARY
                        };

                        div()
                            .h(px(20.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                span()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(if log.is_error {
                                        theme::ACCENT_RED
                                    } else {
                                        theme::TEXT_DIM
                                    })
                                    .child(format!("[{}]", log.stream)),
                            )
                            .child(span().text_xs().text_color(color).child(log.line.clone()))
                    })
                    .collect::<Vec<_>>()
            })
            .item_height(px(20.0))
            .w_full(),
        )
}
