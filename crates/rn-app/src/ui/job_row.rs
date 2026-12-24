// Render Night - Two-Line Job Row Component
// SPDX-License-Identifier: GPL-3.0-or-later

use blenderui::components::*;
use blenderui::events::MouseButton;
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::WeakEntity;
use blenderui::{ParentElement, Styled};

use super::theme;
use super::tooltip::attach_tooltip;
use super::AppView;
use crate::state::AppState;
use rn_core::schemas::queue_state::{Job, JobStatus};

pub fn render_job_row(
    job: &Job,
    state: &AppState,
    weak: WeakEntity<AppView>,
) -> blenderui::element::Div {
    let is_selected = state.selected_job_ids.contains(&job.id);
    let is_editing = state.editing_job_id.as_deref() == Some(&job.id);

    let (status_text, status_bg, status_color): (String, _, _) = match job.status {
        JobStatus::Pending => (
            "Queued".to_string(),
            theme::STATUS_QUEUED_BG,
            theme::STATUS_QUEUED_TEXT,
        ),
        JobStatus::Inspecting => (
            "⟳ Inspecting".to_string(),
            theme::STATUS_QUEUED_BG,
            theme::STATUS_QUEUED_TEXT,
        ),
        JobStatus::Active => (
            if job.kind == rn_core::schemas::queue_state::JobKind::Convert {
                "Converting".to_string()
            } else if job.kind == rn_core::schemas::queue_state::JobKind::Grade {
                "Grading".to_string()
            } else {
                "Rendering".to_string()
            },
            theme::STATUS_ACTIVE_BG,
            theme::STATUS_ACTIVE_TEXT,
        ),
        JobStatus::Paused => (
            "Paused".to_string(),
            theme::STATUS_PAUSED_BG,
            theme::STATUS_PAUSED_TEXT,
        ),
        JobStatus::Done => (
            "Completed".to_string(),
            theme::STATUS_DONE_BG,
            theme::STATUS_DONE_TEXT,
        ),
        JobStatus::Failed => {
            // A job that produced nothing says so, and the category of failure
            // (crash, frame error, config error) comes from the cause details.
            let label = if job.progress <= 0.0 {
                "Failed (no frames produced)"
            } else {
                "Failed"
            };
            (
                label.to_string(),
                theme::STATUS_FAILED_BG,
                theme::STATUS_FAILED_TEXT,
            )
        }
        JobStatus::Canceled => (
            "Canceled".to_string(),
            theme::STATUS_QUEUED_BG,
            theme::STATUS_QUEUED_TEXT,
        ),
    };

    let device_text = job.device.as_deref().unwrap_or("GPU").to_string();
    let is_gpu = device_text.to_uppercase().contains("GPU")
        || job.kind == rn_core::schemas::queue_state::JobKind::Convert;
    let (device_bg, device_color) = if is_gpu {
        (theme::BADGE_GPU_BG, theme::BADGE_GPU_TEXT)
    } else {
        (theme::BADGE_CPU_BG, theme::BADGE_CPU_TEXT)
    };

    let warning_count = state
        .preflight_report
        .as_ref()
        .map(|r| r.warnings.iter().filter(|w| w.job_id == job.id).count())
        .unwrap_or(0);

    let change_count = job.overrides.len();
    let summary = state.effective_settings_summary(job);

    let border_color = if is_editing {
        theme::ACCENT_ORANGE
    } else if is_selected {
        theme::ACCENT_BLUE
    } else {
        theme::BORDER
    };

    let row_bg = if is_selected {
        theme::BG_SELECTED
    } else {
        theme::BG_PANEL
    };

    div()
        .styled()
        .id(format!("job-row-{}", job.id))
        .w_full()
        .min_h(px(60.0))
        .bg(row_bg)
        .border_1()
        .border_color(border_color)
        .rounded_md()
        .flex()
        .flex_col()
        .justify_between()
        .overflow_hidden()
        // Right-click opens the job context menu. BUI delivers right presses
        // as on_mouse_down(MouseButton::Right, ..); on_click is left-only.
        .on_mouse_down(MouseButton::Right, {
            let jid = job.id.clone();
            move |e, window, app| {
                // Right-click does not move logical focus; aim key events at the
                // root so Escape closes the menu.
                window.focus_id("app-root");
                let vp = window.viewport_size();
                let (x, y) = super::context_menu::clamp_menu_position(
                    e.position.x.0,
                    e.position.y.0,
                    vp.width.0,
                    vp.height.0,
                );
                let jid_c = jid.clone();
                weak.update(app, |this, cx| {
                    this.state
                        .open_context_menu(&jid_c, x, y, vp.width.0, vp.height.0);
                    cx.notify();
                });
                app.notify_all();
            }
        })
        // Content area (Top line + Bottom line)
        .child(
            div()
                .flex()
                .flex_col()
                .px(px(10.0))
                .pt(px(6.0))
                .pb(px(4.0))
                .gap(px(4.0))
                // Line 1: Checkbox, Filename, Status chip, Device badge, Warnings chip, Changes chip, Actions
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        // Left group: Checkbox + Filename
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .flex_1()
                                .min_w(px(0.0))
                                .child({
                                    let jid = job.id.clone();
                                    // BUI's Checkbox paints its own tick and eats the
                                    // press, and a plain div inside uniform_list never
                                    // receives one. A Button with a text tick is the
                                    // only control the list reliably hit-tests.
                                    // A painted div (not a kit <button>): kit widgets
                                    // swallow hover and right-click before BUI sees
                                    // them, which broke tooltips and the row menu.
                                    let select_btn = div()
                                        .id(format!("btn-select-{}", job.id))
                                        .cursor_pointer()
                                        .text_xs()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded_sm()
                                        .border_1()
                                        .bg(if is_selected {
                                            theme::ACCENT_BLUE
                                        } else {
                                            theme::BG_PANEL_ALT
                                        })
                                        .border_color(if is_selected {
                                            theme::ACCENT_BLUE
                                        } else {
                                            theme::BORDER_LIGHT
                                        })
                                        .text_color(theme::TEXT_PRIMARY)
                                        .on_click(move |_e, _window, app| {
                                            let jid_c = jid.clone();
                                            weak.update(app, |this, cx| {
                                                if this.state.selected_job_ids.contains(&jid_c) {
                                                    this.state.selected_job_ids.remove(&jid_c);
                                                } else {
                                                    this.state.selected_job_ids.insert(jid_c);
                                                }
                                                cx.notify();
                                            });
                                            app.notify_all();
                                        })
                                        .child(if is_selected { "\u{2713}" } else { " " });
                                    attach_tooltip(
                                        select_btn,
                                        weak,
                                        format!("btn-select-{}", job.id),
                                        "Select job",
                                    )
                                })
                                .child({
                                    // A column flex container stretches the text run to
                                    // the span's width; with `.truncate()` that makes BUI
                                    // ellipsize it instead of clipping the row edge.
                                    let mut s = span()
                                        .flex()
                                        .flex_col()
                                        .justify_center()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .text_sm()
                                        .font_semibold()
                                        .text_color(theme::TEXT_PRIMARY)
                                        .truncate();
                                    // Non-Latin names need a face that has the glyphs;
                                    // DejaVu is Latin-only, the "arabic" family is the
                                    // best match available on the host.
                                    if job.name.chars().any(|c| (c as u32) > 0x0590) {
                                        s = s.font_family("arabic");
                                    }
                                    s.child(job.name.clone())
                                }),
                        )
                        // Right group: Status chip + Device badge + Badges + Actions
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .flex_none()
                                // Status chip
                                .child(
                                    span()
                                        .text_xs()
                                        .font_medium()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded_sm()
                                        .bg(status_bg)
                                        .text_color(status_color)
                                        .child(status_text),
                                )
                                // Device badge
                                .child(
                                    span()
                                        .text_xs()
                                        .font_medium()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded_sm()
                                        .bg(device_bg)
                                        .text_color(device_color)
                                        .child(device_text),
                                )
                                // Basic mode chip
                                .child(if job.is_basic_mode == Some(true) {
                                    let jid = job.id.clone();
                                    div()
                                        .id(format!("btn-basic-mode-{}", job.id))
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_medium()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded_sm()
                                        .bg(theme::WARNING_BG)
                                        .border_1()
                                        .border_color(theme::WARNING_BORDER)
                                        .text_color(theme::WARNING_TEXT)
                                        .child("⚡ Basic mode")
                                        .on_click(move |_e, _window, app| {
                                            let jid_c = jid.clone();
                                            weak.update(app, |this, cx| {
                                                this.state.open_basic_mode_details(&jid_c);
                                                cx.notify();
                                            });
                                            app.notify_all();
                                        })
                                } else {
                                    Button().hidden()
                                })
                                // Warnings chip
                                .child(if warning_count > 0 {
                                    let jid = job.id.clone();
                                    div()
                                        .id(format!("btn-job-warnings-{}", job.id))
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_medium()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded_sm()
                                        .bg(theme::WARNING_BG)
                                        .border_1()
                                        .border_color(theme::WARNING_BORDER)
                                        .text_color(theme::WARNING_TEXT)
                                        .child(format!(
                                            "! {} warning{}",
                                            warning_count,
                                            if warning_count > 1 { "s" } else { "" }
                                        ))
                                        .on_click(move |_e, _window, app| {
                                            let jid_c = jid.clone();
                                            weak.update(app, |this, cx| {
                                                this.state.open_job_warnings(&jid_c);
                                                cx.notify();
                                            });
                                            app.notify_all();
                                        })
                                } else {
                                    Button().hidden()
                                })
                                // Changes chip
                                .child(if change_count > 0 {
                                    span()
                                        .text_xs()
                                        .font_medium()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded_sm()
                                        .bg(theme::CHANGES_BG)
                                        .border_1()
                                        .border_color(theme::CHANGES_BORDER)
                                        .text_color(theme::CHANGES_TEXT)
                                        .child(format!("{} modified", change_count,))
                                } else {
                                    span()
                                })
                                // Quick action buttons
                                .child(if job.status == JobStatus::Failed {
                                    let next_frame =
                                        job.last_frame.map(|f| f + 1).unwrap_or(job.range.start);
                                    let jid = job.id.clone();
                                    div()
                                        .id(format!("btn-resume-job-{}", job.id))
                                        .cursor_pointer()
                                        .text_xs()
                                        .px(px(8.0))
                                        .py(px(2.0))
                                        .rounded_sm()
                                        .bg(theme::BG_PANEL_ALT)
                                        .border_1()
                                        .border_color(theme::BORDER_LIGHT)
                                        .text_color(theme::TEXT_PRIMARY)
                                        .child(format!("Resume from frame {}", next_frame))
                                        .on_click(move |_e, _window, app| {
                                            let jid_c = jid.clone();
                                            weak.update(app, |this, cx| {
                                                this.state
                                                    .resume_job_from_frame(&jid_c, next_frame);
                                                cx.notify();
                                            });
                                            app.notify_all();
                                        })
                                } else {
                                    Button().hidden()
                                })
                                .child({
                                    let jid = job.id.clone();
                                    div()
                                        .id(format!("btn-edit-job-{}", job.id))
                                        .cursor_pointer()
                                        .text_xs()
                                        .px(px(9.0))
                                        .py(px(2.0))
                                        .rounded_sm()
                                        .bg(theme::BG_PANEL_ALT)
                                        .border_1()
                                        .border_color(theme::BORDER_LIGHT)
                                        .text_color(theme::TEXT_PRIMARY)
                                        .child("Edit")
                                        .on_click(move |_e, _window, app| {
                                            let jid_c = jid.clone();
                                            weak.update(app, |this, cx| {
                                                this.state.open_editor(&jid_c);
                                                cx.notify();
                                            });
                                            app.notify_all();
                                        })
                                })
                                .child({
                                    let jid = job.id.clone();
                                    let remove_btn = div()
                                        .id(format!("btn-remove-job-{}", job.id))
                                        .cursor_pointer()
                                        .text_xs()
                                        .px(px(7.0))
                                        .py(px(2.0))
                                        .rounded_sm()
                                        .bg(theme::BG_PANEL_ALT)
                                        .border_1()
                                        .border_color(theme::BORDER_LIGHT)
                                        .text_color(theme::TEXT_PRIMARY)
                                        .child("×")
                                        .on_click(move |_e, _window, app| {
                                            let jid_c = jid.clone();
                                            weak.update(app, |this, cx| {
                                                this.state.remove_job(&jid_c);
                                                cx.notify();
                                            });
                                            app.notify_all();
                                        });
                                    attach_tooltip(
                                        remove_btn,
                                        weak,
                                        format!("btn-remove-job-{}", job.id),
                                        "Remove job",
                                    )
                                }),
                        ),
                )
                // Line 2: Effective-settings summary, plus finished-job actions
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(6.0))
                        .pl(px(26.0))
                        .child(
                            span()
                                .flex()
                                .flex_col()
                                .justify_center()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_xs()
                                .text_color(theme::TEXT_MUTED)
                                .truncate()
                                .child(summary),
                        )
                        .child(if job.status == JobStatus::Done {
                            let jid = job.id.clone();
                            let out_dir = AppState::output_dir_for_job(job);
                            let mut actions = div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(4.0))
                                .flex_none();
                            let open_dir = out_dir.clone();
                            actions = actions.child(
                                Button()
                                    .id(format!("btn-job-open-folder-{}", job.id))
                                    .child("Open Output Folder")
                                    .on_click(move |_e, _window, app| {
                                        let dir = open_dir.to_string_lossy().to_string();
                                        weak.update(app, |this, _cx| {
                                            this.state.reveal_in_file_manager(&dir);
                                        });
                                        app.notify_all();
                                    }),
                            );
                            let has_video = AppState::video_file_for_job(job).is_some();
                            {
                                let view_id = jid.clone();
                                actions = actions.child(
                                    Button()
                                        .id(format!("btn-job-view-frames-{}", job.id))
                                        .child("View Sequence")
                                        .on_click(move |_e, _window, app| {
                                            let id = view_id.clone();
                                            weak.update(app, |this, cx| {
                                                this.state.open_sequence_for_job(&id);
                                                cx.notify();
                                            });
                                            app.notify_all();
                                        }),
                                );
                            }
                            if has_video {
                                actions = actions.child(
                                    Button()
                                        .id(format!("btn-job-view-render-{}", job.id))
                                        .child("View Video")
                                        .on_click(move |_e, _window, app| {
                                            let id = jid.clone();
                                            weak.update(app, |this, cx| {
                                                this.state.open_render_for_job(&id);
                                                cx.notify();
                                            });
                                            app.notify_all();
                                        }),
                                );
                            }
                            let _ = out_dir;
                            actions
                        } else {
                            div()
                        }),
                ),
        )
        // Bottom edge progress bar: only shown once the job has actually
        // started. A Queued row with a 35% bar reads as a lie.
        .child(
            if matches!(
                job.status,
                JobStatus::Active | JobStatus::Paused | JobStatus::Done | JobStatus::Failed
            ) {
                div().w_full().h(px(4.0)).bg(theme::BG_INPUT).child(
                    div()
                        .h_full()
                        .style(format!(
                            "width: {:.1}%;",
                            (job.progress.clamp(0.0, 1.0) * 100.0).max(
                                if job.status == JobStatus::Active {
                                    2.0
                                } else {
                                    0.0
                                }
                            )
                        ))
                        .bg(if job.status == JobStatus::Failed {
                            theme::ACCENT_RED
                        } else if job.status == JobStatus::Active {
                            theme::ACCENT_GREEN
                        } else if job.status == JobStatus::Done {
                            theme::STATUS_DONE_TEXT
                        } else {
                            theme::STATUS_QUEUED_TEXT
                        }),
                )
            } else {
                div()
            },
        )
}
