// Render Night - Modal Dialog Overlays
// SPDX-License-Identifier: GPL-3.0-or-later

use blenderui::components::*;
use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::Context;
use blenderui::{ParentElement, Styled};

use super::theme;
use super::tooltip::attach_tooltip;
use super::AppView;
use crate::state::{AppState, ModalState};

pub fn render_modal_overlay(state: &AppState, cx: &Context<AppView>) -> blenderui::element::Div {
    let Some(ref modal) = state.active_modal else {
        return div();
    };

    div()
        .id("layer-modal")
        .styled()
        .absolute()
        .inset_0()
        .z_index(50)
        .w_full()
        .h_full()
        .bg(theme::OVERLAY_DIM)
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .p(px(24.0))
        .child(match modal {
            ModalState::ResumeAfterCrash {
                job_id,
                job_name,
                last_frame,
            } => render_resume_after_crash(job_id, job_name, *last_frame, cx),
            ModalState::ShutdownCountdown {
                seconds_remaining,
                action,
            } => render_shutdown_countdown(*seconds_remaining, *action, cx),
            ModalState::ConfirmQuit => render_confirm_quit(cx),
            ModalState::ShortcutsCheatSheet => render_shortcuts_sheet(cx),
            ModalState::PresetsManager => render_presets_manager(state, cx),
            ModalState::Converter => super::converter::render_converter_modal(state, cx),
            ModalState::GradeExport => super::grade_export::render_grade_export_modal(state, cx),
            ModalState::SkipReport { skipped } => render_skip_report(skipped, cx),
            ModalState::BasicModeDetails {
                job_id,
                job_name,
                reason,
                log_path,
            } => render_basic_mode_details(job_id, job_name, reason, log_path, cx),
            ModalState::JobWarnings { job_id, job_name } => {
                render_job_warnings(job_id, job_name, state, cx)
            }
            ModalState::DiagnosticsReport { report, copied } => {
                render_diagnostics_report(report, *copied, cx)
            }
        })
}

fn render_resume_after_crash(
    _job_id: &str,
    job_name: &str,
    last_frame: i32,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    div()
        .styled()
        .w(px(520.0))
        .style("max-width: 100%; max-height: calc(100vh - 48px);")
        .bg(theme::BG_PANEL)
        .rounded_lg()
        .border_2()
        .border_color(theme::WARNING_BORDER)
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        // Header
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .size(px(28.0))
                        .rounded_full()
                        .bg(theme::WARNING_BG)
                        .border_1()
                        .border_color(theme::WARNING_BORDER)
                        .text_sm()
                        .font_bold()
                        .text_color(theme::WARNING_TEXT)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child("!"),
                )
                .child(
                    div()
                        .text_base()
                        .font_bold()
                        .text_color(theme::TEXT_PRIMARY)
                        .child("Unclean Shutdown Detected"),
                ),
        )
        // Body text
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::TEXT_PRIMARY)
                        .child(format!(
                            "Render Night was previously interrupted or crashed while rendering job \"{}\".",
                            job_name
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::TEXT_SECONDARY)
                        .child(format!(
                            "The last recorded rendered frame was Frame {}. Would you like to restore the queue and resume from Frame {}?",
                            last_frame,
                            last_frame + 1
                        )),
                )
                .child(
                    div()
                        .p(px(8.0))
                        .bg(theme::BG_AREA)
                        .rounded_sm()
                        .border_1()
                        .border_color(theme::BORDER)
                        .text_xs()
                        .text_color(theme::WARNING_TEXT)
                        .child("Safety Rule: Post-queue actions have been strictly disarmed to prevent unexpected system shutdowns."),
                ),
        )
        // Actions
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(px(10.0))
                .child(
                    Button()
                        .id("btn-discard-crash")
                        .child("Discard & Start Fresh")
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.state.active_modal = None;
                            cx.notify();
                        })),
                )
                .child(
                    Button()
                        .id("btn-resume-crash")
                        .child(format!("▶ Resume from Frame {}", last_frame + 1))
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.state.resume_after_crash();
                            cx.notify();
                        })),
                ),
        )
}

