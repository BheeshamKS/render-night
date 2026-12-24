// Render Night - Slide-Over Job Properties Editor
// SPDX-License-Identifier: GPL-3.0-or-later

use blenderui::components::*;
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::{Context, WeakEntity};
use blenderui::{ParentElement, Styled};

use super::theme;
use super::tooltip::attach_tooltip;
use crate::state::AppState;
use crate::AppView;
use rn_core::ranges::FrameRangeMode;
use rn_core::schemas::inspect::{InspectOutput, RnaPropertyMeta};
use rn_core::schemas::queue_state::Job;

pub fn render_job_editor(
    job: &Job,
    state: &AppState,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    let drawer_w = state.ui_config.splitter("job_drawer_w");
    let inspect_scene = job.inspect.as_ref().and_then(|v| {
        let out: Option<InspectOutput> = serde_json::from_value(v.clone()).ok();
        out.and_then(|o| o.scenes.into_iter().next())
    });

    let current_engine = job
        .overrides
        .get("scene.render.engine")
        .and_then(|v| v.as_str())
        .or(job.engine.as_deref())
        .unwrap_or("CYCLES")
        .to_string();

    let is_cycles = current_engine.to_uppercase().contains("CYCLES");
    let range_mode = job
        .range_config
        .as_ref()
        .map(|c| c.mode)
        .unwrap_or_default();
    let job_id = job.id.clone();
    let weak = cx.weak_entity();
    let range_start = job.range.start;
    let range_end = job.range.end;
    let range_step = job.range.step;

    let current_device = job
        .overrides
        .get("scene.cycles.device")
        .and_then(|v| v.as_str())
        .or(job.device.as_deref())
        .unwrap_or("GPU")
        .to_string();

    let res_x = job
        .overrides
        .get("scene.render.resolution_x")
        .and_then(|v| v.as_u64())
        .unwrap_or_else(|| {
            inspect_scene
                .as_ref()
                .map(|s| s.resolution_x as u64)
                .unwrap_or(1920)
        });

    let res_y = job
        .overrides
        .get("scene.render.resolution_y")
        .and_then(|v| v.as_u64())
        .unwrap_or_else(|| {
            inspect_scene
                .as_ref()
                .map(|s| s.resolution_y as u64)
                .unwrap_or(1080)
        });

    let res_pct = job
        .overrides
        .get("scene.render.resolution_percentage")
        .and_then(|v| v.as_f64())
        .unwrap_or(100.0);

    let samples = job
        .overrides
        .get("scene.cycles.samples")
        .and_then(|v| v.as_i64())
        .unwrap_or(128);

    let output_path = job
        .overrides
        .get("scene.render.filepath")
        .and_then(|v| v.as_str())
        .or(job.output_dir.as_deref())
        .unwrap_or("//render/")
        .to_string();

    // Live preview of the final per-frame path, expanded the same way the
    // runner expands it.
    let preview_ctx = rn_core::ranges::context_for(
        std::path::Path::new(&job.blend_path),
        job.overrides.get("scene.name").and_then(|v| v.as_str()),
        job.overrides.get("camera").and_then(|v| v.as_str()),
    );
    let is_file_pattern = output_path.contains('#') || output_path.contains('.');
    let output_preview = match rn_core::ranges::expand_frame_path(&output_path, &preview_ctx, 1) {
        Ok(p) if is_file_pattern => p,
        Ok(p) => std::path::Path::new(&p)
            .join(format!("{}_0001.png", preview_ctx.scene))
            .to_string_lossy()
            .to_string(),
        Err(tokens) => format!(
            "Unknown token {} will make Blender fail. Remove it from the path.",
            tokens.join(", ")
        ),
    };

    div()
        .styled()
        .flex_none()
        .w(px(drawer_w))
        .h_full()
        .min_h(px(0.0))
        .bg(theme::BG_PANEL)
        .border_l_1()
        .border_color(theme::BORDER)
        .flex()
        .flex_col()
        // Header
        .child(
            div()
                .w_full()
                .min_h(px(40.0))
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
                .px(px(12.0))
                .py(px(4.0))
                .child(
                    div().flex().flex_row().items_center().gap(px(6.0)).child(
                        span()
                            .text_sm()
                            .font_bold()
                            .text_color(theme::TEXT_PRIMARY)
                            .child("Job Settings"),
                    ),
                )
                .child(
                    Button()
                        .id("btn-close-editor")
                        .child("Close")
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            this.state.close_editor();
                            cx.notify();
                        })),
                ),
        )
        // Scrollable settings body. `flex_1` + `min_h(0)` keeps the scroller
        // bounded by the panel; without it the content grows past the window
        // and the bottom of ALL SETTINGS is unreachable.
        .child(
            div()
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                // Job Filename summary
                .child(
                    div()
                        .p(px(8.0))
                        .rounded_sm()
                        .bg(theme::BG_INPUT)
                        .border_1()
                        .border_color(theme::BORDER)
                        .child({
                            let mut target = span()
                                .flex()
                                .flex_col()
                                .justify_center()
                                .text_xs()
                                .font_semibold()
                                .text_color(theme::TEXT_PRIMARY)
                                .truncate();
                            if job.name.chars().any(|c| (c as u32) > 0x0590) {
                                target = target.font_family("arabic");
                            }
                            target.child(format!("Target: {}", job.name))
                        }),
                )
                // SECTION 1: ESSENTIALS
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            span()
                                .text_xs()
                                .font_bold()
                                .uppercase()
                                .text_color(theme::TEXT_MUTED)
                                .child("Essentials"),
                        )
                        // Save the current overrides as a reusable Render Preset.
                        .child(render_preset_save_row(state, cx))
                        // Render Engine
                        .child(render_setting_row(
                            weak,
                            &job_id,
                            "scene.render.engine",
                            "Render Engine",
                            job.overrides.contains_key("scene.render.engine"),
                            Dropdown()
                                .id("dd-job-engine")
                                .on_change({
                                    let j = job_id.clone();
                                    cx.listener(
                                        move |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                                            this.state.set_job_override(
                                                &j,
                                                "scene.render.engine",
                                                serde_json::json!(e.value),
                                            );
                                            cx.notify();
                                        },
                                    )
                                })
                                .child(option().value("CYCLES").selected(is_cycles).child("Cycles"))
                                .child(
                                    option()
                                        .value("BLENDER_EEVEE_NEXT")
                                        .selected(!is_cycles)
                                        .child("EEVEE"),
                                )
                                .child(option().value("BLENDER_WORKBENCH").child("Workbench")),
                        ))
                        // Compute Device
                        .child(render_setting_row(
                            weak,
                            &job_id,
                            "scene.cycles.device",
                            "Compute Device",
                            job.overrides.contains_key("scene.cycles.device"),
                            Dropdown()
                                .id("dd-job-device")
                                .on_change({
                                    let j = job_id.clone();
                                    cx.listener(
                                        move |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                                            this.state.set_job_override(
                                                &j,
                                                "scene.cycles.device",
                                                serde_json::json!(e.value),
                                            );
                                            cx.notify();
                                        },
                                    )
                                })
                                .child(
                                    option()
                                        .value("GPU")
                                        .selected(current_device.contains("GPU"))
                                        .child("GPU Compute"),
                                )
                                .child(
                                    option()
                                        .value("CPU")
                                        .selected(current_device.contains("CPU"))
                                        .child("CPU"),
                                ),
                        ))
                        // Resolution X & Y
                        .child(
                            div()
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
                                            span()
                                                .text_xs()
                                                .font_medium()
                                                .text_color(theme::TEXT_SECONDARY)
                                                .child("Resolution (X × Y)"),
                                        )
                                        .child(
                                            if job
                                                .overrides
                                                .contains_key("scene.render.resolution_x")
                                                || job
                                                    .overrides
                                                    .contains_key("scene.render.resolution_y")
                                            {
                                                span()
                                                    .text_xs()
                                                    .text_color(theme::CHANGES_TEXT)
                                                    .child("modified")
                                            } else {
                                                span()
                                            },
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child({
                                            let j = job_id.clone();
                                            NumberField()
                                                .id("num-res-x")
                                                .value(res_x.to_string())
                                                .on_change(cx.listener(
                                                    move |this,
                                                          e: &blenderui::events::ChangeEvent,
                                                          _w,
                                                          cx| {
                                                        if let Ok(v) = e.value.trim().parse::<u64>()
                                                        {
                                                            this.state.set_job_override(
                                                                &j,
                                                                "scene.render.resolution_x",
                                                                serde_json::json!(v),
                                                            );
                                                            cx.notify();
                                                        }
                                                    },
                                                ))
                                        })
                                        .child(
                                            span()
                                                .text_xs()
                                                .text_color(theme::TEXT_MUTED)
                                                .child("×"),
                                        )
                                        .child({
                                            let j = job_id.clone();
                                            NumberField()
                                                .id("num-res-y")
                                                .value(res_y.to_string())
                                                .on_change(cx.listener(
                                                    move |this,
                                                          e: &blenderui::events::ChangeEvent,
                                                          _w,
                                                          cx| {
                                                        if let Ok(v) = e.value.trim().parse::<u64>()
                                                        {
                                                            this.state.set_job_override(
                                                                &j,
                                                                "scene.render.resolution_y",
                                                                serde_json::json!(v),
                                                            );
                                                            cx.notify();
                                                        }
                                                    },
                                                ))
                                        }),
                                ),
                        )
                        // Resolution Percentage
                        .child(render_setting_row(
                            weak,
                            &job_id,
                            "scene.render.resolution_percentage",
                            "Resolution Scale %",
                            job.overrides
                                .contains_key("scene.render.resolution_percentage"),
                            {
                                let j = job_id.clone();
                                NumberSlider()
                                    .id("slider-res-pct")
                                    .min(25.0)
                                    .max(200.0)
                                    .value(res_pct.to_string())
                                    .on_change(cx.listener(
                                        move |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                                            if let Ok(v) = e.value.trim().parse::<f64>() {
                                                this.state.set_job_override(
                                                    &j,
                                                    "scene.render.resolution_percentage",
                                                    serde_json::json!(v.round() as i64),
                                                );
                                                cx.notify();
                                            }
                                        },
                                    ))
                            },
                        ))
                        // Frame Range mode: Scene Default, Range or one still.
                        .child(render_setting_row(
                            weak,
                            &job_id,
                            "frame_range.mode",
                            "Frame Range Mode",
                            false,
                            Dropdown()
                                .id("dd-range-mode")
                                .on_change({
                                    let j = job_id.clone();
                                    cx.listener(
                                        move |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                                            let mode = match e.value.as_str() {
                                                "simple" => FrameRangeMode::Simple,
                                                "single" => FrameRangeMode::SingleStill,
                                                _ => FrameRangeMode::SceneDefault,
                                            };
                                            this.state.set_job_range_mode(&j, mode);
                                            cx.notify();
                                        },
                                    )
                                })
                                .child(
                                    option()
                                        .value("scene_default")
                                        .selected(range_mode == FrameRangeMode::SceneDefault)
                                        .child("Scene Default"),
                                )
                                .child(
                                    option()
                                        .value("simple")
                                        .selected(range_mode == FrameRangeMode::Simple)
                                        .child("Range (Start · End · Step)"),
                                )
                                .child(
                                    option()
                                        .value("single")
                                        .selected(range_mode == FrameRangeMode::SingleStill)
                                        .child("Single Frame"),
                                ),
                        ))
                        // Frame Range (Start, End, Step)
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
                                        .child("Frame Range (Start · End · Step)"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child({
                                            let j = job_id.clone();
                                            NumberField()
                                                .id("num-range-start")
                                                .value(range_start.to_string())
                                                .on_change(cx.listener(
                                                    move |this,
                                                          e: &blenderui::events::ChangeEvent,
                                                          _w,
                                                          cx| {
                                                        if let Ok(v) = e.value.trim().parse::<i32>()
                                                        {
                                                            this.state.set_job_frame_range(
                                                                &j,
                                                                v,
                                                                range_end,
                                                                range_step,
                                                            );
                                                            cx.notify();
                                                        }
                                                    },
                                                ))
                                        })
                                        .child(
                                            span()
                                                .text_xs()
                                                .text_color(theme::TEXT_MUTED)
                                                .child(".."),
                                        )
                                        .child({
                                            let j = job_id.clone();
                                            NumberField()
                                                .id("num-range-end")
                                                .value(range_end.to_string())
                                                .on_change(cx.listener(
                                                    move |this,
                                                          e: &blenderui::events::ChangeEvent,
                                                          _w,
                                                          cx| {
                                                        if let Ok(v) = e.value.trim().parse::<i32>()
                                                        {
                                                            this.state.set_job_frame_range(
                                                                &j,
                                                                range_start,
                                                                v,
                                                                range_step,
                                                            );
                                                            cx.notify();
                                                        }
                                                    },
                                                ))
                                        })
                                        .child(
                                            span()
                                                .text_xs()
                                                .text_color(theme::TEXT_MUTED)
                                                .child("+"),
                                        )
                                        .child({
                                            let j = job_id.clone();
                                            NumberField()
                                                .id("num-range-step")
                                                .value(range_step.to_string())
                                                .on_change(cx.listener(
                                                    move |this,
                                                          e: &blenderui::events::ChangeEvent,
                                                          _w,
                                                          cx| {
                                                        if let Ok(v) = e.value.trim().parse::<i32>()
                                                        {
                                                            this.state.set_job_frame_range(
                                                                &j,
                                                                range_start,
                                                                range_end,
                                                                v,
                                                            );
                                                            cx.notify();
                                                        }
                                                    },
                                                ))
                                        }),
                                ),
                        )
                        // Samples (Engine-specific)
                        .child(render_setting_row(
                            weak,
                            &job_id,
                            if is_cycles {
                                "scene.cycles.samples"
                            } else {
                                "scene.eevee.taa_render_samples"
                            },
                            if is_cycles {
                                "Cycles Render Samples"
                            } else {
                                "EEVEE TAA Samples"
                            },
                            job.overrides.contains_key("scene.cycles.samples"),
                            {
                                let j = job_id.clone();
                                let key = if is_cycles {
                                    "scene.cycles.samples"
                                } else {
                                    "scene.eevee.taa_render_samples"
                                };
                                NumberField()
                                    .id("num-samples")
                                    .value(samples.to_string())
                                    .on_change(cx.listener(
                                        move |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                                            if let Ok(v) = e.value.trim().parse::<i64>() {
                                                this.state.set_job_override(
                                                    &j,
                                                    key,
                                                    serde_json::json!(v),
                                                );
                                                cx.notify();
                                            }
                                        },
                                    ))
                            },
                        ))
                        // Output folder: native picker, never an in-app browser.
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.0))
                                .py(px(4.0))
                                .child({
                                    let j_folder = job_id.clone();
                                    Button()
                                        .id("btn-choose-output-folder")
                                        .child("Choose folder…")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.state.prompt_output_folder(&j_folder);
                                            cx.notify();
                                        }))
                                })
                                .child(
                                    div()
                                        .text_xs()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .style("overflow-wrap: anywhere;")
                                        .text_color(if output_preview.contains("Unknown token") {
                                            theme::STATUS_FAILED_TEXT
                                        } else {
                                            theme::TEXT_MUTED
                                        })
                                        .child(output_preview.clone()),
                                ),
                        )
                        // Output Path
                        .child(render_setting_row(
                            weak,
                            &job_id,
                            "scene.render.filepath",
                            "Output Directory & Pattern",
                            job.overrides.contains_key("scene.render.filepath"),
                            {
                                let j = job_id.clone();
                                TextField()
                                    .id("txt-output-pattern")
                                    .value(output_path)
                                    .on_change(cx.listener(
                                        move |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                                            this.state.set_job_override(
                                                &j,
                                                "scene.render.filepath",
                                                serde_json::json!(e.value),
                                            );
                                            cx.notify();
                                        },
                                    ))
                            },
                        ))
                        // Optional post-step: stitch the rendered frames to MP4.
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    span()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(theme::TEXT_SECONDARY)
                                        .child("Stitch to MP4 when finished"),
                                )
                                .child({
                                    let j = job_id.clone();
                                    let next = !job.stitch_to_mp4;
                                    Button()
                                        .id("btn-toggle-stitch-mp4")
                                        .child(if job.stitch_to_mp4 { "On" } else { "Off" })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.state.set_job_stitch_to_mp4(&j, next);
                                            cx.notify();
                                        }))
                                }),
                        ),
                )
                // SECTION 2: ALL SETTINGS (SCHEMA-DRIVEN RNA METADATA - COLLAPSED)
                .child(
                    details()
                        .child(
                            summary()
                                .text_xs()
                                .font_bold()
                                .uppercase()
                                .text_color(theme::TEXT_MUTED)
                                .child("All Settings (RNA Schema-Driven)"),
                        )
                        .child(
                            div()
                                .pt(px(8.0))
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .children(render_schema_properties(job, is_cycles, weak, cx)),
                        ),
                ),
        )
}

