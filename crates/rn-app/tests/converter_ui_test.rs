// Render Night - F4: Format & Proxy Converter UI/state tests
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;

use rn_app::file_dialog::{FileDialogService, MockFileDialog, NativeFileDialog};
use rn_app::state::AppState;
use rn_core::persistence::QueuePersistence;
use rn_core::schemas::convert::ConvertPreset;
use rn_core::schemas::queue_state::{JobKind, JobStatus};

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn write_png_frames(dir: &Path, count: u32) {
    std::fs::create_dir_all(dir).unwrap();
    for n in 1..=count {
        let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([200, (n * 40) as u8, 10, 255]));
        img.save_with_format(
            dir.join(format!("shot_{n:04}.png")),
            image::ImageFormat::Png,
        )
        .unwrap();
    }
}

fn write_ppm_frames(dir: &Path, count: u32) {
    std::fs::create_dir_all(dir).unwrap();
    for n in 1..=count {
        let mut data = b"P6\n16 16\n255\n".to_vec();
        for _ in 0..(16 * 16) {
            data.extend_from_slice(&[200, (n * 40) as u8, 10]);
        }
        std::fs::write(dir.join(format!("shot_{n:04}.ppm")), data).unwrap();
    }
}

#[test]
fn converter_form_adds_a_persisted_convert_job() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if !rn_core::convert::ffmpeg_available() {
        // CI runners without ffmpeg: the converter e2e tests cover the real
        // ffmpeg path on machines that have it.
        eprintln!(
            "SKIP: ffmpeg missing; install with: {}",
            rn_core::convert::ffmpeg_install_command()
        );
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("frames");
    let out = temp.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    write_ppm_frames(&input, 4);

    let mut state = AppState::new().with_app_data_dir(temp.path().join("app"));
    state.open_converter();
    // Presets come from the detected ffmpeg, never a hardcoded list.
    if rn_core::convert::ffmpeg_available() {
        assert!(!state.converter_presets.is_empty());
        assert!(state.converter_presets.contains(&ConvertPreset::Mp4H264));
    }
    state.set_convert_input_dir(input.clone());
    state.converter.output_dir = Some(out.clone());
    assert_eq!(state.converter.frame_count, 4);
    assert_eq!(
        state.converter.input_pattern.as_deref(),
        Some("shot_%04d.ppm")
    );
    state.set_convert_fps(30.0);
    state.set_convert_quality(20);
    state.set_convert_preset(ConvertPreset::Proxy);

    let id = state.add_convert_job().expect("convert job added");
    let job = state
        .queue_state
        .jobs
        .iter()
        .find(|j| j.id == id)
        .expect("job in queue");
    assert_eq!(job.kind, JobKind::Convert);
    assert_eq!(job.status, JobStatus::Pending);
    let cfg = job.convert.as_ref().expect("convert settings");
    assert_eq!(cfg.preset, ConvertPreset::Proxy);
    assert_eq!(cfg.frame_count, 4);
    assert_eq!(cfg.fps, 30.0);
    assert_eq!(cfg.quality, 20);
    assert!(cfg.output_path.ends_with("frames.mp4"));
    assert_eq!(state.active_modal, None);
    assert_eq!(state.active_nav_item, rn_app::state::NavItem::Queue);

    let summary = state.effective_settings_summary(job);
    assert!(summary.contains("4 frames"), "{summary}");
    assert!(summary.contains("Proxy"), "{summary}");

    // Persisted to queue-state.json as kind=convert with its settings.
    let saved = QueuePersistence::new(&temp.path().join("app"))
        .load_state()
        .unwrap();
    assert_eq!(saved.jobs.len(), 1);
    assert_eq!(saved.jobs[0].kind, JobKind::Convert);
    assert_eq!(
        saved.jobs[0].convert.as_ref().unwrap().preset,
        ConvertPreset::Proxy
    );
}

