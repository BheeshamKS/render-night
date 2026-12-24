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

use super::theme;
use super::AppView;
use crate::state::AppState;
use rn_core::schemas::convert::ConvertPreset;
use rn_core::schemas::queue_state::JobKind;
use rn_grade::export::ExportFormat;

pub fn render_grade_export_modal(
    state: &AppState,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    let f = &state.grade_export;
    let active_grade = state.queue_state.jobs.iter().find(|j| {
        j.kind == JobKind::Grade && j.status == rn_core::schemas::queue_state::JobStatus::Active
    });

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
                    Button()
                        .id(format!("grade-export-format-{}", fmt.as_str()))
                        .child(if selected {
                            format!("● {}", fmt.label())
                        } else {
                            fmt.label().to_string()
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.grade_export.format = fmt;
                            this.state.grade_export.error = None;
                            cx.notify();
                        }))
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
                    Button()
                        .id(format!("grade-export-device-{dev}"))
                        .child(if selected {
                            format!("● {}", dev.to_uppercase())
                        } else {
                            dev.to_uppercase()
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.grade_export.device = dev.to_string();
                            cx.notify();
                        }))
                }),
            )),
    );

    // Also make a video file (existing ffmpeg converter path)
    let video_preset = f.video_preset;
    body = body.child(
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div().flex().flex_row().items_center().gap(px(6.0)).child(
                    Button()
                        .id("grade-export-also-video")
                        .child(if f.also_video {
                            "☑ Also make a video file"
                        } else {
                            "☐ Also make a video file"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.grade_export.also_video =
                                !this.state.grade_export.also_video;
                            cx.notify();
                        })),
                ),
            )
            .child(div().flex().flex_row().flex_wrap().gap(px(6.0)).children(
                ConvertPreset::ALL.into_iter().map(|p| {
                    let selected = video_preset == p && f.also_video;
                    Button()
                        .id(format!("grade-export-video-{}", p.id()))
                        .child(if selected {
                            format!("● {}", p.label())
                        } else {
                            p.label().to_string()
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.grade_export.video_preset = p;
                            this.state.grade_export.also_video = true;
                            cx.notify();
                        }))
                }),
            )),
    );

    if let Some(err) = &f.error {
        body = body.child(
            div()
                .text_xs()
                .text_color(theme::STATUS_FAILED_TEXT)
                .child(err.clone()),
        );
    }

    // Running job progress (from the queue engine)
    if let Some(job) = active_grade {
        let pct = job.progress.clamp(0.0, 100.0);
        body = body.child(
            div()
                .p(px(10.0))
                .rounded_sm()
                .bg(theme::BG_AREA)
                .border_1()
                .border_color(theme::BORDER)
                .text_xs()
                .text_color(theme::TEXT_PRIMARY)
                .child(format!(
                    "Grading {} · {:.0}% · {}",
                    job.name,
                    pct,
                    job.status_text_or_running()
                )),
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
                        .child("Grade export"),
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