fn render_shutdown_countdown(
    seconds_remaining: u32,
    action: rn_core::schemas::queue_state::PostAction,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    let action_str = format!("{:?}", action);

    div()
        .styled()
        .w(px(540.0))
        .style("max-width: 100%; max-height: calc(100vh - 48px);")
        .bg(theme::BG_PANEL)
        .rounded_lg()
        .border_2()
        .border_color(theme::ACCENT_RED)
        .p(px(28.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(16.0))
        // Title
        .child(
            div()
                .text_lg()
                .font_bold()
                .text_color(theme::TEXT_PRIMARY)
                .child(format!("System {} Scheduled", action_str)),
        )
        // Big Countdown Clock
        .child(
            div()
                .size(px(110.0))
                .rounded_full()
                .border_4()
                .border_color(theme::ACCENT_RED)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_2xl()
                        .font_bold()
                        .text_color(theme::TEXT_PRIMARY)
                        .child(format!("{}s", seconds_remaining)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::TEXT_MUTED)
                        .child("remaining"),
                ),
        )
        // Explanatory text
        .child(
            div()
                .text_xs()
                .text_color(theme::TEXT_SECONDARY)
                .text_center()
                .max_w(px(420.0))
                .child(format!(
                    "All queue render tasks have completed successfully. Your computer will {} in {} seconds.",
                    action_str.to_lowercase(),
                    seconds_remaining
                )),
        )
        // Cancel button (prominent)
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.0))
                .child(
                    Button()
                        .id("btn-cancel-shutdown")
                        .child(format!("CANCEL {} (OR PRESS ANY KEY)", action_str.to_uppercase()))
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.state.cancel_shutdown_countdown();
                            this.state.active_modal = None;
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::TEXT_MUTED)
                        .child("Any keystroke or mouse movement immediately aborts this action."),
                ),
        )
}

fn render_confirm_quit(cx: &Context<AppView>) -> blenderui::element::Div {
    div()
        .styled()
        .w(px(480.0))
        .style("max-width: 100%; max-height: calc(100vh - 48px);")
        .bg(theme::BG_PANEL)
        .rounded_lg()
        .border_1()
        .border_color(theme::BORDER)
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            div()
                .text_base()
                .font_bold()
                .text_color(theme::TEXT_PRIMARY)
                .child("Quit Render Night?"),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme::TEXT_SECONDARY)
                .child("A render job is actively executing. Quitting now will cleanly stop the Blender worker process, save the current queue state, and disarm all post-queue power actions."),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(px(10.0))
                .child(
                    Button()
                        .id("btn-cancel-quit")
                        .child("Keep Rendering (Cancel)")
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.state.active_modal = None;
                            cx.notify();
                        })),
                )
                .child(
                    Button()
                        .id("btn-confirm-quit")
                        .child("Stop & Quit")
                        .on_click(cx.listener(|this, _event, _window, _cx| {
                            this.state.stop_queue();
                            std::process::exit(0);
                        })),
                ),
        )
}

