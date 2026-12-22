// Render Night - Supervisor Integration Tests
// SPDX-License-Identifier: GPL-3.0-or-later

use rn_core::render::{RunnerSupervisor, SupervisorEvent, SupervisorJobConfig};
use rn_core::schemas::history::HistoryResult;
use rn_core::schemas::override_schema::{CrashPolicy, DevicePreferences};
use std::collections::HashMap;
use std::path::PathBuf;
use tempfile::tempdir;
use tokio::sync::mpsc;

fn mock_blender_bin() -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop(); // crates/
    path.pop(); // root/
    path.push("target");
    path.push("debug");
    path.push(format!("rn-mock-blender{}", std::env::consts::EXE_SUFFIX));
    path
}

fn python_runner_script() -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop(); // crates/
    path.pop(); // root/
    path.push("resources");
    path.push("python");
    path.push("render_runner.py");
    path
}

#[tokio::test]
async fn test_supervisor_normal_render_mock_blender() {
    let mock_bin = mock_blender_bin();
    assert!(mock_bin.exists(), "mock blender binary must exist");

    let temp = tempdir().expect("tempdir");
    let out_dir = temp.path().join("output");
    let runtime_dir = temp.path().join("runtime");
    let logs_dir = temp.path().join("logs");
    let blend_path = temp.path().join("test.blend");
    std::fs::write(&blend_path, b"BLENDER_v402").unwrap();

    let config = SupervisorJobConfig {
        job_id: "job-normal-1".to_string(),
        blend_path,
        executable: vec![mock_bin.to_string_lossy().to_string()],
        runner_script: python_runner_script(),
        scene: Some("Scene".to_string()),
        camera: Some("Camera".to_string()),
        view_layers: None,
        overrides: HashMap::new(),
        frames: vec![1, 2, 3],
        output_pattern: "frame_####.png".to_string(),
        output_dir: out_dir.clone(),
        device_preferences: Some(DevicePreferences {
            enable_gpu: true,
            device_type: Some("CUDA".to_string()),
            selected_devices: None,
        }),
        threads: Some(4),
        priority: None,
        isolated_mode: false,
        auto_exec: false,
        is_video: false,
        crash_policy: None,
        render_missing_only: false,
        pre_render_hook: None,
        path_remaps: None,
        make_paths_absolute: None,
        runtime_dir,
        logs_dir,
    };

    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let (supervisor, _handle) = RunnerSupervisor::new(config, event_tx);

    let supervisor_task = tokio::spawn(async move { supervisor.run().await });

    let mut events = Vec::new();
    while let Some(ev) = event_rx.recv().await {
        events.push(ev);
    }

    let status = supervisor_task.await.unwrap().expect("run should succeed");
    assert_eq!(status, HistoryResult::Completed);

    // Verify frames 1, 2, 3 output files were created by mock blender
    assert!(out_dir.join("frame_0001.png").exists());
    assert!(out_dir.join("frame_0002.png").exists());
    assert!(out_dir.join("frame_0003.png").exists());

    // Verify events received
    let frame_dones: Vec<i32> = events
        .iter()
        .filter_map(|ev| match ev {
            SupervisorEvent::FrameDone { frame, .. } => Some(*frame),
            _ => None,
        })
        .collect();
    assert_eq!(frame_dones, vec![1, 2, 3]);

    let job_done_opt = events.iter().find_map(|ev| match ev {
        SupervisorEvent::JobDone {
            status,
            completed_frames,
            failed_frames,
            ..
        } => Some((*status, *completed_frames, failed_frames.len())),
        _ => None,
    });
    assert_eq!(job_done_opt, Some((HistoryResult::Completed, 3, 0)));
}

