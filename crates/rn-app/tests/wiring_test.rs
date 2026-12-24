// Render Night - Overhaul wiring regression tests (Settings, History, presets,
// RNA all-settings, top bar, clipboard, stale copy)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use rn_app::state::{AppState, NavItem};
use rn_app::MockFileDialog;
use rn_core::schemas::history::HistoryResult;
use rn_core::schemas::queue_state::PostAction;

fn scratch_state(dir: &std::path::Path) -> AppState {
    AppState::new().with_app_data_dir(dir.to_path_buf())
}

#[test]
fn settings_values_persist_across_restarts() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    {
        let mut state = scratch_state(&data);
        state.set_default_samples(256);
        state.set_default_resolution_pct(50.0);
        state.set_compute_device_preference("cpu");
        state.set_crash_retry_policy("never");
        state.set_background_thread_limit(2);
        state.set_ram_cache_budget_gb(3);
        state.set_sound_volume(25);
        state.set_sound_muted(true);
        state.set_shutdown_countdown_duration(30);
        state.set_preflight_mode("strict");
        state.set_viewer_default_proxy("half");
        state.set_when_finished(PostAction::CloseApp);
    }
    let mut reloaded = scratch_state(&data);
    reloaded.load_user_config();
    assert_eq!(reloaded.default_samples, 256);
    assert_eq!(reloaded.default_resolution_pct, 50.0);
    assert_eq!(reloaded.compute_device_preference, "cpu");
    assert_eq!(reloaded.crash_retry_policy, "never");
    assert_eq!(reloaded.background_thread_limit, 2);
    assert_eq!(reloaded.memory_cache_budget_gb, 3);
    assert_eq!(reloaded.sound_volume, 25);
    assert!(reloaded.sound_muted);
    assert_eq!(reloaded.shutdown_countdown_duration, 30);
    assert_eq!(reloaded.preflight_mode, "strict");
    assert_eq!(reloaded.viewer_default_proxy, "half");
    assert_eq!(reloaded.when_finished, PostAction::CloseApp);
    assert_eq!(
        reloaded.queue_state.settings.post_action,
        PostAction::CloseApp
    );
}

#[test]
fn queue_hint_dismissal_survives_a_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let mut state = scratch_state(&data);
    assert!(!state.tools_hint_dismissed);
    state.dismiss_tools_hint();
    let reloaded = scratch_state(&data);
    assert!(reloaded.tools_hint_dismissed);
}

#[test]
fn history_search_and_status_filter_change_the_visible_set() {
    let tmp = tempfile::tempdir().unwrap();
    let mut state = scratch_state(tmp.path());
    state.set_history_search("shot");
    assert_eq!(state.history_search, "shot");
    state.set_history_filter_value("failed");
    assert_eq!(state.history_filter, Some(HistoryResult::Failed));
    state.set_history_filter_value("warnings");
    assert_eq!(
        state.history_filter,
        Some(HistoryResult::CompletedWithWarnings)
    );
    state.set_history_filter_value("all");
    assert_eq!(state.history_filter, None);
}

#[test]
fn clear_ignored_removes_job_level_ignores() {
    let tmp = tempfile::tempdir().unwrap();
    let mut state = scratch_state(tmp.path());
    let blend = tmp.path().join("shot.blend");
    std::fs::write(&blend, b"blend").unwrap();
    let id = state.add_job(
        "shot.blend",
        &blend.to_string_lossy(),
        1,
        2,
        "GPU",
        "CYCLES",
        Some(serde_json::json!({})),
    );
    if let Some(job) = state.queue_state.jobs.iter_mut().find(|j| j.id == id) {
        job.ignored_warning_codes = Some(vec!["MISSING_TEXTURE".to_string()]);
        job.ignored_warning_ids = Some(vec!["w1".to_string()]);
        job.ignore_all_warnings = Some(true);
    }
    state.clear_ignored_warnings();
    let job = state.queue_state.jobs.iter().find(|j| j.id == id).unwrap();
    assert!(job.ignored_warning_codes.is_none());
    assert!(job.ignored_warning_ids.is_none());
    assert!(job.ignore_all_warnings.is_none());
}

