// Render Night - Phase F4 display tests: toast lifecycle and real preview frames
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rn_app::state::{AppState, ToastAction, ToastActionKind, ToastSeverity, VISIBLE_TOASTS};
use rn_core::queue::QueueEvent;
use rn_core::schemas::history::HistoryResult;

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/f4_display_scratch")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn write_png(path: &Path, rgb: [u8; 3]) {
    let mut img = image::RgbImage::new(8, 8);
    for pixel in img.pixels_mut() {
        *pixel = image::Rgb(rgb);
    }
    image::DynamicImage::ImageRgb8(img)
        .save_with_format(path, image::ImageFormat::Png)
        .expect("write png");
}

fn write_jpeg(path: &Path) {
    let mut img = image::RgbImage::new(8, 8);
    for (x, y, pixel) in img.enumerate_pixels_mut() {
        *pixel = image::Rgb([(30 + x * 20) as u8, 180, (50 + y * 20) as u8]);
    }
    image::DynamicImage::ImageRgb8(img)
        .save_with_format(path, image::ImageFormat::Jpeg)
        .expect("write jpeg");
}

fn write_exr(path: &Path) {
    exr::prelude::write_rgba_file(path, 8, 8, |x, y| {
        (x as f32 / 7.0, y as f32 / 7.0, 0.5f32, 1.0f32)
    })
    .expect("write exr");
}