#[tokio::test]
async fn test_supervisor_crash_114_gpu_recovery_to_cpu() {
    let mock_bin = mock_blender_bin();
    let temp = tempdir().expect("tempdir");
    let out_dir = temp.path().join("output");
    let runtime_dir = temp.path().join("runtime");
    let logs_dir = temp.path().join("logs");
    let blend_path = temp.path().join("crash_test.blend");
    std::fs::write(&blend_path, b"BLENDER_v402").unwrap();

    let config = SupervisorJobConfig {
        job_id: "job-crash-1".to_string(),
        blend_path,
        // Trigger Scenario 2: gpu_oom (crashes frame 114 on GPU, succeeds on CPU fallback)
        executable: vec![
            mock_bin.to_string_lossy().to_string(),
            "--mock-scenario".to_string(),
            "gpu_oom".to_string(),
        ],
        runner_script: python_runner_script(),
        scene: Some("Scene".to_string()),
        camera: Some("Camera".to_string()),
        view_layers: None,
        overrides: HashMap::new(),
        frames: vec![114],
        output_pattern: "frame_####.png".to_string(),
        output_dir: out_dir.clone(),
        device_preferences: Some(DevicePreferences {
            enable_gpu: true,
            device_type: Some("CUDA".to_string()),
            selected_devices: None,
        }),
        threads: None,
        priority: None,
        isolated_mode: false,
        auto_exec: false,
        is_video: false,
        crash_policy: Some(CrashPolicy {
            max_retries: 1,
            fallback_to_cpu: true,
            skip_on_failure: true,
            max_consecutive_crashes: 3,
        }),
        render_missing_only: false,
        pre_render_hook: None,
        path_remaps: None,
        make_paths_absolute: None,
        runtime_dir,
        logs_dir,
    };

    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let (supervisor, _handle) = RunnerSupervisor::new(config, event_tx);

    let supervisor_task = tokio::spawn(async move { supervisor.run().await });

    let mut events = Vec::new();
    while let Some(ev) = event_rx.recv().await {
        if let SupervisorEvent::Log { line, .. } = &ev {
            println!("LOG: {}", line);
        }
        events.push(ev);
    }

    let status = supervisor_task.await.unwrap().expect("run should complete");
    assert_eq!(status, HistoryResult::Completed);

    // Verify recovery messages were emitted
    let recovery_logs: Vec<String> = events
        .iter()
        .filter_map(|ev| match ev {
            SupervisorEvent::Log { line, .. }
                if line.contains("[Recovery]") || line.contains("[Crash]") =>
            {
                Some(line.clone())
            }
            _ => None,
        })
        .collect();

    assert!(recovery_logs.iter().any(|l| l.contains("Blender crashed")));
    assert!(recovery_logs
        .iter()
        .any(|l| l.contains("Retrying frame 114")));
    assert!(recovery_logs
        .iter()
        .any(|l| l.contains("Falling back to CPU")));
    assert!(out_dir.join("frame_0114.png").exists());
}

#[tokio::test]
async fn test_supervisor_stop_cancellation() {
    let mock_bin = mock_blender_bin();
    let temp = tempdir().expect("tempdir");
    let out_dir = temp.path().join("output");
    let runtime_dir = temp.path().join("runtime");
    let logs_dir = temp.path().join("logs");
    let blend_path = temp.path().join("slow_test.blend");
    std::fs::write(&blend_path, b"BLENDER_v402").unwrap();

    let config = SupervisorJobConfig {
        job_id: "job-stop-1".to_string(),
        blend_path,
        // Scenario slow_control: slow frames (allows stopping)
        executable: vec![
            mock_bin.to_string_lossy().to_string(),
            "--mock-scenario".to_string(),
            "slow_control".to_string(),
        ],
        runner_script: python_runner_script(),
        scene: Some("Scene".to_string()),
        camera: Some("Camera".to_string()),
        view_layers: None,
        overrides: HashMap::new(),
        frames: vec![1, 2, 3, 4, 5],
        output_pattern: "frame_####.png".to_string(),
        output_dir: out_dir.clone(),
        device_preferences: None,
        threads: None,
        priority: None,
        isolated_mode: false,
        auto_exec: false,
        is_video: false,
        crash_policy: None,
        render_missing_only: false,
        pre_render_hook: None,
        path_remaps: None,
        make_paths_absolute: None,
        runtime_dir,
        logs_dir,
    };

    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let (supervisor, handle) = RunnerSupervisor::new(config, event_tx);

    let supervisor_task = tokio::spawn(async move { supervisor.run().await });

    // Wait until we see frame 1 start, then issue stop
    while let Some(ev) = event_rx.recv().await {
        if matches!(ev, SupervisorEvent::FrameStart { frame: 1, .. }) {
            handle.stop();
            break;
        }
    }

    // Drain remaining events
    while event_rx.recv().await.is_some() {}

    let status = supervisor_task.await.unwrap().expect("run should return");
    assert_eq!(status, HistoryResult::Canceled);
}