#[test]
fn converter_uses_native_pickers_for_input_and_output() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("frames");
    let out = temp.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    write_ppm_frames(&input, 3);

    let mut state = AppState::new().with_app_data_dir(temp.path().join("app"));
    let dialog = Arc::new(MockFileDialog::new());
    state.file_dialog = dialog.clone();
    dialog.set_input_folder(Some(input.clone()));
    dialog.set_output_folder(Some(out.clone()));

    state.open_converter();
    state.prompt_convert_input_folder();
    state.wait_for_file_picker();
    assert_eq!(dialog.picker_input_calls(), 1);
    assert_eq!(state.converter.input_dir.as_deref(), Some(input.as_path()));
    assert_eq!(state.converter.frame_count, 3);

    state.prompt_convert_output_folder();
    state.wait_for_file_picker();
    assert_eq!(dialog.pick_folder_calls(), 1);
    assert_eq!(state.converter.output_dir.as_deref(), Some(out.as_path()));
}

#[test]
fn converter_without_ffmpeg_shows_the_exact_install_command() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let prev = std::env::var("RN_FFMPEG_BIN").ok();
    std::env::set_var("RN_FFMPEG_BIN", "/nonexistent/rn-no-ffmpeg");

    let mut state =
        AppState::new().with_app_data_dir(tempfile::tempdir().unwrap().path().to_path_buf());
    state.open_converter();
    assert!(!state.converter_ffmpeg_ok);
    assert!(state.converter_presets.is_empty());
    let expected = AppState::converter_install_command();
    let err = state.build_convert_config().unwrap_err();
    assert!(err.contains(&expected), "error: {err}");
    assert_eq!(state.add_convert_job(), None);
    // The modal and the error toast both carry the install command.
    let toast = state
        .toasts
        .last()
        .map(|t| t.message.clone())
        .unwrap_or_default();
    assert!(toast.contains(&expected), "toast: {toast}");

    // The modal source renders the install command instead of fake controls.
    let src = include_str!("../src/ui/converter.rs");
    assert!(src.contains("Install it with:"));
    assert!(src.contains("AppState::converter_install_command()"));

    match prev {
        Some(v) => std::env::set_var("RN_FFMPEG_BIN", v),
        None => std::env::remove_var("RN_FFMPEG_BIN"),
    }
}

#[test]
fn deps_setup_reports_progress_and_a_retryable_failure() {
    use rn_app::state::{DepsMsg, DepsStatus};
    use rn_core::deps::{DepsError, SetupStage, Tool};

    let mut state =
        AppState::new().with_app_data_dir(tempfile::tempdir().unwrap().path().to_path_buf());

    state
        .deps_setup
        .tx
        .send(DepsMsg::Stage(SetupStage::Downloading {
            tool: Tool::Ffmpeg,
            got: 5_000,
            total: 10_000,
        }))
        .unwrap();
    state.poll_deps_setup();
    assert!(state.deps_setup.status.is_working());
    assert_eq!(state.deps_setup.status.percent(), Some(50.0));

    state
        .deps_setup
        .tx
        .send(DepsMsg::Finished(Err(DepsError::Network {
            message: "Could not resolve host".to_string(),
        })))
        .unwrap();
    state.poll_deps_setup();
    assert!(!state.deps_setup.running);
    match &state.deps_setup.status {
        DepsStatus::Failed { message, retryable } => {
            assert!(*retryable, "a network error can be retried");
            assert!(message.contains("Retry"), "{message}");
        }
        other => panic!("expected Failed, got {other:?}"),
    }
}

#[test]
fn deps_setup_worker_finds_an_override_without_downloading() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let prev_ff = std::env::var("RN_FFMPEG_BIN").ok();
    let prev_probe = std::env::var("RN_FFPROBE_BIN").ok();
    // An existing executable satisfies both lookups, so the worker finishes
    // without a network request. This exercises the real thread and channel.
    let exe = std::env::current_exe().unwrap();
    std::env::set_var("RN_FFMPEG_BIN", &exe);
    std::env::set_var("RN_FFPROBE_BIN", &exe);

    let mut state =
        AppState::new().with_app_data_dir(tempfile::tempdir().unwrap().path().to_path_buf());
    state.start_ffmpeg_setup();
    assert!(state.deps_setup.running);

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while state.deps_setup.running && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
        state.poll_deps_setup();
    }
    state.poll_deps_setup();
    assert!(!state.deps_setup.running, "the worker must finish");
    match &state.deps_setup.status {
        rn_app::state::DepsStatus::Ready { .. } => {}
        other => panic!("expected Ready, got {other:?}"),
    }

    match prev_ff {
        Some(v) => std::env::set_var("RN_FFMPEG_BIN", v),
        None => std::env::remove_var("RN_FFMPEG_BIN"),
    }
    match prev_probe {
        Some(v) => std::env::set_var("RN_FFPROBE_BIN", v),
        None => std::env::remove_var("RN_FFPROBE_BIN"),
    }
}

