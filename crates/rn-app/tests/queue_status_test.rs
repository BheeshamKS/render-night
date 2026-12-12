// Render Night - F3: the user's pause wins over a stale engine event
// SPDX-License-Identifier: GPL-3.0-or-later

use rn_app::state::AppState;
use rn_core::queue::{QueueEvent, QueueStatus};

#[test]
fn a_stale_running_event_does_not_undo_a_pause() {
    let temp = tempfile::tempdir().unwrap();
    let mut state = AppState::new().with_app_data_dir(temp.path().to_path_buf());
    state.queue_status = QueueStatus::Paused;

    // The engine can deliver its "Running" after the pause click on a loaded
    // machine. That must not flip the toolbar back to Pause.
    state.handle_queue_event(QueueEvent::StateChanged {
        state: QueueStatus::Running,
        active_job_id: None,
    });

    assert_eq!(state.queue_status, QueueStatus::Paused);
}

#[test]
fn a_real_idle_event_still_ends_the_queue() {
    let temp = tempfile::tempdir().unwrap();
    let mut state = AppState::new().with_app_data_dir(temp.path().to_path_buf());
    state.queue_status = QueueStatus::Paused;

    state.handle_queue_event(QueueEvent::StateChanged {
        state: QueueStatus::Idle,
        active_job_id: None,
    });

    assert_eq!(state.queue_status, QueueStatus::Idle);
}
