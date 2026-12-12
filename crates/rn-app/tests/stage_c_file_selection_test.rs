// Render Night - Stage C / F3-3: native pickers only
// SPDX-License-Identifier: GPL-3.0-or-later

use rn_app::file_dialog::MockFileDialog;
use rn_app::state::AppState;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn test_tier_1_native_dialog_success_adds_files_directly() {
    let mut state = AppState::new();
    let sample_file = PathBuf::from("tests/fixtures/eevee-basic.blend");
    let mock_dialog = Arc::new(MockFileDialog::with_blend_files(vec![sample_file.clone()]));
    state.file_dialog = mock_dialog.clone();

    // Invoking prompt_add_blend_files picks on a worker thread; the result lands
    // on the next frame. wait_for_file_picker applies it deterministically.
    state.prompt_add_blend_files();
    state.wait_for_file_picker();

    assert_eq!(mock_dialog.pick_blend_calls(), 1);
    assert_eq!(state.queue_state.jobs.len(), 1);
    assert!(state.queue_state.jobs[0]
        .blend_path
        .contains("eevee-basic.blend"));
    assert_eq!(state.active_modal, None);
}

#[test]
fn test_cancelling_native_dialog_does_not_open_a_second_dialog() {
    let mut state = AppState::new();
    // Empty mock dialog simulates the user closing the picker without choosing
    let mock_dialog = Arc::new(MockFileDialog::new());
    state.file_dialog = mock_dialog.clone();

    assert_eq!(state.active_modal, None);

    // Cancelling the OS dialog must cancel the action: no second, in-app browser
    // and no surprise job is added.
    state.prompt_add_blend_files();
    state.wait_for_file_picker();

    assert_eq!(mock_dialog.pick_blend_calls(), 1);
    assert_eq!(state.active_modal, None);
    assert_eq!(state.queue_state.jobs.len(), 0);
    assert!(!state.picker_in_flight);
}

#[test]
fn test_output_folder_picker_sets_the_job_folder() {
    let mut state = AppState::new();
    let mock_dialog = Arc::new(MockFileDialog::new());
    state.file_dialog = mock_dialog.clone();
    state.add_blend_files(vec![PathBuf::from("tests/fixtures/eevee-basic.blend")]);
    let job_id = state.queue_state.jobs[0].id.clone();

    let folder = PathBuf::from("/tmp/rn-out-folder");
    mock_dialog.set_output_folder(Some(folder.clone()));

    state.prompt_output_folder(&job_id);
    state.wait_for_file_picker();

    assert_eq!(mock_dialog.pick_folder_calls(), 1);
    assert_eq!(
        state.queue_state.jobs[0].output_dir.as_deref(),
        Some(folder.to_string_lossy().as_ref())
    );
    assert_eq!(state.active_modal, None, "no browser window opened");
}

#[test]
fn test_output_folder_picker_without_backend_shows_install_hint() {
    let mut state = AppState::new();
    let mock_dialog = Arc::new(MockFileDialog::new());
    state.file_dialog = mock_dialog.clone();
    state.add_blend_files(vec![PathBuf::from("tests/fixtures/eevee-basic.blend")]);
    let job_id = state.queue_state.jobs[0].id.clone();

    state.prompt_output_folder(&job_id);
    state.wait_for_file_picker();

    assert_eq!(state.active_modal, None, "no browser window opened");
    let hint = AppState::native_dialog_install_hint();
    assert!(
        hint.contains("xdg-desktop-portal") || hint.contains("portal"),
        "hint names an install: {hint}"
    );
}

#[test]
fn test_no_in_app_file_browser_exists() {
    // The in-app browser was deleted: no entry point, no renderer, no state.
    let queue_view = include_str!("../src/ui/queue_view.rs");
    assert!(!queue_view.contains("Browse inside"));
    assert!(!queue_view.contains("open_file_browser"));

    let modals = include_str!("../src/ui/modals.rs");
    assert!(!modals.contains("render_file_browser"));

    let state = include_str!("../src/state.rs");
    assert!(!state.contains("FileBrowserState"));
    assert!(!state.contains("open_file_browser"));
}

#[test]
fn test_locating_blender_uses_the_native_picker_only() {
    let mut state = AppState::new();
    let mock_dialog = Arc::new(MockFileDialog::new());
    state.file_dialog = mock_dialog.clone();

    state.prompt_locate_blender();
    state.wait_for_file_picker();

    assert_eq!(mock_dialog.pick_blender_calls(), 1);
    assert_eq!(state.active_modal, None);
}