/// `Save as Preset…` row in the Job Settings drawer: name field + button.
fn render_preset_save_row(state: &AppState, cx: &Context<AppView>) -> blenderui::element::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .p(px(8.0))
        .rounded_sm()
        .bg(theme::BG_AREA)
        .border_1()
        .border_color(theme::BORDER)
        .child(
            span()
                .text_xs()
                .font_medium()
                .text_color(theme::TEXT_SECONDARY)
                .child("Save current overrides as a Render Preset"),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(
                    div().flex_1().min_w(px(0.0)).child(
                        TextField()
                            .id("txt-preset-name")
                            .placeholder("Preset name…")
                            .value(state.preset_name_input.clone())
                            .on_change(cx.listener(
                                |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                                    this.state.set_preset_name_input(&e.value);
                                    cx.notify();
                                },
                            )),
                    ),
                )
                .child(
                    Button()
                        .id("btn-save-as-preset")
                        .child("Save as Preset…")
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            crate::trace_event!(
                                "UI_EVENT",
                                "click -> node: btn-save-as-preset -> handler: save_preset_from_editing_job [HANDLED]"
                            );
                            this.state.save_preset_from_editing_job();
                            cx.notify();
                        })),
                ),
        )
}

/// A property Blender will not accept as an override: shown, but disabled
/// with a tooltip that says why.
fn render_readonly_row(
    weak: WeakEntity<AppView>,
    key: &str,
    label: &str,
    value: String,
) -> blenderui::element::Div {
    let tip_id = format!("rna-ro-{}", key.replace('.', "-"));
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .child(
                    div().flex_1().min_w(px(0.0)).child(attach_tooltip(
                        span()
                            .text_xs()
                            .font_medium()
                            .text_color(theme::TEXT_MUTED)
                            .child(label.to_string()),
                        weak,
                        tip_id,
                        "Read-only in Blender: this property cannot be set by a render override",
                    )),
                )
                .child(
                    span()
                        .text_xs()
                        .text_color(theme::TEXT_DIM)
                        .child("read-only"),
                ),
        )
        .child(
            TextField()
                .id(format!("rna-ro-input-{}", key.replace('.', "-")))
                .value(value)
                .disabled(true),
        )
}

