// Render Night - Format & Proxy Converter e2e (real ffmpeg + ffprobe)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use rn_core::convert::{
    binary_available, detect_sequence, ffmpeg_available, ffmpeg_bin, ffmpeg_install_command,
    ffprobe_bin, run_convert, supported_presets, CancelToken, ConvertOutcomeStatus,
};
use rn_core::queue::{QueueEngine, QueueEngineOptions};
use rn_core::schemas::convert::{ConvertJobConfig, ConvertPreset};
use rn_core::schemas::queue_state::{Job, JobStatus, QueueSettings, QueueState};

static ENV_LOCK: Mutex<()> = Mutex::new(());

/// Write `count` tiny PPM frames (P6) named frame_0001.ppm ...
fn write_ppm_frames(dir: &Path, count: u32, width: u32, height: u32) {
    std::fs::create_dir_all(dir).unwrap();
    for n in 1..=count {
        let mut data = format!("P6\n{width} {height}\n255\n").into_bytes();
        let r = (n * 20) as u8;
        for y in 0..height {
            for x in 0..width {
                data.push(r);
                data.push((x * 7) as u8);
                data.push((y * 5) as u8);
            }
        }
        std::fs::write(dir.join(format!("frame_{n:04}.ppm")), data).unwrap();
    }
}

/// (frame count, fps, width)
fn ffprobe_video(path: &Path) -> (u32, f64, u32) {
    let probe = ffprobe_bin();
    let out = Command::new(&probe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-count_frames",
            "-show_entries",
            "stream=nb_read_frames,r_frame_rate,width",
            "-of",
            "default=nw=1",
        ])
        .arg(path)
        .output()
        .expect("ffprobe must run");
    assert!(
        out.status.success(),
        "ffprobe failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    let mut frames = 0u32;
    let mut fps = 0.0f64;
    let mut width = 0u32;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("nb_read_frames=") {
            frames = v.trim().parse().unwrap_or(0);
        } else if let Some(v) = line.strip_prefix("r_frame_rate=") {
            if let Some((num, den)) = v.trim().split_once('/') {
                let n: f64 = num.parse().unwrap_or(0.0);
                let d: f64 = den.parse().unwrap_or(1.0);
                if d > 0.0 {
                    fps = n / d;
                }
            }
        } else if let Some(v) = line.strip_prefix("width=") {
            width = v.trim().parse().unwrap_or(0);
        }
    }
    (frames, fps, width)
}

fn base_config(dir: &Path, preset: ConvertPreset, output: PathBuf) -> ConvertJobConfig {
    ConvertJobConfig {
        input_dir: dir.to_string_lossy().to_string(),
        input_pattern: "frame_%04d.ppm".to_string(),
        start_number: 1,
        frame_count: 12,
        fps: 24.0,
        preset,
        quality: 23,
        output_path: output.to_string_lossy().to_string(),
    }
}

