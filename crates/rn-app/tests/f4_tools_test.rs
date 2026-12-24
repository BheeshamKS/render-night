// Render Night - Phase F4 Tools: Sequence Player load, actions, discoverability
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rn_app::state::{AppState, ModalState, NavItem, ToastActionKind};
use rn_app::MockFileDialog;
use rn_core::queue::QueueEvent;
use rn_core::schemas::history::{HistoryEntry, HistoryResult};

fn write_frames(dir: &Path, count: u32, prefix: &str) {
    std::fs::create_dir_all(dir).unwrap();
    for f in 1..=count {
        let mut img = image::RgbaImage::new(64, 36);
        for (x, y, px) in img.enumerate_pixels_mut() {
            let r = ((f * 40) % 256) as u8;
            let g = ((x * 3) % 256) as u8;
            let b = ((y * 5) % 256) as u8;
            *px = image::Rgba([r, g, b, 255]);
        }
        img.save_with_format(
            dir.join(format!("{}_{:04}.png", prefix, f)),
            image::ImageFormat::Png,
        )
        .unwrap();
    }
}

#[test]
fn sequence_viewer_opens_from_folder_and_steps_real_pngs() {
    let tmp = tempfile::tempdir().unwrap();
    let frames = tmp.path().join("frames");
    write_frames(&frames, 4, "shot");
    let mut state = AppState::new().with_app_data_dir(tmp.path().join("data"));

    assert!(state.open_sequence_folder(&frames));
    let g = state.grade.as_ref().expect("merged Sequence Viewer opens");
    assert_eq!(g.sequence_dir.as_path(), frames.as_path());
    assert_eq!(g.frames.len(), 4);
    assert!(!state.is_sequence_player_open, "no separate player screen");

    // Step forward with the transport action (key and step helper).
    let keys = rn_app::grade::GradeSession::handle_key;
    let _ = keys; // handler lives on GradeSession; step through the session
    state.grade.as_mut().unwrap().step_frame(2);
    {
        let g = state.grade.as_ref().unwrap();
        assert_eq!(g.frame_index, 2);
        assert_eq!(g.current_frame().frame_number, Some(3));
    }
}

#[test]
fn sequence_viewer_accepts_every_frame_in_a_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let frames = tmp.path().join("frames");
    write_frames(&frames, 6, "beauty");
    let mut state = AppState::new().with_app_data_dir(tmp.path().join("data"));
    assert!(state.open_sequence_folder(&frames));
    let g = state.grade.as_ref().unwrap();
    assert_eq!(g.frames.len(), 6);
    assert_eq!(g.frames[0].path.file_name().unwrap(), "beauty_0001.png");
    assert_eq!(g.frames[5].path.file_name().unwrap(), "beauty_0006.png");
}

#[test]
fn job_done_toast_shows_actions_and_view_frames_loads_sequence() {
    let tmp = tempfile::tempdir().unwrap();
    let blend = tmp.path().join("shot.blend");
    std::fs::write(&blend, b"blend").unwrap();
    let out_dir = tmp.path().join("render");
    write_frames(&out_dir, 2, "shot");

    let mut state = AppState::new().with_app_data_dir(tmp.path().join("data"));
    let job_id = state.add_job(
        "shot.blend",
        &blend.to_string_lossy(),
        1,
        2,
        "GPU",
        "CYCLES",
        Some(serde_json::json!({})),
    );
    if let Some(job) = state.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
        job.output_pattern = Some("shot_####.png".to_string());
    }

    state.handle_queue_event(QueueEvent::JobDone {
        job_id: job_id.clone(),
        status: HistoryResult::Completed,
        completed_frames: 2,
        failed_frames: 0,
    });

    assert_eq!(state.last_frames_dir.as_deref(), Some(out_dir.as_path()));
    let toast = state
        .toasts
        .iter()
        .find(|t| t.message.starts_with("Finished:"))
        .expect("job completion toast")
        .clone();
    let toast_id = toast.id.clone();
    let actions = toast.actions.clone();
    let labels: Vec<&str> = actions.iter().map(|a| a.label.as_str()).collect();
    assert_eq!(labels, vec!["Open Output Folder", "View Sequence"]);

    let view_idx = actions
        .iter()
        .position(|a| matches!(a.kind, ToastActionKind::ViewFrames { .. }))
        .unwrap();
    state.dispatch_toast_action(&toast_id, view_idx);
    assert!(state.grade.is_some(), "View Sequence opens the viewer");
    assert!(!state.is_sequence_player_open);
    let g = state.grade.as_ref().unwrap();
    assert_eq!(g.sequence_dir.as_path(), out_dir.as_path());
    assert_eq!(g.frames.len(), 2);
    assert_eq!(g.frame_index, 0);
    state.close_grade_session();
}

