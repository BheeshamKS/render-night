// Render Night - Format & Proxy Converter Modal
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The card in the Tools grid calls `state.open_converter()`; this module draws
// the form. Jobs are real `convert` entries in the queue engine: progress, ETA,
// cancel, persistence and history all come from the engine, not from here.

use blenderui::components::*;
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::Context;
use blenderui::{ParentElement, Styled};

use super::theme;
use super::AppView;
use crate::state::{AppState, DepsStatus};
use rn_core::schemas::convert::ConvertPreset;
use rn_core::schemas::queue_state::JobKind;

pub fn render_converter_modal(state: &AppState, cx: &Context<AppView>) -> blenderui::element::Div {
    let f = &state.converter;
    let active_convert = state.queue_state.jobs.iter().find(|j| {
        j.kind == JobKind::Convert && j.status == rn_core::schemas::queue_state::JobStatus::Active
    });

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
                .child("Convert a numbered image sequence into a video file with ffmpeg. The job runs in the queue with progress, ETA and cancel."),
        );

    // ffmpeg setup: the app finds a working binary or downloads a pinned
    // static build into its own data folder. The package-manager command stays
    // as the last resort, never as the first instruction.
    if !state.converter_ffmpeg_ok {
        let status = &state.deps_setup.status;
        let failed = matches!(status, DepsStatus::Failed { .. });
        let title = match status {
            DepsStatus::Failed { .. } => "ffmpeg could not be downloaded.",
            DepsStatus::Working { .. } => "Getting ffmpeg ready…",
            _ => "ffmpeg was not found on this machine. Render Night can get it for you.",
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

        match status {
            DepsStatus::Working { label, .. } => {
                let pct = status.percent();
                let line = match pct {
                    Some(p) => format!("{label} {p:.0}%"),
                    None => label.clone(),
                };
                panel = panel
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(theme::TEXT_PRIMARY)
                            .child(line),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(8.0))
                            .bg(theme::BG_INPUT)
                            .rounded_xs()
                            .child(
                                div()
                                    .w(px(((520.0 * pct.unwrap_or(0.0) / 100.0).max(1.0)) as f32))
                                    .h(px(8.0))
                                    .bg(theme::ACCENT_BLUE)
                                    .rounded_xs(),
                            ),
                    );
            }
            DepsStatus::Failed { message, .. } => {
                panel = panel.child(
                    div()
                        .text_xs()
                        .text_color(theme::STATUS_FAILED_TEXT)
                        .child(message.clone()),
                );
            }
            _ => {}
        }

        if !status.is_working() {
            let button_id = if failed {
                "btn-conv-ffmpeg-retry"
            } else {
                "btn-conv-ffmpeg-download"
            };
            let button_label = if failed {
                "Retry download"
            } else {
                "Download ffmpeg automatically"
            };
            panel = panel
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            Button()
                                .id(button_id)
                                .child(button_label)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    crate::trace_event!(
                                        "UI_EVENT",
                                        "click -> node: converter-ffmpeg-download -> handler: start_ffmpeg_setup [HANDLED]"
                                    );
                                    this.state.start_ffmpeg_setup();
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::TEXT_MUTED)
                        .child(
                            "No admin rights needed. It goes into Render Night's own data folder.",
                        ),
                );
        }

        panel = panel.child(
            div()
                .text_xs()
                .text_color(theme::TEXT_SECONDARY)
                .child(format!(
                    "Install it with: {} (only needed as a last resort)",
                    AppState::converter_install_command()
                )),
        );
        body = body.child(panel);
    }

    // Input sequence
    let input_text = match (&f.input_dir, &f.input_pattern) {
        (Some(dir), Some(pattern)) => format!(
            "{} · {} · {} frame(s) starting at {}",
            dir.display(),
            pattern,
            f.frame_count,
            f.start_number
        ),
        (Some(dir), None) => format!("{} · no numbered image sequence found", dir.display()),
        (None, _) => "No input folder selected".to_string(),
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
                    .child("Input image sequence folder"),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        Button()
                            .id("btn-conv-input-folder")
                            .child("Choose folder…")
                            .on_click(cx.listener(|this, _, _, cx| {
                                crate::trace_event!(
                                    "UI_EVENT",
                                    "click -> node: btn-conv-input-folder -> handler: prompt_convert_input_folder [HANDLED]"
                                );
                                this.state.prompt_convert_input_folder();
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::TEXT_MUTED)
                            .child(input_text),
                    ),
            ),
    );

    // Output folder
    let output_text = match (&f.output_dir, &f.input_dir) {
        (Some(dir), Some(inp)) => {
            let stem = inp
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("sequence");
            format!("{}/{}.{}", dir.display(), stem, f.preset.extension())
        }
        (Some(dir), None) => dir.display().to_string(),
        (None, _) => "No output folder selected".to_string(),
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
                    .child("Output folder"),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        Button()
                            .id("btn-conv-output-folder")
                            .child("Choose folder…")
                            .on_click(cx.listener(|this, _, _, cx| {
                                crate::trace_event!(
                                    "UI_EVENT",
                                    "click -> node: btn-conv-output-folder -> handler: prompt_convert_output_folder [HANDLED]"
                                );
                                this.state.prompt_convert_output_folder();
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::TEXT_MUTED)
                            .child(output_text),
                    ),
            ),
    );

    // Format preset (only encoders the installed ffmpeg supports)
    let preset_label = if state.converter_presets.is_empty() {
        if state.converter_ffmpeg_ok {
            "No supported encoder found in ffmpeg".to_string()
        } else {
            "ffmpeg not installed".to_string()
        }
    } else {
        String::new()
    };
    let preset_widget = if state.converter_presets.is_empty() {
        div()
            .text_xs()
            .text_color(theme::TEXT_MUTED)
            .child(preset_label)
    } else {
        let mut dd = Dropdown().id("dd-conv-preset").on_change(cx.listener(
            |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                if let Some(p) = ConvertPreset::from_id(&e.value) {
                    this.state.set_convert_preset(p);
                    cx.notify();
                }
            },
        ));
        for p in &state.converter_presets {
            dd = dd.child(
                option()
                    .value(p.id())
                    .selected(*p == f.preset)
                    .child(p.label()),
            );
        }
        dd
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
                    .child("Format preset"),
            )
            .child(preset_widget),
    );

    // FPS + quality
    body = body.child(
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
                            .id("num-conv-fps")
                            .value(format!("{}", f.fps))
                            .on_change(cx.listener(
                                |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                                    if let Ok(v) = e.value.trim().parse::<f64>() {
                                        this.state.set_convert_fps(v);
                                        cx.notify();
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
                            .child("Quality (CRF, lower is better)"),
                    )
                    .child(
                        NumberField()
                            .id("num-conv-quality")
                            .value(f.quality.to_string())
                            .on_change(cx.listener(
                                |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                                    if let Ok(v) = e.value.trim().parse::<u32>() {
                                        this.state.set_convert_quality(v);
                                        cx.notify();
                                    }
                                },
                            )),
                    ),
            ),
    );

    if let Some(err) = &f.error {
        body = body.child(
            div()
                .p(px(8.0))
                .rounded_sm()
                .bg(theme::STATUS_FAILED_BG)
                .text_xs()
                .text_color(theme::STATUS_FAILED_TEXT)
                .child(err.clone()),
        );
    }

    // Active job progress, ETA and cancel
    if let Some(job) = active_convert {
        let pct = job.progress.clamp(0.0, 100.0);
        let eta_text = match state.eta_seconds {
            Some(secs) => format!("ETA {}:{:02}", secs / 60, secs % 60),
            None => "ETA —".to_string(),
        };
        body = body.child(
            div()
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
                        .justify_between()
                        .child(
                            span()
                                .text_xs()
                                .font_bold()
                                .text_color(theme::TEXT_PRIMARY)
                                .child(format!(
                                    "Converting {} · {:.0}% · {}",
                                    job.name, pct, eta_text
                                )),
                        )
                        .child(Button().id("btn-conv-cancel").child("Cancel").on_click(
                            cx.listener(|this, _, _, cx| {
                                this.state.cancel_converter();
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(8.0))
                        .bg(theme::BG_INPUT)
                        .rounded_xs()
                        .child(
                            div()
                                .w(px(((520.0 * pct / 100.0).max(1.0)) as f32))
                                .h(px(8.0))
                                .bg(theme::ACCENT_BLUE)
                                .rounded_xs(),
                        ),
                ),
        );
    }

    // Add / Start
    let ffmpeg_ok = state.converter_ffmpeg_ok;
    if ffmpeg_ok {
        body = body.child(
            div()
                .flex()
                .flex_row()
                .gap(px(8.0))
                .child(
                    Button()
                        .id("btn-conv-add")
                        .child("Add to Queue")
                        .on_click(cx.listener(|this, _, _, cx| {
                            crate::trace_event!(
                                "UI_EVENT",
                                "click -> node: btn-conv-add -> handler: add_convert_job [HANDLED]"
                            );
                            this.state.add_convert_job();
                            cx.notify();
                        })),
                )
                .child(
                    Button()
                        .id("btn-conv-add-start")
                        .child("Add & Start")
                        .on_click(cx.listener(|this, _, _, cx| {
                            crate::trace_event!(
                                "UI_EVENT",
                                "click -> node: btn-conv-add-start -> handler: start_convert_job [HANDLED]"
                            );
                            this.state.start_convert_job();
                            cx.notify();
                        })),
                ),
        );
    }

    div()
        .styled()
        .w(px(620.0))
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
                        .child("Format & Proxy Converter"),
                )
                .child(
                    Button()
                        .id("btn-close-converter")
                        .child("Close (Esc)")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.active_modal = None;
                            cx.notify();
                        })),
                ),
        )
        .child(body)
}