fn render_shortcuts_sheet(cx: &Context<AppView>) -> blenderui::element::Div {
    let shortcuts = [
        ("Ctrl/Cmd + O", "Add .blend file to queue"),
        ("Ctrl/Cmd + Enter", "Start or Pause queue rendering"),
        ("Ctrl/Cmd + D", "Duplicate selected job(s)"),
        ("Delete / Backspace", "Remove selected job(s) with Undo"),
        ("Ctrl/Cmd + C", "Copy overrides from active job"),
        ("Ctrl/Cmd + V", "Paste overrides (with engine verification)"),
        ("Ctrl/Cmd + A", "Select all queued jobs"),
        ("Escape", "Close editor / Deselect all / Dismiss modal"),
        ("?", "Toggle this Keyboard Shortcut Cheat Sheet"),
        (
            "J / K / L",
            "Sequence Viewer shuttle controls (1x, 2x, 4x, 8x)",
        ),
        ("Space", "Sequence Viewer play / pause toggle"),
        ("F / 1", "Sequence Viewer fit to window / 100% scale"),
        (
            "Space / K / L",
            "Quick Grade: play-pause / stop / forward shuttle (1x, 2x, 4x)",
        ),
        (
            "Shift + J / J while playing",
            "Quick Grade: reverse shuttle (1x, 2x, 4x); J when stopped toggles clipping",
        ),
        (
            "Left / Right, Home / End",
            "Quick Grade: step one frame, jump to In / Out",
        ),
        (
            "I / O / X",
            "Quick Grade: set In point / set Out point / clear markers",
        ),
        ("\\", "Quick Grade: toggle before/after (original)"),
        (
            "Y / Shift + Y",
            "Quick Grade: cycle compare mode / toggle split",
        ),
        (
            "Ctrl/Cmd + Z, Ctrl/Cmd + Shift + Z",
            "Quick Grade: undo / redo",
        ),
        (
            "Ctrl/Cmd + 0",
            "Quick Grade: fit viewer / 100% (Alt toggles)",
        ),
    ];

    div()
        .styled()
        .w(px(580.0))
        .style("max-width: 100%; max-height: calc(100vh - 48px);")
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
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .text_base()
                        .font_bold()
                        .text_color(theme::TEXT_PRIMARY)
                        .child("Keyboard Shortcuts"),
                )
                .child(
                    Button()
                        .id("btn-close-shortcuts")
                        .child("Close (Esc)")
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.state.active_modal = None;
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .gap(px(6.0))
                .children(shortcuts.iter().map(|(keys, desc)| {
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .py(px(4.0))
                        .border_b_1()
                        .border_color(theme::BORDER)
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .bg(theme::BG_AREA)
                                .rounded_xs()
                                .border_1()
                                .border_color(theme::BORDER)
                                .text_xs()
                                .font_bold()
                                .text_color(theme::ACCENT_BLUE_LIGHT)
                                .child(*keys),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::TEXT_SECONDARY)
                                .flex_1()
                                .min_w(px(0.0))
                                .text_right()
                                .child(*desc),
                        )
                })),
        )
}

fn render_skip_report(
    skipped: &[rn_core::overrides::compatibility::SkippedOverride],
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    div()
        .styled()
        .w(px(560.0))
        .style("max-width: 100%; max-height: calc(100vh - 48px);")
        .bg(theme::BG_PANEL)
        .rounded_lg()
        .border_1()
        .border_color(theme::WARNING_BORDER)
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .size(px(24.0))
                        .rounded_full()
                        .bg(theme::WARNING_BG)
                        .text_xs()
                        .font_bold()
                        .text_color(theme::WARNING_TEXT)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child("!"),
                )
                .child(
                    div()
                        .text_base()
                        .font_bold()
                        .text_color(theme::TEXT_PRIMARY)
                        .child("Incompatible Overrides Skipped"),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme::TEXT_SECONDARY)
                .child(format!(
                    "{} override property(ies) were not applied because they are unsupported by the target job's render engine:",
                    skipped.len()
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .max_h(px(200.0))
                .overflow_y_scroll()
                .children(skipped.iter().map(|s| {
                    div()
                        .p(px(8.0))
                        .bg(theme::BG_AREA)
                        .rounded_sm()
                        .border_1()
                        .border_color(theme::BORDER)
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_xs()
                                .font_bold()
                                .text_color(theme::TEXT_PRIMARY)
                                .child(s.rna_path.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::TEXT_MUTED)
                                .child(s.reason.clone()),
                        )
                })),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .child(
                    Button()
                        .id("btn-dismiss-skip-report")
                        .child("Dismiss")
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.state.active_modal = None;
                            cx.notify();
                        })),
                ),
        )
}