fn wait_for_preview(state: &mut AppState, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        state.poll_preview_decode();
        if state.preview.image.is_some() || state.preview.error.is_some() {
            return state.preview.image.is_some();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

fn push_job(state: &mut AppState, name: &str, pattern: Option<String>) -> String {
    let id = state.add_job(
        name,
        "/tmp/f4_display_test.blend",
        1,
        3,
        "CPU",
        "CYCLES",
        Some(serde_json::json!({})),
    );
    if let Some(job) = state.queue_state.jobs.iter_mut().find(|j| j.id == id) {
        job.output_pattern = pattern;
    }
    id
}

#[test]
fn info_warning_and_error_toasts_have_the_right_lifecycle() {
    let mut state = AppState::new();

    state.add_toast("info", None);
    state.add_warning_toast("warning");
    state.add_error_toast("error");
    assert_eq!(state.toasts[0].severity, ToastSeverity::Info);
    assert_eq!(state.toasts[1].severity, ToastSeverity::Warning);
    assert_eq!(state.toasts[2].severity, ToastSeverity::Error);

    let info_ttl = state.toasts[0]
        .expires_at
        .expect("info toast expires")
        .saturating_duration_since(Instant::now());
    assert!(info_ttl <= Duration::from_secs(4), "info ttl {info_ttl:?}");
    assert!(info_ttl > Duration::from_secs(3), "info ttl {info_ttl:?}");
    let warn_ttl = state.toasts[1]
        .expires_at
        .expect("warning toast expires")
        .saturating_duration_since(Instant::now());
    assert!(
        warn_ttl <= Duration::from_secs(8),
        "warning ttl {warn_ttl:?}"
    );
    assert!(
        warn_ttl > Duration::from_secs(7),
        "warning ttl {warn_ttl:?}"
    );
    assert!(
        state.toasts[2].expires_at.is_none(),
        "error toast stays until dismissed"
    );

    // Force the two timed toasts past their deadline; the error stays.
    let past = Instant::now() - Duration::from_secs(1);
    state.toasts[0].expires_at = Some(past);
    state.toasts[1].expires_at = Some(past);
    assert!(state.prune_toasts());
    assert_eq!(state.toasts.len(), 1);
    assert_eq!(state.toasts[0].message, "error");

    // Click-to-dismiss / close button.
    let id = state.toasts[0].id.clone();
    assert!(state.dismiss_toast(&id));
    assert!(state.toasts.is_empty());
    assert!(!state.dismiss_toast(&id));
}

#[test]
fn escape_dismisses_one_toast_at_a_time_and_stack_collapses() {
    let mut state = AppState::new();
    for i in 0..(VISIBLE_TOASTS + 2) {
        state.add_toast(&format!("toast {i}"), None);
    }
    assert_eq!(state.toasts.len(), VISIBLE_TOASTS + 2);
    let newest = state.toasts.last().unwrap().message.clone();
    state.handle_key_event("Escape", false, false, false);
    assert_eq!(state.toasts.len(), VISIBLE_TOASTS + 1);
    assert!(!state.toasts.iter().any(|t| t.message == newest));

    // Collapsing older ones keeps the newest `VISIBLE_TOASTS`.
    let kept: Vec<String> = state
        .toasts
        .iter()
        .rev()
        .take(VISIBLE_TOASTS)
        .map(|t| t.message.clone())
        .collect();
    assert!(state.dismiss_older_toasts(VISIBLE_TOASTS));
    let now: Vec<String> = state.toasts.iter().map(|t| t.message.clone()).collect();
    assert_eq!(now.len(), VISIBLE_TOASTS);
    for msg in kept {
        assert!(now.contains(&msg));
    }
}

#[test]
fn toast_actions_are_kept_and_undo_works_through_the_action_dispatch() {
    let mut state = AppState::new();
    state.load_acceptance_scenario();
    let initial = state.queue_state.jobs.len();
    let job_id = state.queue_state.jobs[0].id.clone();
    state.remove_job_with_undo(&job_id);
    assert_eq!(state.queue_state.jobs.len(), initial - 1);
    let toast = state.toasts.last().expect("undo toast").clone();
    assert_eq!(toast.actions.len(), 1);
    assert_eq!(toast.actions[0].kind, ToastActionKind::UndoRemoval);
    state.dispatch_toast_action(&toast.id, 0);
    assert_eq!(state.queue_state.jobs.len(), initial);
    assert!(state.toasts.iter().all(|t| t.id != toast.id));

    // Action buttons for the completion toast (worker 3) fit the same API.
    state.add_toast_with_actions(
        "Render finished",
        vec![ToastAction {
            id: "open".to_string(),
            label: "Open folder".to_string(),
            kind: ToastActionKind::ConvertToVideo {
                job_id: "job".to_string(),
            },
        }],
    );
    let completion = state.toasts.last().unwrap().clone();
    assert_eq!(completion.actions[0].label, "Open folder");
    state.dispatch_toast_action(&completion.id, 0);
    assert!(state.toasts.iter().all(|t| t.id != completion.id));
}

#[test]
fn png_jpeg_and_exr_frames_decode_off_the_ui_thread_into_the_preview() {
    let dir = scratch("formats");
    let mut state = AppState::new().with_app_data_dir(dir.join("data"));
    let job = push_job(&mut state, "shot.blend", None);

    let cases = [
        ("frame_0001.png", false, 0),
        ("frame_0002.jpg", false, 1),
        ("frame_0003.exr", true, 2),
    ];
    for (name, tone_mapped, frame) in cases {
        let path = dir.join(name);
        match frame {
            0 => write_png(&path, [220, 40, 40]),
            1 => write_jpeg(&path),
            _ => write_exr(&path),
        }
        state.handle_queue_event(QueueEvent::JobStart {
            job_id: job.clone(),
            total_frames: 3,
            frames: vec![1, 2, 3],
        });
        state.handle_queue_event(QueueEvent::FrameDone {
            job_id: job.clone(),
            frame: frame + 1,
            saved_path: Some(path.to_string_lossy().to_string()),
            eta_seconds: None,
        });
        assert_eq!(state.preview.file_name.as_deref(), Some(name));
        assert_eq!(state.preview.tone_mapped, tone_mapped);
        assert!(
            wait_for_preview(&mut state, Duration::from_secs(10)),
            "preview decode failed for {name}: {:?}",
            state.preview.error
        );
        assert_eq!(state.preview.frame, Some(frame + 1));
        let image = state.preview.image.as_ref().expect("preview image");
        assert!(image.width > 0 && image.height > 0);
    }
}

#[test]
fn preview_starts_waiting_then_click_opens_the_sequence_player_at_that_frame() {
    let dir = scratch("sequence");
    let frames_dir = dir.join("frames");
    std::fs::create_dir_all(&frames_dir).unwrap();
    for f in 1..=3 {
        write_png(
            &frames_dir.join(format!("shot_{:04}.png", f)),
            [f as u8 * 60, 90, 140],
        );
    }
    let mut state = AppState::new().with_app_data_dir(dir.join("data"));
    let job = push_job(&mut state, "shot.blend", None);
    state.handle_queue_event(QueueEvent::JobStart {
        job_id: job.clone(),
        total_frames: 3,
        frames: vec![1, 2, 3],
    });
    assert!(state.preview.image.is_none());
    assert!(!state.preview.is_video);

    let frame2 = frames_dir.join("shot_0002.png");
    state.handle_queue_event(QueueEvent::FrameDone {
        job_id: job.clone(),
        frame: 2,
        saved_path: Some(frame2.to_string_lossy().to_string()),
        eta_seconds: None,
    });
    assert!(wait_for_preview(&mut state, Duration::from_secs(10)));
    assert_eq!(
        state.preview.sequence_pattern.as_deref(),
        Some("shot_####.png")
    );
    assert_eq!(
        state.preview.sequence_dir.as_deref(),
        Some(frames_dir.as_path())
    );

    state.open_preview_in_sequence_player(None);
    assert!(state.is_sequence_player_open);
    let player = state.sequence_player.as_ref().expect("sequence player");
    assert_eq!(player.clock.current_frame, 2);
    assert_eq!(player.sequence_dir.as_deref(), Some(frames_dir.as_path()));
    assert!(player.current_frame_data.is_some());
}

#[test]
fn video_job_shows_waiting_then_extracts_a_thumbnail_with_ffmpeg() {
    let dir = scratch("video");
    let png = dir.join("seed.png");
    write_png(&png, [40, 200, 80]);
    let mp4 = dir.join("shot.mp4");
    let status = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-v",
            "error",
            "-loop",
            "1",
            "-i",
            &png.to_string_lossy(),
            "-t",
            "0.2",
            "-r",
            "24",
            "-vf",
            "scale=16:16",
            "-pix_fmt",
            "yuv420p",
            &mp4.to_string_lossy(),
        ])
        .status();
    if !matches!(status, Ok(s) if s.success()) || !mp4.exists() {
        eprintln!("ffmpeg unavailable; skipping video thumbnail test");
        return;
    }

    let mut state = AppState::new().with_app_data_dir(dir.join("data"));
    let job = push_job(
        &mut state,
        "shot.blend",
        Some(mp4.to_string_lossy().to_string()),
    );
    state.handle_queue_event(QueueEvent::JobStart {
        job_id: job.clone(),
        total_frames: 2,
        frames: vec![1, 2],
    });
    assert!(state.preview.is_video);
    assert!(!state.preview.video_finished);
    assert!(!state.preview.decoding);
    assert!(!state.preview.video_finished);

    // A per-frame FrameDone on a video job must not try to decode the video.
    state.handle_queue_event(QueueEvent::FrameDone {
        job_id: job.clone(),
        frame: 1,
        saved_path: Some(mp4.to_string_lossy().to_string()),
        eta_seconds: None,
    });
    assert!(state.preview.image.is_none());
    assert!(!state.preview.decoding);

    state.handle_queue_event(QueueEvent::JobDone {
        job_id: job.clone(),
        status: HistoryResult::Completed,
        completed_frames: 2,
        failed_frames: 0,
    });
    assert!(state.preview.video_finished);
    assert!(
        wait_for_preview(&mut state, Duration::from_secs(15)),
        "ffmpeg thumbnail preview failed: {:?}",
        state.preview.error
    );
    assert_eq!(state.preview.file_name.as_deref(), Some("shot.mp4"));
}