fn render_setting_row(
    weak: WeakEntity<AppView>,
    job_id: &str,
    reset_key: &str,
    label: &str,
    is_modified: bool,
    widget: blenderui::element::Div,
) -> blenderui::element::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .child(
                    span()
                        .text_xs()
                        .font_medium()
                        .text_color(theme::TEXT_SECONDARY)
                        .flex_1()
                        .min_w(px(0.0))
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_none()
                        .items_center()
                        .gap(px(4.0))
                        .child(if is_modified {
                            span()
                                .text_xs()
                                .text_color(theme::CHANGES_TEXT)
                                .child("modified")
                        } else {
                            span()
                        })
                        .child(if is_modified {
                            let j = job_id.to_string();
                            let k = reset_key.to_string();
                            Button()
                                .id(format!("btn-reset-{}", k))
                                .child("Reset")
                                .on_click(move |_e, _window, app| {
                                    let j = j.clone();
                                    let k = k.clone();
                                    weak.update(app, |view, cx| {
                                        view.state.reset_job_override(&j, &k);
                                        cx.notify();
                                    });
                                })
                        } else {
                            div()
                        }),
                ),
        )
        .child(widget)
}

fn render_schema_properties(
    job: &Job,
    is_cycles: bool,
    weak: WeakEntity<AppView>,
    cx: &Context<AppView>,
) -> Vec<blenderui::element::Div> {
    let inspect_out: Option<InspectOutput> = job
        .inspect
        .as_ref()
        .and_then(|v| serde_json::from_value(v.clone()).ok());

    let scene = match inspect_out.and_then(|o| o.scenes.into_iter().next()) {
        Some(s) => s,
        None => return Vec::new(),
    };

    let mut rows = Vec::new();

    // Iterate every map in sorted key order: HashMap order is not stable
    // between renders, which made ALL SETTINGS reshuffle on each frame.
    // 1. General Render RNA struct
    let mut render_props: Vec<_> = scene.render.iter().collect();
    render_props.sort_by(|a, b| a.0.cmp(b.0));
    for (prop_name, meta) in render_props {
        let key = format!("scene.render.{}", prop_name);
        rows.push(render_rna_field(&key, prop_name, meta, job, weak, cx));
    }

    // 2. Image Settings RNA struct
    let mut image_props: Vec<_> = scene.image_settings.iter().collect();
    image_props.sort_by(|a, b| a.0.cmp(b.0));
    for (prop_name, meta) in image_props {
        let key = format!("scene.image_settings.{}", prop_name);
        rows.push(render_rna_field(&key, prop_name, meta, job, weak, cx));
    }

    // 3. Engine-Aware RNA Struct: Cycles vs EEVEE
    if is_cycles {
        let mut cycles_props: Vec<_> = scene.cycles.iter().collect();
        cycles_props.sort_by(|a, b| a.0.cmp(b.0));
        for (prop_name, meta) in cycles_props {
            let key = format!("scene.cycles.{}", prop_name);
            rows.push(render_rna_field(&key, prop_name, meta, job, weak, cx));
        }
    } else {
        let mut eevee_props: Vec<_> = scene.eevee.iter().collect();
        eevee_props.sort_by(|a, b| a.0.cmp(b.0));
        for (prop_name, meta) in eevee_props {
            let key = format!("scene.eevee.{}", prop_name);
            rows.push(render_rna_field(&key, prop_name, meta, job, weak, cx));
        }
    }

    rows
}