#[test]
fn topbar_warnings_chip_opens_the_queue_banner() {
    let tmp = tempfile::tempdir().unwrap();
    let mut state = scratch_state(tmp.path());
    state.set_nav_item(NavItem::Settings);
    state.show_preflight_banner = false;
    state.open_topbar_warnings();
    assert_eq!(state.active_nav_item, NavItem::Queue);
    assert!(state.show_preflight_banner);
}

#[test]
fn save_as_preset_from_the_job_drawer_adds_a_preset() {
    let tmp = tempfile::tempdir().unwrap();
    let mut state = scratch_state(tmp.path());
    let blend = tmp.path().join("shot.blend");
    std::fs::write(&blend, b"blend").unwrap();
    let id = state.add_job(
        "shot.blend",
        &blend.to_string_lossy(),
        1,
        2,
        "GPU",
        "CYCLES",
        Some(serde_json::json!({})),
    );
    state.set_job_override(&id, "scene.cycles.samples", serde_json::json!(64));
    state.editing_job_id = Some(id);
    state.set_preset_name_input("My Look");
    state.save_preset_from_editing_job();
    assert_eq!(state.presets.len(), 1);
    assert_eq!(state.presets[0].name, "My Look");
    assert_eq!(
        state.presets[0].overrides.get("scene.cycles.samples"),
        Some(&serde_json::json!(64))
    );
    assert!(
        state.preset_name_input.is_empty(),
        "name field clears after save"
    );

    // An empty name does nothing and says so.
    state.save_preset_from_editing_job();
    assert_eq!(state.presets.len(), 1);
}

#[test]
fn presets_export_and_import_use_the_native_dialog_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let export_path = tmp.path().join("presets.json");
    let dialog = Arc::new(MockFileDialog::new());
    dialog.set_preset_export(Some(export_path.clone()));
    let mut state = scratch_state(&tmp.path().join("data")).with_file_dialog(dialog.clone());
    let blend = tmp.path().join("shot.blend");
    std::fs::write(&blend, b"blend").unwrap();
    let id = state.add_job(
        "shot.blend",
        &blend.to_string_lossy(),
        1,
        2,
        "GPU",
        "CYCLES",
        Some(serde_json::json!({})),
    );
    state.set_job_override(&id, "scene.cycles.samples", serde_json::json!(32));
    state.editing_job_id = Some(id);
    state.set_preset_name_input("Exported");
    state.save_preset_from_editing_job();

    state.export_presets_via_dialog();
    assert!(export_path.exists(), "Export JSON writes the file");
    let text = std::fs::read_to_string(&export_path).unwrap();
    assert!(text.contains("Exported"));

    // Import into a fresh state through the native open dialog.
    let dialog2 = Arc::new(MockFileDialog::new());
    dialog2.set_preset_import(Some(export_path));
    let mut fresh = scratch_state(&tmp.path().join("data2")).with_file_dialog(dialog2);
    assert!(fresh.presets.is_empty());
    fresh.import_presets_via_dialog();
    assert_eq!(fresh.presets.len(), 1);
    assert_eq!(fresh.presets[0].name, "Exported");
}

#[test]
fn preset_delete_needs_two_clicks() {
    let tmp = tempfile::tempdir().unwrap();
    let mut state = scratch_state(tmp.path());
    let blend = tmp.path().join("shot.blend");
    std::fs::write(&blend, b"blend").unwrap();
    let id = state.add_job(
        "shot.blend",
        &blend.to_string_lossy(),
        1,
        2,
        "GPU",
        "CYCLES",
        Some(serde_json::json!({})),
    );
    state.editing_job_id = Some(id);
    state.set_preset_name_input("Temp");
    state.save_preset_from_editing_job();
    let pid = state.presets[0].id.clone();

    state.request_delete_preset(&pid);
    assert_eq!(state.presets.len(), 1, "first click only arms the delete");
    assert_eq!(state.preset_pending_delete.as_deref(), Some(pid.as_str()));
    state.request_delete_preset(&pid);
    assert!(state.presets.is_empty(), "second click removes the preset");
}