/// Regression: invalid UTF-8 on stdout used to stop the reader, so every later
/// frame event was lost and a finished render was reported as a crash.
#[tokio::test]
async fn test_supervisor_non_utf8_stdout_still_completes() {
    let mock_bin = mock_blender_bin();
    let temp = tempdir().expect("tempdir");
    let out_dir = temp.path().join("output");
    let blend_path = temp.path().join("test.blend");
    std::fs::write(&blend_path, b"BLENDER_v402").unwrap();

    let config = SupervisorJobConfig {
        job_id: "job-non-utf8".to_string(),
        blend_path,
        executable: vec![
            mock_bin.to_string_lossy().to_string(),
            "--mock-scenario".to_string(),
            "non_utf8".to_string(),
        ],
        runner_script: python_runner_script(),
        scene: Some("Scene".to_string()),
        camera: Some("Camera".to_string()),
        view_layers: None,
        overrides: HashMap::new(),
        frames: vec![1, 2, 3],
        output_pattern: "frame_####.png".to_string(),
        output_dir: out_dir.clone(),
        device_preferences: None,
        threads: None,
        priority: None,
        isolated_mode: false,
        auto_exec: false,
        is_video: false,
        crash_policy: None,
        render_missing_only: false,
        pre_render_hook: None,
        path_remaps: None,
        make_paths_absolute: None,
        runtime_dir: temp.path().join("runtime"),
        logs_dir: temp.path().join("logs"),
    };

    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let (supervisor, _handle) = RunnerSupervisor::new(config, event_tx);
    let supervisor_task = tokio::spawn(async move { supervisor.run().await });
    let mut frames = Vec::new();
    while let Some(ev) = event_rx.recv().await {
        if let SupervisorEvent::FrameDone { frame, .. } = ev {
            frames.push(frame);
        }
    }

    let status = supervisor_task.await.unwrap().expect("run should succeed");
    assert_eq!(status, HistoryResult::Completed);
    assert_eq!(frames, vec![1, 2, 3]);
    for f in 1..=3 {
        assert!(
            out_dir.join(format!("frame_{f:04}.png")).exists(),
            "frame {f} must exist"
        );
    }
}

/// Regression: a large stdout flood must not cost frame events. The supervisor
/// reads every line, so all three frames still complete and get reported.
#[tokio::test]
async fn test_supervisor_huge_stdout_still_reports_every_frame() {
    let mock_bin = mock_blender_bin();
    let temp = tempdir().expect("tempdir");
    let out_dir = temp.path().join("output");
    let blend_path = temp.path().join("test.blend");
    std::fs::write(&blend_path, b"BLENDER_v402").unwrap();

    let config = SupervisorJobConfig {
        job_id: "job-huge-stdout".to_string(),
        blend_path,
        executable: vec![
            mock_bin.to_string_lossy().to_string(),
            "--mock-scenario".to_string(),
            "huge_stdout".to_string(),
        ],
        runner_script: python_runner_script(),
        scene: Some("Scene".to_string()),
        camera: Some("Camera".to_string()),
        view_layers: None,
        overrides: HashMap::new(),
        frames: vec![1, 2, 3],
        output_pattern: "frame_####.png".to_string(),
        output_dir: out_dir.clone(),
        device_preferences: None,
        threads: None,
        priority: None,
        isolated_mode: false,
        auto_exec: false,
        is_video: false,
        crash_policy: None,
        render_missing_only: false,
        pre_render_hook: None,
        path_remaps: None,
        make_paths_absolute: None,
        runtime_dir: temp.path().join("runtime"),
        logs_dir: temp.path().join("logs"),
    };

    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let (supervisor, _handle) = RunnerSupervisor::new(config, event_tx);
    let supervisor_task = tokio::spawn(async move { supervisor.run().await });
    let mut frames = Vec::new();
    while let Some(ev) = event_rx.recv().await {
        if let SupervisorEvent::FrameDone { frame, .. } = ev {
            frames.push(frame);
        }
    }

    let status = supervisor_task.await.unwrap().expect("run should succeed");
    assert_eq!(status, HistoryResult::Completed);
    assert_eq!(frames, vec![1, 2, 3]);
}