#[test]
fn finished_video_job_offers_view_render_in_toast_and_row() {
    let tmp = tempfile::tempdir().unwrap();
    let blend = tmp.path().join("shot.blend");
    std::fs::write(&blend, b"blend").unwrap();
    let out_dir = tmp.path().join("render");
    std::fs::create_dir_all(&out_dir).unwrap();
    std::fs::write(out_dir.join("shot.mp4"), b"fake video").unwrap();

    let mut state = AppState::new().with_app_data_dir(tmp.path().join("data"));
    let job_id = state.add_job(
        "shot.blend",
        &blend.to_string_lossy(),
        1,
        2,
        "GPU",
        "CYCLES",
        Some(serde_json::json!({})),
    );
    if let Some(job) = state.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
        job.output_dir = Some(out_dir.to_string_lossy().to_string());
        job.output_pattern = Some("shot.mp4".to_string());
    }
    state.handle_queue_event(QueueEvent::JobDone {
        job_id: job_id.clone(),
        status: HistoryResult::Completed,
        completed_frames: 2,
        failed_frames: 0,
    });
    let toast = state
        .toasts
        .iter()
        .find(|t| t.message.starts_with("Finished:"))
        .expect("job completion toast")
        .clone();
    let labels: Vec<&str> = toast.actions.iter().map(|a| a.label.as_str()).collect();
    assert_eq!(
        labels,
        vec!["Open Output Folder", "View Sequence", "View Video"]
    );
    assert!(toast
        .actions
        .iter()
        .any(|a| matches!(a.kind, ToastActionKind::ViewRender { .. })));
    let src = include_str!("../src/ui/job_row.rs");
    assert!(src.contains("btn-job-view-render-"));
    assert!(src.contains("\"View Video\""));
    assert!(!src.contains("btn-job-convert-"));
}

#[test]
fn history_entry_opens_sequence_from_blend_relative_output_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let blend = tmp.path().join("shot.blend");
    std::fs::write(&blend, b"blend").unwrap();
    let out_dir = tmp.path().join("render");
    write_frames(&out_dir, 3, "shot");

    let mut state = AppState::new().with_app_data_dir(tmp.path().join("data"));
    state.history_entries.push(HistoryEntry {
        id: "h1".to_string(),
        job_id: "j1".to_string(),
        file_path: blend.to_string_lossy().to_string(),
        file_name: "shot.blend".to_string(),
        project: Some("shot".to_string()),
        scene: "Scene".to_string(),
        camera: "Camera".to_string(),
        frame_count: 3,
        total_time_seconds: 1.0,
        average_frame_time_seconds: 0.3,
        engine: "CYCLES".to_string(),
        device: "GPU".to_string(),
        result: HistoryResult::Completed,
        failed_frames: vec![],
        output_path: "//render/".to_string(),
        timestamp: 1,
    });

    assert_eq!(
        AppState::output_dir_for_history(&state.history_entries[0]),
        out_dir
    );
    assert!(state.open_sequence_for_history("h1"));
    let g = state
        .grade
        .as_ref()
        .expect("history opens the Sequence Viewer");
    assert_eq!(g.sequence_dir.as_path(), out_dir.as_path());
    assert_eq!(g.frames.len(), 3);
}

#[test]
fn sequence_player_uses_the_native_folder_picker() {
    let tmp = tempfile::tempdir().unwrap();
    let frames = tmp.path().join("frames");
    write_frames(&frames, 2, "shot");
    let dialog = Arc::new(MockFileDialog::new());
    dialog.set_frame_folder(Some(frames.clone()));
    let mut state = AppState::new()
        .with_app_data_dir(tmp.path().join("data"))
        .with_file_dialog(dialog.clone());

    state.prompt_sequence_folder();
    state.wait_for_file_picker();
    assert_eq!(dialog.pick_frame_folder_calls(), 1);
    let g = state
        .grade
        .as_ref()
        .expect("picker opens the Sequence Viewer");
    assert_eq!(g.sequence_dir.as_path(), frames.as_path());
    assert!(!state.is_sequence_player_open);

    // The Tools hint points at the Tools page and can be dismissed.
    assert!(!state.tools_hint_dismissed);
    state.set_nav_item(NavItem::Tools);
    state.dismiss_tools_hint();
    assert!(state.tools_hint_dismissed);
}

#[test]
fn converter_entry_point_uses_the_native_folder_picker() {
    let tmp = tempfile::tempdir().unwrap();
    let frames = tmp.path().join("frames");
    write_frames(&frames, 1, "shot");
    let dialog = Arc::new(MockFileDialog::new());
    dialog.set_frame_folder(Some(frames.clone()));
    let mut state = AppState::new()
        .with_app_data_dir(tmp.path().join("data"))
        .with_file_dialog(dialog);

    // The Tools card opens the converter modal; the modal picks the input
    // folder through the native input-folder picker.
    state.open_converter();
    assert_eq!(state.active_modal, Some(ModalState::Converter));
    state.prompt_convert_input_folder();
    state.wait_for_file_picker();
    assert_eq!(state.converter.input_dir.as_deref(), Some(frames.as_path()));
    assert_eq!(state.converter.frame_count, 1);
}

#[test]
fn toast_close_and_expiry_remove_toasts() {
    let tmp = tempfile::tempdir().unwrap();
    let mut state = AppState::new().with_app_data_dir(tmp.path().join("data"));
    state.add_toast("hello", None);
    let id = state.toasts[0].id.clone();
    state.dismiss_toast(&id);
    assert!(state.toasts.is_empty());

    state.add_toast("old", None);
    state.toasts[0].expires_at = Some(Instant::now() - Duration::from_millis(1));
    state.prune_toasts();
    assert!(state.toasts.is_empty());
}