#[test]
fn converter_runs_real_ffmpeg_and_ffprobe_checks_output() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if !ffmpeg_available() || !binary_available(&ffprobe_bin()) {
        eprintln!(
            "UNVERIFIED: ffmpeg/ffprobe missing here. Install with: {}",
            ffmpeg_install_command()
        );
        // Missing ffmpeg must surface the exact install command, never a fake success.
        let err = supported_presets(&ffmpeg_bin()).unwrap_err();
        assert!(err.contains(&ffmpeg_install_command()));
        return;
    }

    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("seq");
    write_ppm_frames(&input, 12, 32, 32);

    let seq = detect_sequence(&input).expect("numbered sequence detected");
    assert_eq!(seq.pattern, "frame_%04d.ppm");
    assert_eq!(seq.start_number, 1);
    assert_eq!(seq.frame_count, 12);

    let presets = supported_presets(&ffmpeg_bin()).unwrap();
    assert!(presets.contains(&ConvertPreset::Mp4H264));
    assert!(presets.contains(&ConvertPreset::Mp4H265));
    assert!(presets.contains(&ConvertPreset::ProRes));
    assert!(presets.contains(&ConvertPreset::WebM));
    assert!(presets.contains(&ConvertPreset::Proxy));

    for preset in presets {
        let out = temp
            .path()
            .join(format!("out_{}.{}", preset.id(), preset.extension()));
        let cfg = base_config(&input, preset, out.clone());
        let mut progress_samples = 0;
        let outcome = run_convert(&cfg, &CancelToken::new(), |_p| {
            progress_samples += 1;
        })
        .unwrap_or_else(|e| panic!("{} conversion failed: {e}", preset.id()));
        assert_eq!(outcome.status, ConvertOutcomeStatus::Completed);
        assert_eq!(outcome.frames_done, 12);
        assert!(progress_samples > 0, "progress must be reported");
        assert!(out.exists(), "{} output must exist", preset.id());

        let (frames, fps, width) = ffprobe_video(&out);
        assert_eq!(frames, 12, "{} frame count via ffprobe", preset.id());
        assert!(
            (fps - 24.0).abs() < 0.05,
            "{} fps via ffprobe was {fps}",
            preset.id()
        );
        if preset == ConvertPreset::Proxy {
            assert!(
                width <= 1280,
                "proxy must be at most 1280 px wide, got {width}"
            );
        }
        eprintln!(
            "verified {} -> {} (frames={frames}, fps={fps:.2}, width={width})",
            preset.id(),
            out.display()
        );
    }
}

#[test]
fn converter_missing_ffmpeg_reports_exact_install_command() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let prev = std::env::var("RN_FFMPEG_BIN").ok();
    std::env::set_var("RN_FFMPEG_BIN", "/nonexistent/rn-no-ffmpeg");
    let available = ffmpeg_available();
    let temp = tempfile::tempdir().unwrap();
    let cfg = ConvertJobConfig {
        input_dir: temp.path().to_string_lossy().to_string(),
        input_pattern: "frame_%04d.ppm".to_string(),
        start_number: 1,
        frame_count: 1,
        fps: 24.0,
        preset: ConvertPreset::Mp4H264,
        quality: 18,
        output_path: temp.path().join("x.mp4").to_string_lossy().to_string(),
    };
    let result = if available {
        "ffmpeg was reported available despite RN_FFMPEG_BIN".to_string()
    } else {
        run_convert(&cfg, &CancelToken::new(), |_| {}).unwrap_err()
    };
    match prev {
        Some(v) => std::env::set_var("RN_FFMPEG_BIN", v),
        None => std::env::remove_var("RN_FFMPEG_BIN"),
    }
    assert!(!available);
    assert!(
        result.contains(&ffmpeg_install_command()),
        "missing ffmpeg error must show the install command: {result}"
    );
    assert!(result.contains("ffmpeg"));
}

fn mock_blender_bin() -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop();
    path.pop();
    path.push("target");
    path.push("debug");
    path.push(format!("rn-mock-blender{}", std::env::consts::EXE_SUFFIX));
    // The shared build directory may live in CARGO_TARGET_DIR.
    if !path.exists() {
        if let Ok(target) = std::env::var("CARGO_TARGET_DIR") {
            let alt = PathBuf::from(target)
                .join("debug")
                .join(format!("rn-mock-blender{}", std::env::consts::EXE_SUFFIX));
            if alt.exists() {
                return alt;
            }
        }
    }
    path
}

fn runner_script() -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop();
    path.pop();
    path.push("resources");
    path.push("python");
    path.push("render_runner.py");
    path
}