#[test]
fn queue_with_only_a_convert_job_starts_without_blender() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let prev_bin = std::env::var("RN_BLENDER_BIN").ok();
    let prev_ff = std::env::var("RN_FFMPEG_BIN").ok();
    std::env::set_var("RN_BLENDER_BIN", "/nonexistent/rn-no-blender");
    std::env::set_var("RN_FFMPEG_BIN", "/nonexistent/rn-no-ffmpeg");

    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("frames");
    let out = temp.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    write_ppm_frames(&input, 2);

    let mut state = AppState::new().with_app_data_dir(temp.path().join("app"));
    state.open_converter();
    state.set_convert_input_dir(input);
    state.converter.output_dir = Some(out);
    // Bypass the ffmpeg gate of build_convert_config by inserting the job
    // through the queue state, as a reloaded queue would.
    let job_id = "job-convert-only";
    let mut job: rn_core::schemas::queue_state::Job = serde_json::from_value(serde_json::json!({
        "id": job_id,
        "kind": "convert",
        "blendPath": "/tmp/in",
        "name": "in.mp4",
        "status": "pending",
        "range": {"start": 1, "end": 2, "step": 1},
        "createdAt": 0,
        "convert": {
            "inputDir": "/tmp/in",
            "inputPattern": "frame_%04d.ppm",
            "startNumber": 1,
            "frameCount": 2,
            "fps": 24.0,
            "preset": "mp4_h264",
            "quality": 23,
            "outputPath": "/tmp/out/in.mp4"
        }
    }))
    .unwrap();
    job.stitch_to_mp4 = false;
    state.queue_state.jobs.push(job);

    state.start_queue();
    assert_eq!(state.queue_status, rn_core::queue::QueueStatus::Running);
    let last_toast = state
        .toasts
        .last()
        .map(|t| t.message.clone())
        .unwrap_or_default();
    assert!(
        !last_toast.contains("No Blender found"),
        "a convert-only queue must not ask for Blender: {last_toast}"
    );

    match prev_bin {
        Some(v) => std::env::set_var("RN_BLENDER_BIN", v),
        None => std::env::remove_var("RN_BLENDER_BIN"),
    }
    match prev_ff {
        Some(v) => std::env::set_var("RN_FFMPEG_BIN", v),
        None => std::env::remove_var("RN_FFMPEG_BIN"),
    }
}

#[test]
fn stitch_to_mp4_is_off_by_default_and_toggles() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp = tempfile::tempdir().unwrap();
    let mut state = AppState::new().with_app_data_dir(temp.path().to_path_buf());
    let id = state.add_job(
        "scene.blend",
        "/tmp/scene.blend",
        1,
        10,
        "CPU",
        "CYCLES",
        Some(serde_json::json!({})),
    );
    let job = state.queue_state.jobs.iter().find(|j| j.id == id).unwrap();
    assert!(!job.stitch_to_mp4, "stitch must be off by default");

    state.set_job_stitch_to_mp4(&id, true);
    let saved = QueuePersistence::new(temp.path()).load_state().unwrap();
    assert!(saved.jobs[0].stitch_to_mp4);
    assert_eq!(
        saved.jobs[0].kind,
        JobKind::Blender,
        "old jobs default to the Blender job kind"
    );

    let src = include_str!("../src/ui/job_editor.rs");
    assert!(src.contains("btn-toggle-stitch-mp4"));
    assert!(src.contains("Stitch to MP4 when finished"));
}

