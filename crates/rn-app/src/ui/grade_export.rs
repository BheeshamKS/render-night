// Render Night - Quick Grade "Grade export" modal (G4)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The Grade toolbar's Export button calls `state.open_grade_export()`; this
// module draws the form. Jobs are real `grade` entries in the queue engine:
// progress, ETA, pause/stop, persistence, resume, history, sound and
// post-queue actions all come from the engine.

use blenderui::components::*;
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::Context;
use blenderui::{ParentElement, Styled};

use super::controls::toggle_button_owned;
use super::theme;
use super::AppView;
use crate::state::{AppState, DepsStatus};
use rn_core::schemas::convert::ConvertPreset;
use rn_core::schemas::queue_state::JobKind;
use rn_grade::export::ExportFormat;

pub fn render_grade_export_modal(
    state: &AppState,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    let f = &state.grade_export;
    let seq_dir = state.grade.as_ref().map(|g| g.sequence_dir.clone());

    let mut body = div()
        .styled()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .max_h(px(560.0))
        .overflow_y_scroll()
        .child(
            div()
                .text_xs()
                .text_color(theme::TEXT_SECONDARY)
                .child("Grade every frame of this sequence at full resolution and write a new image sequence. Source frames are never modified, and the output folder may not be inside the source folder."),
        );

    if let Some(dir) = &seq_dir {
        body = body.child(
            div()
                .text_xs()
                .text_color(theme::TEXT_MUTED)
                .child(format!("Source: {}", dir.display())),
        );
    }

    // Output mode: two clearly separated cards with plain descriptions.
    let mode_card = |id: &'static str,
                     title: &'static str,
                     subtitle: &'static str,
                     active: bool,
                     video_only: bool,
                     cx: &Context<AppView>| {
        let card = div()
            .id(id)
            .flex_1()
            .min_w(px(0.0))
            .p(px(10.0))
            .rounded_sm()
            .bg(if active {
                theme::TOGGLE_ACTIVE_BG
            } else {
                theme::BG_AREA
            })
            .border_1()
            .border_color(if active {
                theme::TOGGLE_ACTIVE_BORDER
            } else {
                theme::BORDER
            })
            .cursor_pointer()
            .flex()
            .flex_col()
            .gap(px(3.0))
            .attr("role", "radio")
            .attr("aria-checked", if active { "true" } else { "false" })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(5.0))
                    .child(div().size(px(7.0)).rounded_full().bg(if active {
                        theme::ACCENT_BLUE_LIGHT
                    } else {
                        theme::TEXT_DIM
                    }))
                    .child(
                        span()
                            .text_xs()
                            .font_bold()
                            .text_color(theme::TEXT_PRIMARY)
                            .child(title),
                    ),
            )
            .child(
                span()
                    .text_xs()
                    .text_color(theme::TEXT_MUTED)
                    .child(subtitle),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.state.grade_export.video_only = video_only;
                this.state.grade_export.error = None;
                cx.notify();
            }));
        card
    };
    body = body.child(
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                span()
                    .text_xs()
                    .font_medium()
                    .text_color(theme::TEXT_SECONDARY)
                    .child("What do you want to export?"),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .child(mode_card(
                        "grade-export-mode-images",
                        "Export Graded Sequence",
                        "Applies current LightCraft grade; optionally encodes a graded video.",
                        !f.video_only,
                        false,
                        cx,
                    ))
                    .child(mode_card(
                        "grade-export-mode-video",
                        "Convert Source Video (No Grade)",
                        "Runs ffmpeg directly on original ungraded frames.",
                        f.video_only,
                        true,
                        cx,
                    )),
            ),
    );

    // Output folder
    let out_text = f
        .output_dir
        .as_ref()
        .map(|d| d.display().to_string())
        .unwrap_or_else(|| "No output folder selected".to_string());
    body = body.child(
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                span()
                    .text_xs()
                    .font_medium()
                    .text_color(theme::TEXT_SECONDARY)
                    .child("Output folder (default: sibling <source>_graded)"),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        Button()
                            .id("btn-grade-export-folder")
                            .child("Choose folder…")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.prompt_grade_export_folder();
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::TEXT_MUTED)
                            .child(out_text),
                    ),
            ),
    );

    if !f.video_only {
        // Format
        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    span()
                        .text_xs()
                        .font_medium()
                        .text_color(theme::TEXT_SECONDARY)
                        .child("Format"),
                )
                .child(div().flex().flex_row().flex_wrap().gap(px(6.0)).children(
                    ExportFormat::ALL.into_iter().map(|fmt| {
                        let selected = f.format == fmt;
                        toggle_button_owned(
                            cx,
                            format!("grade-export-format-{}", fmt.as_str()),
                            fmt.label().to_string(),
                            selected,
                            move |s| {
                                s.grade_export.format = fmt;
                                s.grade_export.error = None;
                            },
                        )
                    }),
                )),
        );

        // Device
        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    span()
                        .text_xs()
                        .font_medium()
                        .text_color(theme::TEXT_SECONDARY)
                        .child("Render device"),
                )
                .child(div().flex().flex_row().gap(px(6.0)).children(
                    ["auto", "gpu", "cpu"].into_iter().map(|dev| {
                        let selected = f.device == dev;
                        toggle_button_owned(
                            cx,
                            format!("grade-export-device-{dev}"),
                            dev.to_uppercase(),
                            selected,
                            move |s| {
                                s.grade_export.device = dev.to_string();
                            },
                        )
                    }),
                )),
        );
    }

    // Video options (existing ffmpeg converter path)
    let video_preset = f.video_preset;
    let show_video = f.video_only || f.also_video;
    body = body.child(
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(if f.video_only {
                div()
                    .text_xs()
                    .font_medium()
                    .text_color(theme::TEXT_SECONDARY)
                    .child("Video format (ffmpeg converts the source frames)")
            } else {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(toggle_button_owned(
                        cx,
                        "grade-export-also-video",
                        "Also make a video file".to_string(),
                        f.also_video,
                        |s| {
                            s.grade_export.also_video = !s.grade_export.also_video;
                        },
                    ))
            })
            .child(div().flex().flex_row().flex_wrap().gap(px(6.0)).children(
                ConvertPreset::ALL.into_iter().map(|p| {
                    let selected = video_preset == p && (f.video_only || f.also_video);
                    toggle_button_owned(
                        cx,
                        format!("grade-export-video-{}", p.id()),
                        p.label().to_string(),
                        selected,
                        move |s| {
                            s.grade_export.video_preset = p;
                            s.grade_export.also_video = true;
                        },
                    )
                }),
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                span()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(theme::TEXT_SECONDARY)
                                    .child("FPS"),
                            )
                            .child(
                                NumberField()
                                    .id("num-grade-export-fps")
                                    .value(format!("{}", f.fps))
                                    .on_change(cx.listener(
                                        |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                                            if let Ok(v) = e.value.trim().parse::<f64>() {
                                                if v.is_finite() && v > 0.0 {
                                                    this.state.grade_export.fps = v;
                                                    cx.notify();
                                                }
                                            }
                                        },
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                span()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(theme::TEXT_SECONDARY)
                                    .child("Video quality (CRF, lower is better)"),
                            )
                            .child(
                                NumberField()
                                    .id("num-grade-export-quality")
                                    .value(f.quality.to_string())
                                    .on_change(cx.listener(
                                        |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                                            if let Ok(v) = e.value.trim().parse::<u32>() {
                                                this.state.grade_export.quality = v.min(51);
                                                cx.notify();
                                            }
                                        },
                                    )),
                            ),
                    ),
            ),
    );

    // ffmpeg availability for the video step.
    if show_video && !state.converter_ffmpeg_ok {
        let status = &state.deps_setup.status;
        let failed = matches!(status, DepsStatus::Failed { .. });
        let title = match status {
            DepsStatus::Failed { .. } => "ffmpeg could not be downloaded.",
            DepsStatus::Working { .. } => "Getting ffmpeg ready…",
            _ => "ffmpeg was not found. Render Night can download it for the video step.",
        };
        let mut panel = div()
            .p(px(10.0))
            .rounded_sm()
            .bg(theme::WARNING_BG)
            .border_1()
            .border_color(theme::WARNING_BORDER)
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .text_xs()
                    .font_bold()
                    .text_color(theme::WARNING_TEXT)
                    .child(title),
            );
        if let DepsStatus::Failed { message, .. } = status {
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(theme::STATUS_FAILED_TEXT)
                    .child(message.clone()),
            );
        }
        if !status.is_working() {
            panel = panel.child(
                Button()
                    .id(if failed {
                        "btn-grade-export-ffmpeg-retry"
                    } else {
                        "btn-grade-export-ffmpeg-download"
                    })
                    .child(if failed {
                        "Retry download"
                    } else {
                        "Download ffmpeg automatically"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.start_ffmpeg_setup();
                        cx.notify();
                    })),
            );
        }
        body = body.child(panel);
    }

    if let Some(err) = &f.error {
        body = body.child(
            div()
                .text_xs()
                .text_color(theme::STATUS_FAILED_TEXT)
                .child(err.clone()),
        );
    }

    // Running job progress (from the queue engine): a real progress bar for
    // the grading step and for the ffmpeg video-encode step.
    let active_jobs: Vec<(&rn_core::schemas::queue_state::Job, &'static str)> = state
        .queue_state
        .jobs
        .iter()
        .filter(|j| j.status == rn_core::schemas::queue_state::JobStatus::Active)
        .filter_map(|j| match j.kind {
            JobKind::Grade => Some((j, "Grading")),
            JobKind::Convert => Some((j, "Encoding video")),
            _ => None,
        })
        .collect();
    for (job, verb) in active_jobs {
        let pct = job.progress.clamp(0.0, 100.0);
        body = body.child(
            div()
                .id(format!("grade-export-progress-{}", job.id))
                .p(px(10.0))
                .rounded_sm()
                .bg(theme::BG_AREA)
                .border_1()
                .border_color(theme::BORDER)
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            span()
                                .text_xs()
                                .font_bold()
                                .text_color(theme::TEXT_PRIMARY)
                                .truncate()
                                .child(format!("{} {}", verb, job.name)),
                        )
                        .child(
                            span()
                                .text_xs()
                                .text_color(theme::TEXT_SECONDARY)
                                .child(format!("{:.0}%", pct)),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(8.0))
                        .rounded_full()
                        .bg(theme::BG_INPUT)
                        .border_1()
                        .border_color(theme::BORDER)
                        .overflow_hidden()
                        .child(
                            div()
                                .id("grade-export-progress-fill")
                                .h_full()
                                .style(format!("width: {:.1}%;", pct))
                                .bg(if job.kind == JobKind::Convert {
                                    theme::ACCENT_ORANGE
                                } else {
                                    theme::ACCENT_GREEN
                                }),
                        ),
                )
                .child(
                    span()
                        .text_xs()
                        .text_color(theme::TEXT_MUTED)
                        .truncate()
                        .child(match job.kind {
                            JobKind::Convert => "ffmpeg is encoding the video…".to_string(),
                            _ => job.status_text_or_running(),
                        }),
                ),
        );
    }

    body = body.child(
        div()
            .flex()
            .flex_row()
            .gap(px(8.0))
            .child(
                Button()
                    .id("btn-grade-export-add")
                    .child("Add to Queue")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.add_grade_export_job();
                        cx.notify();
                    })),
            )
            .child(
                Button()
                    .id("btn-grade-export-add-start")
                    .child("Add & Start")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.start_grade_export_job();
                        cx.notify();
                    })),
            )
            .child(
                Button()
                    .id("btn-grade-export-close")
                    .child("Close")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.active_modal = None;
                        this.state.grade_export.error = None;
                        cx.notify();
                    })),
            ),
    );

    div()
        .styled()
        .w(px(640.0))
        .bg(theme::BG_PANEL)
        .rounded_lg()
        .border_1()
        .border_color(theme::BORDER)
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_base()
                        .font_bold()
                        .text_color(theme::TEXT_PRIMARY)
                        .child(if f.video_only {
                            "Export video from Sequence Viewer"
                        } else {
                            "Export from Sequence Viewer"
                        }),
                )
                .child(
                    Button()
                        .id("btn-close-grade-export")
                        .child("Close (Esc)")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.active_modal = None;
                            cx.notify();
                        })),
                ),
        )
        .child(body)
}

trait StatusText {
    fn status_text_or_running(&self) -> String;
}
impl StatusText for rn_core::schemas::queue_state::Job {
    fn status_text_or_running(&self) -> String {
        self.last_frame
            .map(|f| format!("frame {f}"))
            .unwrap_or_else(|| "running".to_string())
    }
}