fn convert_job(id: &str, cfg: ConvertJobConfig) -> Job {
    serde_json::from_value(serde_json::json!({
        "id": id,
        "kind": "convert",
        "blendPath": cfg.input_dir,
        "name": "video.mp4",
        "status": "pending",
        "range": {"start": 1, "end": cfg.frame_count.max(1), "step": 1},
        "outputDir": Path::new(&cfg.output_path).parent().map(|p| p.to_string_lossy().to_string()),
        "outputPattern": Path::new(&cfg.output_path).file_name().map(|p| p.to_string_lossy().to_string()),
        "createdAt": 0,
        "convert": cfg
    }))
    .expect("convert job fixture")
}

#[test]
fn engine_runs_convert_job_with_progress_history_and_persisted_state() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            if !ffmpeg_available() {
                eprintln!(
                    "SKIP: ffmpeg missing; install with: {}",
                    ffmpeg_install_command()
                );
                return;
            }
            let temp = tempfile::tempdir().unwrap();
            let input = temp.path().join("seq");
            write_ppm_frames(&input, 8, 32, 32);
            let app_dir = temp.path().join("app");
            let out = temp.path().join("out").join("video.mp4");
            let cfg = ConvertJobConfig {
                input_dir: input.to_string_lossy().to_string(),
                input_pattern: "frame_%04d.ppm".to_string(),
                start_number: 1,
                frame_count: 8,
                fps: 24.0,
                preset: ConvertPreset::Mp4H264,
                quality: 23,
                output_path: out.to_string_lossy().to_string(),
            };
            let job = convert_job("convert-1", cfg);

            let (engine, handle) = QueueEngine::new(QueueEngineOptions {
                app_data_dir: app_dir.clone(),
                runtime_dir: temp.path().join("runtime"),
                logs_dir: temp.path().join("logs"),
                runner_script: runner_script(),
                blender_executable: vec!["false".to_string()],
            });
            let _keep = engine;
            let mut events = handle.subscribe();
            handle
                .update_state(QueueState {
                    version: 1,
                    jobs: vec![job],
                    settings: QueueSettings::default(),
                })
                .await
                .unwrap();
            handle.start().await.unwrap();

            let deadline = tokio::time::Instant::now() + tokio::time::Duration::from_secs(60);
            let mut saw_progress = false;
            let mut final_status;
            loop {
                while let Ok(ev) = events.try_recv() {
                    if matches!(ev, rn_core::queue::QueueEvent::JobProgress { .. }) {
                        saw_progress = true;
                    }
                }
                let st = handle.get_state().await.unwrap();
                final_status = st.jobs[0].status;
                if matches!(
                    final_status,
                    JobStatus::Done | JobStatus::Failed | JobStatus::Canceled
                ) {
                    break;
                }
                assert!(
                    tokio::time::Instant::now() < deadline,
                    "convert job did not finish in time (status {:?})",
                    final_status
                );
                tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
            }
            assert_eq!(final_status, JobStatus::Done);
            assert!(
                saw_progress,
                "engine must emit JobProgress for a converter job"
            );
            assert!(out.exists(), "converted video must exist");
            let (frames, fps, _) = ffprobe_video(&out);
            assert_eq!(frames, 8);
            assert!((fps - 24.0).abs() < 0.05);

            // History entry written and persisted.
            let entries = rn_core::history::HistoryStore::new(&app_dir)
                .get_entries()
                .unwrap();
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].engine, "convert:mp4_h264");
            assert_eq!(entries[0].frame_count, 8);
            assert_eq!(
                entries[0].result,
                rn_core::schemas::history::HistoryResult::Completed
            );
            assert!(entries[0].output_path.ends_with("video.mp4"));

            // Queue state persisted with kind=convert and status=done.
            let saved = std::fs::read_to_string(app_dir.join("queue-state.json")).unwrap();
            let value: serde_json::Value = serde_json::from_str(&saved).unwrap();
            assert_eq!(value["jobs"][0]["kind"], "convert");
            assert_eq!(value["jobs"][0]["status"], "done");
            assert_eq!(value["jobs"][0]["convert"]["preset"], "mp4_h264");
        });
}

