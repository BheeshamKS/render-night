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
fn sequence_player_opens_from_folder_and_steps_real_pngs() {
    let tmp = tempfile::tempdir().unwrap();
    let frames = tmp.path().join("frames");
    write_frames(&frames, 4, "shot");
    let mut state = AppState::new().with_app_data_dir(tmp.path().join("data"));

    assert!(state.open_sequence_folder(&frames));
    assert!(state.is_sequence_player_open);
    {
        let p = state.sequence_player.as_ref().unwrap();
        assert_eq!(p.file_pattern, "shot_####.png");
        assert_eq!((p.clock.start_frame, p.clock.end_frame), (1, 4));
        let frame = p.current_frame_data.as_ref().unwrap();
        assert_eq!((frame.frame, frame.width, frame.height), (1, 64, 36));
    }

    // Step forward with the transport action.
    state.sequence_player.as_mut().unwrap().seek_and_load(3);
    {
        let p = state.sequence_player.as_ref().unwrap();
        let frame = p.current_frame_data.as_ref().unwrap();
        assert_eq!(frame.frame, 3);
        assert_eq!(p.clock.current_frame, 3);
        // The pixel at (0,0) differs per frame, so this is frame 3's image.
        assert_eq!(frame.rgba[0], (3 * 40) as u8);
        assert!(p.cache.contains(1));
        assert!(p.cache.contains(3));
    }

    // Play: after 100 ms at 24 fps the clock advances at least one frame.
    {
        let p = state.sequence_player.as_mut().unwrap();
        p.seek_and_load(1);
        p.clock.play();
        assert!(p.clock.is_playing);
        let now = Instant::now() + Duration::from_millis(120);
        p.tick(now);
        assert!(
            p.clock.current_frame >= 2,
            "playing must advance the frame, got {}",
            p.clock.current_frame
        );
    }
}

#[test]
fn sequence_player_uses_decode_pool_ring_buffer_and_cache() {
    let tmp = tempfile::tempdir().unwrap();
    let frames = tmp.path().join("frames");
    write_frames(&frames, 6, "beauty");
    let mut state = AppState::new().with_app_data_dir(tmp.path().join("data"));
    assert!(state.open_sequence_folder(&frames));

    let p = state.sequence_player.as_mut().unwrap();
    // A tick feeds the read-ahead ring buffer and dispatches to the decode pool.
    p.tick(Instant::now());
    assert!(
        p.ring_buffer.in_flight_len() > 0 || p.ring_buffer.queue_len() > 0,
        "ring buffer must have read-ahead work after a tick"
    );

    // Wait for the decode pool to deliver more than the first frame.
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        p.tick(Instant::now());
        if p.cache.cached_frames().len() >= 3 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let cached = p.cache.cached_frames();
    assert!(
        cached.len() >= 3,
        "decode pool + ring buffer must fill the cache, got {cached:?}"
    );
    assert!(cached.contains(&1));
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
    assert_eq!(
        labels,
        vec!["Open Folder", "View Frames", "Convert to video", "Grade"]
    );

    let view_idx = actions
        .iter()
        .position(|a| matches!(a.kind, ToastActionKind::ViewFrames { .. }))
        .unwrap();
    state.dispatch_toast_action(&toast_id, view_idx);
    assert!(state.is_sequence_player_open);
    let p = state.sequence_player.as_ref().unwrap();
    assert_eq!((p.clock.start_frame, p.clock.end_frame), (1, 2));
    assert!(p.current_frame_data.is_some());

    // Convert action routes the folder to the converter entry point.
    state.handle_queue_event(QueueEvent::JobDone {
        job_id: job_id.clone(),
        status: HistoryResult::Completed,
        completed_frames: 2,
        failed_frames: 0,
    });
    let convert_toast = state
        .toasts
        .iter()
        .find(|t| t.message.starts_with("Finished:"))
        .expect("second job completion toast")
        .clone();
    let convert_idx = convert_toast
        .actions
        .iter()
        .position(|a| matches!(a.kind, ToastActionKind::ConvertToVideo { .. }))
        .unwrap();
    state.dispatch_toast_action(&convert_toast.id, convert_idx);
    assert_eq!(state.active_modal, Some(ModalState::Converter));
    assert_eq!(
        state.converter.input_dir.as_deref(),
        Some(out_dir.as_path())
    );

    // Grade action opens the Edit panel on the job's frames folder.
    state.handle_queue_event(QueueEvent::JobDone {
        job_id: job_id.clone(),
        status: HistoryResult::Completed,
        completed_frames: 2,
        failed_frames: 0,
    });
    let grade_toast = state
        .toasts
        .iter()
        .find(|t| t.message.starts_with("Finished:"))
        .expect("third job completion toast")
        .clone();
    let grade_idx = grade_toast
        .actions
        .iter()
        .position(|a| matches!(a.kind, ToastActionKind::Grade { .. }))
        .expect("finish toast has a Grade action");
    state.dispatch_toast_action(&grade_toast.id, grade_idx);
    assert!(
        state.grade.is_some(),
        "Grade action must open the Edit panel"
    );
    assert_eq!(
        state.grade.as_ref().unwrap().sequence_dir.as_path(),
        out_dir.as_path()
    );
    state.close_grade_session();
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
    assert!(state.is_sequence_player_open);
    let p = state.sequence_player.as_ref().unwrap();
    assert_eq!((p.clock.start_frame, p.clock.end_frame), (1, 3));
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
    assert!(state.is_sequence_player_open);
    assert_eq!(
        state
            .sequence_player
            .as_ref()
            .unwrap()
            .sequence_dir
            .as_deref(),
        Some(frames.as_path())
    );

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