fn config_with_pattern(
    temp: &tempfile::TempDir,
    blend_name: &str,
    pattern: &str,
) -> SupervisorJobConfig {
    let blend_path = temp.path().join(blend_name);
    std::fs::write(&blend_path, b"BLENDER_v503").unwrap();
    SupervisorJobConfig {
        job_id: "job-pattern".to_string(),
        blend_path,
        executable: vec![mock_blender_bin().to_string_lossy().to_string()],
        runner_script: python_runner_script(),
        scene: Some("Scene".to_string()),
        camera: Some("Camera".to_string()),
        view_layers: None,
        overrides: HashMap::new(),
        frames: vec![1, 2, 3],
        output_pattern: pattern.to_string(),
        output_dir: temp.path().join("out"),
        device_preferences: None,
        threads: Some(2),
        priority: None,
        isolated_mode: false,
        auto_exec: false,
        is_video: false,
        crash_policy: None,
        render_missing_only: false,
        pre_render_hook: None,
        path_remaps: None,
        make_paths_absolute: None,
        runtime_dir: temp.path().join("runtime"),
        logs_dir: temp.path().join("logs"),
    }
}

#[tokio::test]
async fn test_supervisor_expands_tokens_before_blender() {
    let temp = tempdir().unwrap();
    let config = config_with_pattern(
        &temp,
        "my_project.blend",
        "{project}_{scene}_{camera}_####.png",
    );
    let out_dir = config.output_dir.clone();

    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let (supervisor, _handle) = RunnerSupervisor::new(config, event_tx);
    let task = tokio::spawn(async move { supervisor.run().await });
    while event_rx.recv().await.is_some() {}

    let status = task.await.unwrap().expect("run should succeed");
    assert_eq!(status, HistoryResult::Completed);
    // The default pattern produced real files with the expected names.
    assert!(out_dir.join("my_project_Scene_Camera_0001.png").exists());
    assert!(out_dir.join("my_project_Scene_Camera_0003.png").exists());
}

#[tokio::test]
async fn test_supervisor_rejects_unknown_token_before_blender() {
    let temp = tempdir().unwrap();
    let config = config_with_pattern(&temp, "shot.blend", "{scene}_{oops}_####.png");
    let out_dir = config.output_dir.clone();

    let (event_tx, _event_rx) = mpsc::unbounded_channel();
    let (supervisor, _handle) = RunnerSupervisor::new(config, event_tx);
    let err = supervisor.run().await.unwrap_err();
    assert!(err.contains("{oops}"), "error names the token: {err}");
    assert!(!out_dir.exists() || std::fs::read_dir(&out_dir).unwrap().next().is_none());
}

#[tokio::test]
async fn test_supervisor_frame_error_is_not_a_crash() {
    let temp = tempdir().unwrap();
    // The mock picks the frame_error scenario from the file name.
    let config = config_with_pattern(&temp, "frame_error.blend", "frame_####.png");

    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let (supervisor, _handle) = RunnerSupervisor::new(config, event_tx);
    let task = tokio::spawn(async move { supervisor.run().await });

    let mut logs = Vec::new();
    let mut failed = Vec::new();
    while let Some(ev) = event_rx.recv().await {
        match ev {
            SupervisorEvent::Log { line, .. } => logs.push(line),
            SupervisorEvent::FrameFailed { error, .. } => failed.push(error),
            _ => {}
        }
    }

    let status = task.await.unwrap().expect("run returns a status");
    assert_eq!(status, HistoryResult::Failed);
    assert_eq!(failed.len(), 3, "every frame is reported as failed");
    assert!(
        logs.iter().any(|l| l.contains("[Frame error]")),
        "the cause is a frame error: {logs:?}"
    );
    assert!(
        !logs
            .iter()
            .any(|l| l.contains("crashed") || l.contains("[Recovery]")),
        "no crash label and no retry for a deterministic error: {logs:?}"
    );
    assert!(failed.iter().all(|e| !e.contains("crashed")));
}