#[test]
fn copy_details_writes_to_the_clipboard_not_a_fake_toast() {
    let tmp = tempfile::tempdir().unwrap();
    let mut state = scratch_state(tmp.path());
    state.copy_job_details("shot.blend", "inspect timed out", "/tmp/log.txt");
    let last = state.toasts.last().expect("feedback toast");
    assert!(
        !last.message.starts_with("Copied details:"),
        "the old fake toast must be gone"
    );
    let src = include_str!("../src/ui/modals.rs");
    assert!(src.contains("copy_job_details"));
    assert!(!src.contains("Copied details: {}"));
    let config_src = include_str!("../src/user_config.rs");
    assert!(config_src.contains("copy_text_to_clipboard"));
}

#[test]
fn settings_view_has_no_rfd_leak_and_every_control_is_wired() {
    let src = include_str!("../src/ui/settings_view.rs");
    assert!(
        !src.contains("(rfd)"),
        "internal toolkit name must not show"
    );
    assert!(src.contains("+ Locate Blender Executable…"));
    assert!(src.contains("prompt_locate_blender"));
    for id in [
        "btn-locate-blender",
        "num-default-samples",
        "slider-default-res-pct",
        "dd-device-preference",
        "dd-crash-policy",
        "slider-worker-threads",
        "slider-ram-cache-gb",
        "slider-sound-volume",
        "chk-mute-sound",
        "dd-settings-post-action",
        "num-cancel-countdown",
        "dd-preflight-mode",
        "btn-clear-ignored",
        "dd-viewer-default-proxy",
    ] {
        assert!(src.contains(id), "missing control id {id}");
    }
    assert!(
        src.contains("Close App"),
        "post action must match the top bar"
    );
    // Every kit control in this view carries an on_change or on_click.
    for chunk in src.split("NumberSlider()").skip(1) {
        let head = &chunk[..chunk.len().min(500)];
        assert!(head.contains("on_change"), "slider without handler: {head}");
    }
    for chunk in src.split("NumberField()").skip(1) {
        let head = &chunk[..chunk.len().min(500)];
        assert!(
            head.contains("on_change"),
            "number field without handler: {head}"
        );
    }
    for chunk in src.split("Dropdown()").skip(1) {
        let head = &chunk[..chunk.len().min(500)];
        assert!(
            head.contains("on_change"),
            "dropdown without handler: {head}"
        );
    }
    for chunk in src.split("Checkbox()").skip(1) {
        let head = &chunk[..chunk.len().min(500)];
        assert!(
            head.contains("on_change"),
            "checkbox without handler: {head}"
        );
    }
}

#[test]
fn history_view_search_and_filter_are_wired() {
    let src = include_str!("../src/ui/history_view.rs");
    assert!(src.contains("set_history_search"));
    assert!(src.contains("set_history_filter_value"));
    assert!(src.contains("txt-history-search"));
}

#[test]
fn rna_all_settings_widgets_write_overrides_and_disable_read_only() {
    let src = include_str!("../src/ui/job_editor.rs");
    assert!(src.contains("set_job_override"));
    assert!(src.contains("render_readonly_row"));
    assert!(src.contains(".disabled(true)"));
    assert!(src.contains("Read-only in Blender"));
    assert!(src.contains("btn-save-as-preset"));
    assert!(src.contains("save_preset_from_editing_job"));
    assert!(src.contains("dd-range-mode"));
    assert!(src.contains("set_job_range_mode"));
}

#[test]
fn topbar_and_copy_cleanup_are_in_place() {
    let toolbar = include_str!("../src/ui/toolbar.rs");
    assert!(toolbar.contains("btn-warnings-chip"));
    assert!(toolbar.contains("open_topbar_warnings"));
    assert!(toolbar.contains(".disabled(!has_jobs)"));
    assert!(toolbar.contains("Add at least one .blend file to start"));

    let queue = include_str!("../src/ui/queue_view.rs");
    assert!(queue.contains(
        "New: open the Tools page for Sequence Viewer (player, color grade & export) and Render Presets Manager."
    ));

    let dock = include_str!("../src/ui/monitor_dock.rs");
    assert!(dock.contains("Click to open in Sequence Viewer"));
    assert!(!dock.contains("Click to open in Sequence Player"));

    let modals = include_str!("../src/ui/modals.rs");
    assert!(modals.contains("export_presets_via_dialog"));
    assert!(modals.contains("import_presets_via_dialog"));
    assert!(modals.contains("request_delete_preset"));
    assert!(!modals.contains("Sequence Player"));
}