fn render_rna_field(
    full_key: &str,
    prop_name: &str,
    meta: &RnaPropertyMeta,
    job: &Job,
    weak: WeakEntity<AppView>,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    let is_modified = job.overrides.contains_key(full_key);
    let label = meta.name.as_deref().unwrap_or(prop_name);
    let field_id = format!("rna-{}", full_key.replace('.', "-"));

    let prop_type = meta.property_type.as_deref().unwrap_or("STRING");

    // Blender metadata that is not a settable scalar or enum cannot be part of
    // an override. Show it, disabled, instead of a control that does nothing.
    let writable = matches!(prop_type, "ENUM" | "BOOLEAN" | "INT" | "FLOAT" | "STRING");
    if !writable {
        return render_readonly_row(weak, full_key, label, format_value(&meta.value));
    }

    let job_id = job.id.clone();
    let key = full_key.to_string();

    let widget = match prop_type {
        "ENUM" => {
            let active_val = job
                .overrides
                .get(full_key)
                .and_then(|v| v.as_str().map(|s| s.to_string()))
                .or_else(|| meta.value.as_str().map(|s| s.to_string()))
                .unwrap_or_default();

            let mut dd = Dropdown().id(field_id).on_change({
                let j = job_id.clone();
                let k = key.clone();
                cx.listener(move |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                    this.state
                        .set_job_override(&j, &k, serde_json::json!(e.value));
                    cx.notify();
                })
            });
            if let Some(items) = &meta.enum_items {
                for item in items {
                    dd = dd.child(
                        option()
                            .value(item.identifier.clone())
                            .selected(item.identifier == active_val)
                            .child(item.name.clone()),
                    );
                }
            } else {
                dd = dd.child(
                    option()
                        .value(active_val.clone())
                        .selected(true)
                        .child(active_val),
                );
            }
            dd
        }
        "BOOLEAN" => {
            let active_bool = job
                .overrides
                .get(full_key)
                .and_then(|v| v.as_bool())
                .or_else(|| meta.value.as_bool())
                .unwrap_or(false);

            Checkbox().id(field_id).checked(active_bool).on_change({
                let j = job_id.clone();
                let k = key.clone();
                cx.listener(move |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                    this.state
                        .set_job_override(&j, &k, serde_json::json!(e.checked));
                    cx.notify();
                })
            })
        }
        "INT" | "FLOAT" => {
            let active_num = job
                .overrides
                .get(full_key)
                .and_then(|v| v.as_f64())
                .or_else(|| meta.value.as_f64())
                .unwrap_or(0.0);
            let is_int = prop_type == "INT";
            let on_change = {
                let j = job_id.clone();
                let k = key.clone();
                cx.listener(move |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                    let Ok(raw) = e.value.trim().parse::<f64>() else {
                        return;
                    };
                    let value = if is_int {
                        serde_json::json!(raw.round() as i64)
                    } else {
                        serde_json::json!(raw)
                    };
                    this.state.set_job_override(&j, &k, value);
                    cx.notify();
                })
            };

            if let (Some(min), Some(max)) = (meta.min, meta.max) {
                if max <= 1000.0 {
                    NumberSlider()
                        .id(field_id)
                        .min(min)
                        .max(max)
                        .value(active_num.to_string())
                        .on_change(on_change)
                } else {
                    NumberField()
                        .id(field_id)
                        .value(active_num.to_string())
                        .on_change(on_change)
                }
            } else {
                NumberField()
                    .id(field_id)
                    .value(active_num.to_string())
                    .on_change(on_change)
            }
        }
        _ => {
            let active_str = job
                .overrides
                .get(full_key)
                .and_then(|v| v.as_str().map(|s| s.to_string()))
                .or_else(|| meta.value.as_str().map(|s| s.to_string()))
                .unwrap_or_default();

            TextField().id(field_id).value(active_str).on_change({
                let j = job_id.clone();
                let k = key.clone();
                cx.listener(move |this, e: &blenderui::events::ChangeEvent, _w, cx| {
                    this.state
                        .set_job_override(&j, &k, serde_json::json!(e.value));
                    cx.notify();
                })
            })
        }
    };

    render_setting_row(weak, job.id.as_str(), full_key, label, is_modified, widget)
}

/// Plain text for a value that is shown but cannot be edited.
fn format_value(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => "—".to_string(),
        other => other.to_string(),
    }
}