#[test]
fn blender_job_with_stitch_to_mp4_produces_a_probed_mp4() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            if !ffmpeg_available() || !binary_available(&ffprobe_bin()) {
                eprintln!(
                    "SKIP: ffmpeg missing; install with: {}",
                    ffmpeg_install_command()
                );
                return;
            }
            let mock = mock_blender_bin();
            if !mock.exists() {
                eprintln!(
                    "SKIP: rn-mock-blender binary is not built at {}",
                    mock.display()
                );
                return;
            }
            let temp = tempfile::tempdir().unwrap();
            let out_dir = temp.path().join("renders");
            let blend = temp.path().join("scene.blend");
            std::fs::create_dir_all(&out_dir).unwrap();
            std::fs::write(&blend, b"BLENDER_v402").unwrap();
            let app_dir = temp.path().join("app");

            let job: Job = serde_json::from_value(serde_json::json!({
                "id": "job-stitch",
                "blendPath": blend.to_string_lossy(),
                "name": "scene.blend",
                "status": "pending",
                "range": {"start": 1, "end": 2, "step": 1},
                "outputDir": out_dir.to_string_lossy(),
                "outputPattern": "frame_####.png",
                "createdAt": 0,
                "stitchToMp4": true
            }))
            .expect("blender job fixture");
            assert!(job.stitch_to_mp4);

            let (engine, handle) = QueueEngine::new(QueueEngineOptions {
                app_data_dir: app_dir.clone(),
                runtime_dir: temp.path().join("runtime"),
                logs_dir: temp.path().join("logs"),
                runner_script: runner_script(),
                blender_executable: vec![mock.to_string_lossy().to_string()],
            });
            let _keep = engine;
            handle
                .update_state(QueueState {
                    version: 1,
                    jobs: vec![job],
                    settings: QueueSettings::default(),
                })
                .await
                .unwrap();
            handle.start().await.unwrap();

            let deadline = tokio::time::Instant::now() + tokio::time::Duration::from_secs(90);
            loop {
                let st = handle.get_state().await.unwrap();
                let status = st.jobs[0].status;
                if matches!(
                    status,
                    JobStatus::Done | JobStatus::Failed | JobStatus::Canceled
                ) {
                    assert_eq!(status, JobStatus::Done);
                    break;
                }
                assert!(
                    tokio::time::Instant::now() < deadline,
                    "render + stitch did not finish in time (status {:?})",
                    status
                );
                tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
            }
            let mp4 = out_dir.join("scene.mp4");
            assert!(
                mp4.exists(),
                "stitched video must exist at {}",
                mp4.display()
            );
            let (frames, fps, _) = ffprobe_video(&mp4);
            assert_eq!(frames, 2, "stitched frames");
            assert!((fps - 24.0).abs() < 0.05, "stitched fps {fps}");
        });
}

#[test]
fn converter_cancel_token_kills_ffmpeg_and_removes_output() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if !ffmpeg_available() {
        eprintln!(
            "SKIP: ffmpeg missing; install with: {}",
            ffmpeg_install_command()
        );
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("seq");
    write_ppm_frames(&input, 48, 160, 120);
    let out = temp.path().join("cancel.webm");
    let mut cfg = base_config(&input, ConvertPreset::WebM, out.clone());
    cfg.frame_count = 48;
    let token = CancelToken::new();
    let cancel_from_progress = token.clone();
    let mut cancelled_on_first_progress = false;
    let outcome = run_convert(&cfg, &token, |_p| {
        if !cancelled_on_first_progress {
            cancelled_on_first_progress = true;
            cancel_from_progress.cancel();
        }
    })
    .expect("cancel is an outcome, not an error");
    assert!(
        cancelled_on_first_progress,
        "progress must fire before cancel"
    );
    assert_eq!(outcome.status, ConvertOutcomeStatus::Canceled);
    assert!(
        !out.exists(),
        "a canceled conversion must not leave a half-written output"
    );
}
