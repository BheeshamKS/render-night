// Render Night - F3-5: History works and survives a restart
// SPDX-License-Identifier: GPL-3.0-or-later

use rn_app::state::AppState;
use rn_core::history::HistoryStore;
use rn_core::queue::QueueEvent;
use rn_core::schemas::history::{HistoryEntry, HistoryResult};
use std::path::PathBuf;

fn entry(id: &str, result: HistoryResult) -> HistoryEntry {
    HistoryEntry {
        id: id.to_string(),
        job_id: format!("job-{id}"),
        file_path: "/tmp/eevee.blend".to_string(),
        file_name: "eevee.blend".to_string(),
        project: Some("eevee".to_string()),
        scene: "Scene".to_string(),
        camera: "Camera".to_string(),
        frame_count: 3,
        total_time_seconds: 1.5,
        average_frame_time_seconds: 0.5,
        engine: "BLENDER_EEVEE".to_string(),
        device: "GPU".to_string(),
        result,
        failed_frames: Vec::new(),
        output_path: "/tmp/out".to_string(),
        timestamp: 1,
    }
}

#[test]
fn a_finished_job_reaches_the_history_view() {
    let temp = tempfile::tempdir().unwrap();
    let mut state = AppState::new().with_app_data_dir(temp.path().to_path_buf());
    assert!(state.history_entries.is_empty());

    // What the queue engine sends when a job ends, including a failed one.
    state.handle_queue_event(QueueEvent::JobHistory(Box::new(entry(
        "failed-1",
        HistoryResult::Failed,
    ))));

    assert_eq!(state.history_entries.len(), 1);
    assert_eq!(state.history_entries[0].id, "failed-1");
    assert_eq!(state.history_entries[0].result, HistoryResult::Failed);
}

#[test]
fn history_survives_a_restart_and_lists_newest_first() {
    let temp = tempfile::tempdir().unwrap();
    {
        // The queue engine writes each finished job to the store.
        let store = HistoryStore::new(temp.path());
        store
            .append_entry(&entry("old", HistoryResult::Completed))
            .unwrap();
        store
            .append_entry(&entry("new", HistoryResult::Failed))
            .unwrap();
    }

    let state = AppState::new().with_app_data_dir(temp.path().to_path_buf());
    let ids: Vec<&str> = state
        .history_entries
        .iter()
        .map(|e| e.id.as_str())
        .collect();
    assert_eq!(ids, vec!["new", "old"], "newest first after a restart");
}

#[test]
fn clearing_history_empties_the_store_too() {
    let temp = tempfile::tempdir().unwrap();
    let mut state = AppState::new().with_app_data_dir(temp.path().to_path_buf());
    state.handle_queue_event(QueueEvent::JobHistory(Box::new(entry(
        "clear-me",
        HistoryResult::Completed,
    ))));

    state.clear_history();
    assert!(state.history_entries.is_empty());

    let reloaded = AppState::new().with_app_data_dir(temp.path().to_path_buf());
    assert!(reloaded.history_entries.is_empty());
    assert!(HistoryStore::new(temp.path())
        .get_entries()
        .unwrap()
        .is_empty());
    let _ = PathBuf::from("/tmp");
}

#[test]
fn a_job_that_produced_nothing_is_marked_failed_not_done() {
    let temp = tempfile::tempdir().unwrap();
    let mut state = AppState::new().with_app_data_dir(temp.path().to_path_buf());
    state.add_blend_files(vec![PathBuf::from("/tmp/eevee.blend")]);
    let job_id = state.queue_state.jobs[0].id.clone();

    state.handle_queue_event(QueueEvent::JobDone {
        job_id,
        status: HistoryResult::Failed,
        completed_frames: 0,
        failed_frames: 1,
    });

    let job = &state.queue_state.jobs[0];
    assert_eq!(job.status, rn_core::schemas::queue_state::JobStatus::Failed);
    assert_eq!(
        job.progress, 0.0,
        "the row says Failed (no frames produced)"
    );
}