fn render_presets_manager(state: &AppState, cx: &Context<AppView>) -> blenderui::element::Div {
    div()
        .styled()
        .w(px(620.0))
        .style("max-width: 100%; max-height: calc(100vh - 48px);")
        .bg(theme::BG_PANEL)
        .rounded_lg()
        .border_1()
        .border_color(theme::BORDER)
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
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
                        .child("Render Presets Manager"),
                )
                .child(
                    Button()
                        .id("btn-close-presets")
                        .child("Close (Esc)")
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.state.active_modal = None;
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(8.0))
                .child(
                    Button()
                        .id("btn-presets-export")
                        .child("Export JSON")
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            crate::trace_event!(
                                "UI_EVENT",
                                "click -> node: btn-presets-export -> handler: export_presets_via_dialog [HANDLED]"
                            );
                            this.state.export_presets_via_dialog();
                            cx.notify();
                        })),
                )
                .child(
                    Button()
                        .id("btn-presets-import")
                        .child("Import JSON")
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            crate::trace_event!(
                                "UI_EVENT",
                                "click -> node: btn-presets-import -> handler: import_presets_via_dialog [HANDLED]"
                            );
                            this.state.import_presets_via_dialog();
                            cx.notify();
                        })),
                ),
        )
        .child(if state.presets.is_empty() {
            div()
                .text_xs()
                .text_color(theme::TEXT_MUTED)
                .child("No presets saved yet. Save overrides from any job editor drawer.")
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .max_h(px(240.0))
                .overflow_y_scroll()
                .children(state.presets.iter().map(|p| {
                    div()
                        .p(px(10.0))
                        .bg(theme::BG_AREA)
                        .rounded_sm()
                        .border_1()
                        .border_color(theme::BORDER)
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_bold()
                                        .text_color(theme::TEXT_PRIMARY)
                                        .child(p.name.clone()),
                                )
                                .child(div().text_xs().text_color(theme::TEXT_MUTED).child(
                                    format!(
                                        "{} overrides · {}",
                                        p.overrides.len(),
                                        p.engine.as_deref().unwrap_or("Cycles")
                                    ),
                                )),
                        )
                        .child({
                            let pid = p.id.clone();
                            let armed = state.preset_pending_delete.as_deref() == Some(pid.as_str());
                            Button()
                                .id(format!("btn-presets-delete-{}", pid))
                                .child(if armed { "Confirm delete" } else { "Delete" })
                                .on_click(cx.listener(move |this, _event, _window, cx| {
                                    this.state.request_delete_preset(&pid);
                                    cx.notify();
                                }))
                        })
                }))
        })
}

fn render_basic_mode_details(
    _job_id: &str,
    job_name: &str,
    reason: &str,
    log_path: &std::path::Path,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    let reason_display = if reason.trim().is_empty() {
        "Blender inspect exited non-zero or timed out."
    } else {
        reason
    };
    let log_str = log_path.to_string_lossy().to_string();

    div()
        .styled()
        .w(px(560.0))
        .style("max-width: 100%; max-height: calc(100vh - 48px);")
        .bg(theme::BG_PANEL)
        .rounded_lg()
        .border_2()
        .border_color(theme::WARNING_BORDER)
        .overflow_y_scroll()
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        // Header
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .size(px(28.0))
                        .rounded_full()
                        .bg(theme::WARNING_BG)
                        .border_1()
                        .border_color(theme::WARNING_BORDER)
                        .text_sm()
                        .font_bold()
                        .text_color(theme::WARNING_TEXT)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child("⚡"),
                )
                .child(
                    div()
                        .text_base()
                        .font_bold()
                        .text_color(theme::TEXT_PRIMARY)
                        .child(format!("Basic Mode - {}", job_name)),
                ),
        )
        // Body text
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::TEXT_PRIMARY)
                        .child("Blender inspect failed to extract scene metadata. Render Night safely kept this job in the queue and switched to Basic mode so you can still render it using file defaults."),
                )
                .child(
                    div()
                        .p(px(10.0))
                        .bg(theme::BG_AREA)
                        .rounded_sm()
                        .border_1()
                        .border_color(theme::BORDER)
                        .text_xs()
                        .text_color(theme::WARNING_TEXT)
                        .child(format!("Failure: {}", reason_display)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::TEXT_MUTED)
                        .style("overflow-wrap: anywhere;")
                        .child(format!("Log file: {}", log_str)),
                ),
        )
        // Actions
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(px(10.0))
                .child(
                    Button()
                        .id("btn-copy-inspect-details")
                        .child("Copy details")
                        .on_click(cx.listener({
                            let reason_copy = reason.to_string();
                            let log_copy = log_str.clone();
                            let name_copy = job_name.to_string();
                            move |this, _event, _window, cx| {
                                // Writes to the real system clipboard, not a
                                // toast that pretends to copy.
                                this.state.copy_job_details(
                                    &name_copy,
                                    &reason_copy,
                                    &log_copy,
                                );
                                cx.notify();
                            }
                        })),
                )
                .child(
                    Button()
                        .id("btn-close-inspect-details")
                        .child("Close")
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.state.active_modal = None;
                            cx.notify();
                        })),
                ),
        )
}

