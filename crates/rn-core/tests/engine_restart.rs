// Render Night - engine restart regression test
// SPDX-License-Identifier: GPL-3.0-or-later
//
// A finished queue must start again when a new pending job is added. Before
// this test, the second Start was accepted by the app but the engine ignored
// it, so the queue stayed Idle until the app was restarted.

use rn_core::queue::engine::{QueueEngine, QueueEngineOptions, QueueEvent};
use rn_core::schemas::queue_state::{Job, JobStatus, QueueSettings, QueueState};
use std::path::PathBuf;
use tempfile::tempdir;

fn mock_blender_bin() -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop();
    path.pop();
    path.push("target");
    path.push("debug");
    path.push(format!("rn-mock-blender{}", std::env::consts::EXE_SUFFIX));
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

fn job(id: &str, blend: PathBuf, out_dir: PathBuf) -> Job {
    serde_json::from_value(serde_json::json!({
        "id": id,
        "blendPath": blend.to_string_lossy(),
        "name": format!("{id}.blend"),
        "status": "pending",
        "range": {"start": 1, "end": 2, "step": 1},
        "outputDir": out_dir.to_string_lossy(),
        "outputPattern": "frame_####.png",
        "createdAt": 0
    }))
    .expect("job fixture must parse")
}

#[tokio::test]
async fn test_engine_restarts_after_previous_queue_completed() {
    let mock = mock_blender_bin();
    assert!(mock.exists(), "mock Blender must be built first");
    let temp = tempdir().unwrap();
    let runtime = temp.path().join("runtime");
    let logs = temp.path().join("logs");
    let out = temp.path().join("out");
    let blend = temp.path().join("scene.blend");
    std::fs::write(&blend, b"BLENDER_v402").unwrap();

    let (engine, handle) = QueueEngine::new(QueueEngineOptions {
        app_data_dir: temp.path().join("app"),
        runtime_dir: runtime,
        logs_dir: logs,
        runner_script: runner_script(),
        blender_executable: vec![mock.to_string_lossy().to_string()],
    });
    let _keep = engine;

    let mut state = QueueState {
        jobs: vec![job("job-1", blend.clone(), out.clone())],
        settings: QueueSettings::default(),
        ..Default::default()
    };
    let mut events = handle.subscribe();
    handle.update_state(state.clone()).await.unwrap();
    handle.start().await.unwrap();

    // Drain until the first run finishes.
    let deadline = tokio::time::Instant::now() + tokio::time::Duration::from_secs(60);
    loop {
        let st = handle.get_state().await.unwrap();
        if st.jobs[0].status == JobStatus::Done {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "first job never finished"
        );
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
    }
    // No settling delay: this is the race. The user sees the first job finish
    // and adds another while the runner is still winding down.

    // Add a second pending job and start again, as the GUI does.
    state.jobs.push(job("job-2", blend, out));
    state.jobs[0].status = JobStatus::Done;
    handle.update_state(state).await.unwrap();
    handle.start().await.unwrap();

    let deadline = tokio::time::Instant::now() + tokio::time::Duration::from_secs(60);
    loop {
        if let Ok(QueueEvent::JobStart { job_id, .. }) = events.recv().await {
            if job_id == "job-2" {
                return;
            }
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the second Start was ignored: the engine never started job-2"
        );
    }
}