#[test]
fn native_picker_uses_rn_test_env_in_automation_mode() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("seq-in");
    let out = temp.path().join("seq-out");
    std::fs::create_dir_all(&input).unwrap();
    std::fs::create_dir_all(&out).unwrap();
    write_ppm_frames(&input, 1);
    let prev = [
        std::env::var("RN_AUTOMATION").ok(),
        std::env::var("RN_TEST_FILES").ok(),
        std::env::var("RN_TEST_FOLDER").ok(),
    ];
    std::env::set_var("RN_AUTOMATION", "1");
    std::env::set_var("RN_TEST_FILES", &input);
    std::env::set_var("RN_TEST_FOLDER", &out);

    let dialog = NativeFileDialog;
    assert_eq!(dialog.pick_input_folder(), Some(input.clone()));
    assert_eq!(dialog.pick_output_folder(), Some(out.clone()));
    assert_eq!(dialog.pick_blend_files(), Some(vec![input.clone()]));

    for (key, val) in [
        ("RN_AUTOMATION", prev[0].clone()),
        ("RN_TEST_FILES", prev[1].clone()),
        ("RN_TEST_FOLDER", prev[2].clone()),
    ] {
        match val {
            Some(v) => std::env::set_var(key, v),
            None => std::env::remove_var(key),
        }
    }
}

#[test]
fn rn_audio_off_silences_queue_completion_sound() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let prev = std::env::var("RN_AUDIO").ok();
    std::env::set_var("RN_AUDIO", "off");
    let mut state = AppState::new();
    state.queue_status = rn_core::queue::QueueStatus::Running;
    let before = rn_core::sound::audio_device_open_attempts();
    state.handle_queue_event(rn_core::queue::QueueEvent::StateChanged {
        state: rn_core::queue::QueueStatus::Idle,
        active_job_id: None,
    });
    std::thread::sleep(std::time::Duration::from_millis(80));
    let after = rn_core::sound::audio_device_open_attempts();
    match prev {
        Some(v) => std::env::set_var("RN_AUDIO", v),
        None => std::env::remove_var("RN_AUDIO"),
    }
    assert_eq!(after, before, "RN_AUDIO=off must not open an audio device");
}

#[test]
fn completion_toast_view_sequence_opens_viewer_and_video_export_adds_convert_job() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp = tempfile::tempdir().unwrap();
    let frames = temp.path().join("frames");
    write_png_frames(&frames, 3);
    let mut state = AppState::new().with_app_data_dir(temp.path().join("app"));
    let id = state.add_job(
        "scene.blend",
        "/tmp/scene.blend",
        1,
        3,
        "CPU",
        "CYCLES",
        Some(serde_json::json!({})),
    );
    if let Some(j) = state.queue_state.jobs.iter_mut().find(|j| j.id == id) {
        j.output_dir = Some(frames.to_string_lossy().to_string());
        j.status = JobStatus::Active;
    }

    state.handle_queue_event(rn_core::queue::QueueEvent::JobDone {
        job_id: id.clone(),
        status: rn_core::schemas::history::HistoryResult::Completed,
        completed_frames: 3,
        failed_frames: 0,
    });

    let toast = state
        .toasts
        .iter()
        .find(|t| t.message.starts_with("Finished:"))
        .expect("finish toast");
    assert!(
        !toast.actions.iter().any(|a| matches!(
            a.kind,
            rn_app::state::ToastActionKind::ConvertToVideo { .. }
        )),
        "no separate Convert action: conversion lives in the viewer"
    );
    let idx = toast
        .actions
        .iter()
        .position(|a| matches!(a.kind, rn_app::state::ToastActionKind::ViewFrames { .. }))
        .expect("View Sequence on the finish toast");
    let toast_id = toast.id.clone();

    state.dispatch_toast_action(&toast_id, idx);
    assert!(state.grade.is_some(), "View Sequence opens the viewer");
    assert_eq!(state.grade.as_ref().unwrap().frames.len(), 3);

    // Video-only export from the same viewer adds a real convert job.
    state.open_grade_export();
    state.grade_export.video_only = true;
    let out = temp.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    state.grade_export.output_dir = Some(out.clone());
    let job_id = state.add_grade_export_job().expect("video-only export job");
    let job = state
        .queue_state
        .jobs
        .iter()
        .find(|j| j.id == job_id)
        .expect("queued convert job");
    assert_eq!(job.kind, JobKind::Convert);
    let cfg = job.convert.as_ref().expect("convert config");
    assert_eq!(cfg.frame_count, 3);
    assert_eq!(cfg.preset, ConvertPreset::Mp4H264);
    assert!(cfg.output_path.ends_with("frames.mp4"));
}