fn render_job_warnings(
    job_id: &str,
    job_name: &str,
    state: &AppState,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    let job_warnings: Vec<_> = state
        .preflight_report
        .as_ref()
        .map(|r| {
            r.warnings
                .iter()
                .filter(|w| w.job_id == job_id)
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    let job_id_owned = job_id.to_string();

    div()
        .styled()
        .w(px(580.0))
        .max_h(px(520.0))
        .style("max-width: 100%; max-height: calc(100vh - 48px);")
        .bg(theme::BG_PANEL)
        .rounded_lg()
        .border_2()
        .border_color(theme::WARNING_BORDER)
        .shadow_xl()
        .p(px(20.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        // Header
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .size(px(22.0))
                                .rounded_sm()
                                .bg(theme::WARNING_BORDER)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    span()
                                        .text_xs()
                                        .font_bold()
                                        .text_color(theme::WARNING_TEXT)
                                        .child("!"),
                                ),
                        )
                        .child(
                            span()
                                .text_base()
                                .font_bold()
                                .text_color(theme::TEXT_PRIMARY)
                                .child(format!("Pre-Flight Warnings: {}", job_name)),
                        ),
                )
                .child(attach_tooltip(
                    div()
                        .id("btn-close-warnings-modal-x")
                        .cursor_pointer()
                        .text_xs()
                        .px(px(9.0))
                        .py(px(2.0))
                        .rounded_sm()
                        .bg(theme::BG_PANEL_ALT)
                        .border_1()
                        .border_color(theme::BORDER_LIGHT)
                        .text_color(theme::TEXT_PRIMARY)
                        .child("×")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.active_modal = None;
                            cx.notify();
                        })),
                    cx.weak_entity(),
                    "btn-close-warnings-modal-x",
                    "Close",
                )),
        )
        // Subtitle / Policy explanation
        .child(
            div()
                .text_xs()
                .text_color(theme::TEXT_MUTED)
                .child("Render Night follows Never-Block policy: warnings do not prevent rendering unless strictly fatal. You can resolve or ignore warnings below."),
        )
        // Warnings List
        .child(
            div()
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .children(if job_warnings.is_empty() {
                    vec![div()
                        .p(px(12.0))
                        .rounded_sm()
                        .bg(theme::BG_PANEL_ALT)
                        .text_xs()
                        .text_color(theme::TEXT_SECONDARY)
                        .child("No active warnings for this job.")]
                } else {
                    job_warnings
                        .into_iter()
                        .map(|issue| {
                            let jid = issue.job_id.clone();
                            let iid = issue.id.clone();
                            let code = issue.code.clone();
                            let quick_fix = issue.quick_fix.clone();

                            div()
                                .styled()
                                .p(px(10.0))
                                .bg(theme::BG_PANEL_ALT)
                                .border_1()
                                .border_color(theme::BORDER)
                                .rounded_md()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                // Issue top row
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(
                                                    span()
                                                        .text_xs()
                                                        .font_bold()
                                                        .px(px(4.0))
                                                        .py(px(1.0))
                                                        .rounded_sm()
                                                        .bg(theme::WARNING_BG)
                                                        .text_color(theme::WARNING_TEXT)
                                                        .child(format!("[{}]", issue.code)),
                                                )
                                                .child(
                                                    span()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(theme::TEXT_PRIMARY)
                                                        .child(issue.message.clone()),
                                                ),
                                        ),
                                )
                                // Issue details
                                .child(if let Some(details) = &issue.details {
                                    div()
                                        .p(px(6.0))
                                        .bg(theme::BG_INPUT)
                                        .rounded_sm()
                                        .text_xs()
                                        .text_color(theme::TEXT_MUTED)
                                        .child(details.clone())
                                } else {
                                    div()
                                })
                                // Issue Actions: Quick Fix + Ignore
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_end()
                                        .gap(px(6.0))
                                        .child(if let Some(fix) = quick_fix {
                                            let jid_c = jid.clone();
                                            Button()
                                                .id(format!("btn-fix-warning-{}", iid))
                                                .child(format!("Fix: {}", fix.label))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.state.apply_preflight_quick_fix(
                                                        &jid_c,
                                                        &fix.action,
                                                        fix.data.as_ref(),
                                                    );
                                                    cx.notify();
                                                }))
                                        } else {
                                            Button().hidden()
                                        })
                                        .child({
                                            let jid_c = jid.clone();
                                            let iid_c = iid.clone();
                                            Button()
                                                .id(format!("btn-ignore-issue-{}", iid_c))
                                                .child("Ignore this")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.state.ignore_preflight_issue(&jid_c, &iid_c);
                                                    cx.notify();
                                                }))
                                        })
                                        .child({
                                            let jid_c = jid.clone();
                                            let code_c = code.clone();
                                            Button()
                                                .id(format!("btn-ignore-code-{}", code_c))
                                                .child(format!("Ignore all [{}]", code_c))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.state.ignore_preflight_code(&jid_c, &code_c);
                                                    cx.notify();
                                                }))
                                        }),
                                )
                        })
                        .collect::<Vec<_>>()
                }),
        )
        // Bottom actions
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .pt(px(10.0))
                .border_t_1()
                .border_color(theme::BORDER)
                .child({
                    let jid_c = job_id_owned.clone();
                    Button()
                        .id("btn-ignore-all-job-warnings")
                        .child("Ignore all warnings for this file")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.ignore_all_job_warnings(&jid_c);
                            cx.notify();
                        }))
                })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            Button()
                                .id("btn-close-warnings-modal")
                                .child("Close")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.active_modal = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button()
                                .id("btn-start-queue-from-warnings")
                                .child("Start Render")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.active_modal = None;
                                    this.state.start_queue();
                                    cx.notify();
                                })),
                        ),
                ),
        )
}

fn render_diagnostics_report(
    report_text: &str,
    copied: bool,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    let copy_label = if copied {
        "✓ Copied to Clipboard"
    } else {
        "Copy Report"
    };

    div()
        .styled()
        .w(px(720.0))
        .max_h(px(600.0))
        .style("max-width: 100%; max-height: calc(100vh - 48px);")
        .bg(theme::BG_PANEL)
        .rounded_lg()
        .border_1()
        .border_color(theme::BORDER)
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        // Header
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_base()
                                .font_bold()
                                .text_color(theme::TEXT_PRIMARY)
                                .child("System Diagnostics & Readiness Report"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::TEXT_MUTED)
                                .child("Self-check results for Blender, scripts, pickers, audio, GPU, and storage."),
                        ),
                )
                .child(attach_tooltip(
                    div()
                        .id("btn-close-diagnostics-top")
                        .cursor_pointer()
                        .text_xs()
                        .px(px(9.0))
                        .py(px(2.0))
                        .rounded_sm()
                        .bg(theme::BG_PANEL_ALT)
                        .border_1()
                        .border_color(theme::BORDER_LIGHT)
                        .text_color(theme::TEXT_PRIMARY)
                        .child("✕")
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.state.active_modal = None;
                            cx.notify();
                        })),
                    cx.weak_entity(),
                    "btn-close-diagnostics-top",
                    "Close",
                )),
        )
        // Report text content
        .child(
            div()
                .flex_1()
                .max_h(px(440.0))
                .overflow_y_scroll()
                .bg(theme::BG_INPUT)
                .border_1()
                .border_color(theme::BORDER)
                .rounded_md()
                .p(px(12.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::TEXT_SECONDARY)
                        .child(report_text.to_string()),
                ),
        )
        // Footer Actions
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    Button()
                        .id("btn-copy-diagnostics")
                        .child(copy_label)
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.state.copy_diagnostics_report();
                            cx.notify();
                        })),
                )
                .child(
                    Button()
                        .id("btn-close-diagnostics")
                        .child("Close (Esc)")
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.state.active_modal = None;
                            cx.notify();
                        })),
                ),
        )
}
