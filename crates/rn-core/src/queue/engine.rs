// Render Night - Queue Engine Actor
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc, oneshot, Mutex};

use crate::convert::{run_convert, CancelToken, ConvertOutcomeStatus, ConvertProgress};
use crate::history::HistoryStore;
use crate::persistence::{QueuePersistence, SessionLockData, SessionLockManager};
use crate::ranges::{resolve_frame_range, FrameRangeConfig, FrameRangeMode};
use crate::render::{RunnerSupervisor, SupervisorEvent, SupervisorHandle, SupervisorJobConfig};
use crate::schemas::convert::{ConvertJobConfig, ConvertPreset};
use crate::schemas::history::{HistoryEntry, HistoryResult};
use crate::schemas::queue_state::{Job, JobKind, JobStatus, QueueState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueStatus {
    Idle,
    Running,
    Paused,
    Stopping,
}

#[derive(Debug, Clone)]
pub enum QueueEvent {
    StateChanged {
        state: QueueStatus,
        active_job_id: Option<String>,
    },
    JobStart {
        job_id: String,
        total_frames: usize,
        frames: Vec<i32>,
    },
    JobProgress {
        job_id: String,
        frame: Option<i32>,
        sample_current: Option<i32>,
        sample_total: Option<i32>,
        progress: f64,
        eta_seconds: Option<u64>,
    },
    /// One frame finished and was saved at `saved_path`. The UI decodes that
    /// file off-thread for the preview dock.
    FrameDone {
        job_id: String,
        frame: i32,
        saved_path: Option<String>,
        eta_seconds: Option<u64>,
    },
    JobDone {
        job_id: String,
        status: HistoryResult,
        completed_frames: usize,
        failed_frames: usize,
    },
    JobHistory(Box<HistoryEntry>),
    LogLine {
        job_id: String,
        stream: String,
        line: String,
        is_error: bool,
    },
}

#[derive(Debug)]
pub enum QueueCommand {
    Start,
    Pause,
    Resume,
    Stop,
    GetState(oneshot::Sender<QueueState>),
    UpdateState(Box<QueueState>),
}

pub struct QueueEngineOptions {
    pub app_data_dir: PathBuf,
    pub runtime_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub runner_script: PathBuf,
    pub blender_executable: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct QueueEngineHandle {
    cmd_tx: mpsc::Sender<QueueCommand>,
    event_rx_factory: broadcast::Sender<QueueEvent>,
}

impl QueueEngineHandle {
    pub async fn start(&self) -> Result<(), String> {
        self.cmd_tx
            .send(QueueCommand::Start)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn pause(&self) -> Result<(), String> {
        self.cmd_tx
            .send(QueueCommand::Pause)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn resume(&self) -> Result<(), String> {
        self.cmd_tx
            .send(QueueCommand::Resume)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn stop(&self) -> Result<(), String> {
        self.cmd_tx
            .send(QueueCommand::Stop)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn get_state(&self) -> Result<QueueState, String> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(QueueCommand::GetState(tx))
            .await
            .map_err(|e| e.to_string())?;
        rx.await.map_err(|e| e.to_string())
    }

    pub async fn update_state(&self, state: QueueState) -> Result<(), String> {
        self.cmd_tx
            .send(QueueCommand::UpdateState(Box::new(state)))
            .await
            .map_err(|e| e.to_string())
    }

    pub fn subscribe(&self) -> broadcast::Receiver<QueueEvent> {
        self.event_rx_factory.subscribe()
    }
}

pub struct QueueEngine {
    options: QueueEngineOptions,
    persistence: QueuePersistence,
    session_lock: SessionLockManager,
    history_store: HistoryStore,
    state: Arc<Mutex<QueueState>>,
    status: Arc<Mutex<QueueStatus>>,
    active_job_id: Arc<Mutex<Option<String>>>,
    active_supervisor: Arc<Mutex<Option<SupervisorHandle>>>,
    /// Cancel token of the running ffmpeg child (converter job or stitch step).
    active_convert_cancel: Arc<Mutex<Option<CancelToken>>>,
    event_tx: broadcast::Sender<QueueEvent>,
    stop_flag: Arc<AtomicBool>,
    pause_flag: Arc<AtomicBool>,
    /// A queue runner task is alive (it may still be winding down).
    runner_alive: Arc<AtomicBool>,
    /// A Start arrived while a runner was winding down; start again after it ends.
    start_requested: Arc<AtomicBool>,
}

impl QueueEngine {
    pub fn new(options: QueueEngineOptions) -> (Self, QueueEngineHandle) {
        let persistence = QueuePersistence::new(&options.app_data_dir);
        let session_lock = SessionLockManager::new(&options.app_data_dir);
        let history_store = HistoryStore::new(&options.app_data_dir);
        let loaded_state = persistence.load_state().unwrap_or_default();

        let (event_tx, _) = broadcast::channel(500);
        let (cmd_tx, mut cmd_rx) = mpsc::channel::<QueueCommand>(32);

        let state = Arc::new(Mutex::new(loaded_state));
        let status = Arc::new(Mutex::new(QueueStatus::Idle));
        let active_job_id = Arc::new(Mutex::new(None));
        let active_supervisor = Arc::new(Mutex::new(None));
        let active_convert_cancel = Arc::new(Mutex::new(None));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let pause_flag = Arc::new(AtomicBool::new(false));
        let runner_alive = Arc::new(AtomicBool::new(false));
        let start_requested = Arc::new(AtomicBool::new(false));

        let handle = QueueEngineHandle {
            cmd_tx,
            event_rx_factory: event_tx.clone(),
        };

        let engine = Self {
            options,
            persistence,
            session_lock,
            history_store,
            state: state.clone(),
            status: status.clone(),
            active_job_id: active_job_id.clone(),
            active_supervisor: active_supervisor.clone(),
            active_convert_cancel: active_convert_cancel.clone(),
            event_tx: event_tx.clone(),
            stop_flag: stop_flag.clone(),
            pause_flag: pause_flag.clone(),
            runner_alive: runner_alive.clone(),
            start_requested: start_requested.clone(),
        };

        // Actor command loop
        let engine_runner = engine.clone();
        tokio::spawn(async move {
            while let Some(cmd) = cmd_rx.recv().await {
                match cmd {
                    QueueCommand::Start => {
                        // Start is accepted whenever no runner is alive. Checking
                        // only the status lost a Start that arrived while the
                        // previous run was still winding down: the app showed
                        // Idle, so the user's click was swallowed and the queue
                        // could not be started again without a restart.
                        if !engine_runner.runner_alive.load(Ordering::SeqCst) {
                            engine_runner.spawn_queue_runner();
                        } else if *engine_runner.status.lock().await == QueueStatus::Idle {
                            // Runner alive but already Idle: it is in its tail.
                            engine_runner.start_requested.store(true, Ordering::SeqCst);
                        }
                    }
                    QueueCommand::Pause => {
                        engine_runner.pause_flag.store(true, Ordering::SeqCst);
                        if let Some(ref handle) = *engine_runner.active_supervisor.lock().await {
                            handle.pause();
                        }
                        *engine_runner.status.lock().await = QueueStatus::Paused;
                        let active = engine_runner.active_job_id.lock().await.clone();
                        let _ = engine_runner.event_tx.send(QueueEvent::StateChanged {
                            state: QueueStatus::Paused,
                            active_job_id: active,
                        });
                    }
                    QueueCommand::Resume => {
                        engine_runner.pause_flag.store(false, Ordering::SeqCst);
                        if let Some(ref handle) = *engine_runner.active_supervisor.lock().await {
                            handle.resume();
                        }
                        *engine_runner.status.lock().await = QueueStatus::Running;
                        let active = engine_runner.active_job_id.lock().await.clone();
                        let _ = engine_runner.event_tx.send(QueueEvent::StateChanged {
                            state: QueueStatus::Running,
                            active_job_id: active,
                        });
                    }
                    QueueCommand::Stop => {
                        engine_runner.stop_flag.store(true, Ordering::SeqCst);
                        if let Some(ref handle) = *engine_runner.active_supervisor.lock().await {
                            handle.stop();
                        }
                        // Stop a running ffmpeg child too (converter / stitch).
                        if let Some(token) =
                            engine_runner.active_convert_cancel.lock().await.clone()
                        {
                            token.cancel();
                        }
                        // Only a live queue task reports Idle once it drains.
                        // With nothing running there is no such task, and
                        // Stopping would stick forever.
                        let cur = *engine_runner.status.lock().await;
                        let next = if matches!(
                            cur,
                            QueueStatus::Running | QueueStatus::Paused | QueueStatus::Stopping
                        ) {
                            QueueStatus::Stopping
                        } else {
                            QueueStatus::Idle
                        };
                        *engine_runner.status.lock().await = next;
                        let active = engine_runner.active_job_id.lock().await.clone();
                        let _ = engine_runner.event_tx.send(QueueEvent::StateChanged {
                            state: next,
                            active_job_id: active,
                        });
                    }
                    QueueCommand::GetState(responder) => {
                        let s = engine_runner.state.lock().await.clone();
                        let _ = responder.send(s);
                    }
                    QueueCommand::UpdateState(new_state) => {
                        *engine_runner.state.lock().await = *new_state.clone();
                        let _ = engine_runner.persistence.save_state(&new_state);
                    }
                }
            }
        });

        (engine, handle)
    }

    /// Check if previous session crashed uncleanly
    pub fn check_unclean_shutdown(&self) -> (bool, Option<SessionLockData>) {
        self.session_lock.check_unclean_shutdown()
    }

    fn spawn_queue_runner(&self) {
        self.runner_alive.store(true, Ordering::SeqCst);
        let runner = self.clone();
        tokio::spawn(async move {
            runner.run_queue().await;
        });
    }

    async fn run_queue(&self) {
        self.stop_flag.store(false, Ordering::SeqCst);
        self.pause_flag.store(false, Ordering::SeqCst);
        *self.status.lock().await = QueueStatus::Running;

        // A job left Active by a killed process (kill -9, power loss) is
        // resumed from the first missing frame: put it back to Pending. Grade
        // jobs skip output files that already exist.
        {
            let mut state_guard = self.state.lock().await;
            let mut changed = false;
            for j in &mut state_guard.jobs {
                if j.status == JobStatus::Active {
                    j.status = JobStatus::Pending;
                    changed = true;
                }
            }
            if changed {
                let _ = self.persistence.save_state(&state_guard);
            }
        }

        let _ = self.session_lock.acquire_lock(vec![], None, None);

        let _ = self.event_tx.send(QueueEvent::StateChanged {
            state: QueueStatus::Running,
            active_job_id: None,
        });

        loop {
            if self.stop_flag.load(Ordering::SeqCst) {
                break;
            }

            // Find next pending job
            let next_job_opt = {
                let mut state_guard = self.state.lock().await;
                let job_idx = state_guard
                    .jobs
                    .iter()
                    .position(|j| j.status == JobStatus::Pending);

                if let Some(idx) = job_idx {
                    state_guard.jobs[idx].status = JobStatus::Active;
                    state_guard.jobs[idx].started_at =
                        Some(chrono::Utc::now().timestamp_millis() as u64);
                    let job_clone = state_guard.jobs[idx].clone();
                    let _ = self.persistence.save_state(&state_guard);
                    Some(job_clone)
                } else {
                    None
                }
            };

            let Some(job) = next_job_opt else {
                break; // No more pending jobs!
            };

            *self.active_job_id.lock().await = Some(job.id.clone());
            let _ = self
                .session_lock
                .update_worker_pids(vec![], Some(job.id.clone()));

            let _ = self.event_tx.send(QueueEvent::StateChanged {
                state: QueueStatus::Running,
                active_job_id: Some(job.id.clone()),
            });

            // Execute the job via RunnerSupervisor
            self.execute_job(&job).await;

            *self.active_job_id.lock().await = None;
        }

        self.session_lock.release_lock();
        *self.status.lock().await = QueueStatus::Idle;
        *self.active_job_id.lock().await = None;

        let _ = self.event_tx.send(QueueEvent::StateChanged {
            state: QueueStatus::Idle,
            active_job_id: None,
        });

        // A Start that arrived during this run's tail is served now, not lost.
        self.runner_alive.store(false, Ordering::SeqCst);
        if self.start_requested.swap(false, Ordering::SeqCst) {
            self.spawn_queue_runner();
        }
    }

    async fn execute_job(&self, job: &Job) {
        if job.kind == JobKind::Convert {
            self.execute_convert_job(job).await;
            return;
        }
        if job.kind == JobKind::Grade {
            self.execute_grade_job(job).await;
            return;
        }
        let range_config = job.range_config.clone().unwrap_or(FrameRangeConfig {
            mode: FrameRangeMode::Simple,
            simple: Some(job.range.clone()),
            ..Default::default()
        });

        let resolved = resolve_frame_range(
            &range_config,
            job.range.start,
            job.range.end,
            job.range.step,
        );
        let frames = resolved
            .map(|r| r.frames)
            .unwrap_or_else(|_| vec![job.range.start]);

        let output_pattern = job
            .output_pattern
            .clone()
            .unwrap_or_else(|| "frame_####.png".to_string());

        let output_dir = job
            .output_dir
            .as_deref()
            .map(PathBuf::from)
            .unwrap_or_else(|| self.options.runtime_dir.join("output"));

        let supervisor_config = SupervisorJobConfig {
            job_id: job.id.clone(),
            blend_path: PathBuf::from(&job.blend_path),
            executable: self.options.blender_executable.clone(),
            runner_script: self.options.runner_script.clone(),
            scene: None,
            camera: None,
            view_layers: None,
            overrides: job.overrides.clone(),
            frames: frames.clone(),
            output_pattern,
            output_dir,
            device_preferences: None,
            threads: None,
            priority: None,
            isolated_mode: false,
            auto_exec: false,
            is_video: false,
            crash_policy: job.crash_policy.clone(),
            render_missing_only: job.render_missing_only,
            pre_render_hook: job.pre_render_hook.clone(),
            path_remaps: job.missing_path_remaps.clone(),
            make_paths_absolute: None,
            runtime_dir: self.options.runtime_dir.clone(),
            logs_dir: self.options.logs_dir.clone(),
        };

        let (sup_tx, mut sup_rx) = mpsc::unbounded_channel();
        let (supervisor, sup_handle) = RunnerSupervisor::new(supervisor_config, sup_tx);
        *self.active_supervisor.lock().await = Some(sup_handle);

        let sup_task = tokio::spawn(async move { supervisor.run().await });

        // Forward supervisor events to queue broadcast
        while let Some(ev) = sup_rx.recv().await {
            match ev {
                SupervisorEvent::JobStart {
                    total_frames,
                    frames,
                    ..
                } => {
                    let _ = self.event_tx.send(QueueEvent::JobStart {
                        job_id: job.id.clone(),
                        total_frames,
                        frames,
                    });
                }
                SupervisorEvent::Progress {
                    frame,
                    sample_current,
                    sample_total,
                    ..
                } => {
                    let _ = self.event_tx.send(QueueEvent::JobProgress {
                        job_id: job.id.clone(),
                        frame,
                        sample_current,
                        sample_total,
                        progress: 0.0,
                        eta_seconds: None,
                    });
                }
                SupervisorEvent::FrameDone {
                    frame,
                    saved_path,
                    eta_seconds,
                    ..
                } => {
                    let _ = self.event_tx.send(QueueEvent::JobProgress {
                        job_id: job.id.clone(),
                        frame: Some(frame),
                        sample_current: None,
                        sample_total: None,
                        progress: 100.0,
                        eta_seconds,
                    });
                    let _ = self.event_tx.send(QueueEvent::FrameDone {
                        job_id: job.id.clone(),
                        frame,
                        saved_path,
                        eta_seconds,
                    });
                }
                SupervisorEvent::Log {
                    stream,
                    line,
                    is_error,
                } => {
                    let _ = self.event_tx.send(QueueEvent::LogLine {
                        job_id: job.id.clone(),
                        stream,
                        line,
                        is_error,
                    });
                }
                SupervisorEvent::JobDone {
                    status,
                    completed_frames,
                    failed_frames,
                    history_entry,
                    ..
                } => {
                    let _ = self.history_store.append_entry(&history_entry);
                    let _ = self.event_tx.send(QueueEvent::JobHistory(history_entry));
                    let _ = self.event_tx.send(QueueEvent::JobDone {
                        job_id: job.id.clone(),
                        status,
                        completed_frames,
                        failed_frames: failed_frames.len(),
                    });
                }
                _ => {}
            }
        }

        let run_result = sup_task
            .await
            .unwrap_or(Err("Supervisor panicked".to_string()));

        *self.active_supervisor.lock().await = None;

        // Optional post-step: stitch the rendered sequence to an H.264 MP4.
        // It runs before the job is marked Done so Done means the video exists.
        if job.stitch_to_mp4
            && matches!(
                run_result,
                Ok(HistoryResult::Completed)
                    | Ok(HistoryResult::CompletedWithWarnings)
                    | Ok(HistoryResult::CompletedWithErrors)
            )
        {
            self.stitch_job_output(job).await;
        }

        // Update job status in persistent state
        let mut state_guard = self.state.lock().await;
        if let Some(j) = state_guard.jobs.iter_mut().find(|j| j.id == job.id) {
            j.completed_at = Some(chrono::Utc::now().timestamp_millis() as u64);
            match &run_result {
                Ok(HistoryResult::Completed) | Ok(HistoryResult::CompletedWithWarnings) => {
                    j.status = JobStatus::Done;
                    j.progress = 100.0;
                }
                Ok(HistoryResult::CompletedWithErrors) => {
                    j.status = JobStatus::Done;
                }
                Ok(HistoryResult::Canceled) => {
                    j.status = JobStatus::Canceled;
                }
                _ => {
                    j.status = JobStatus::Failed;
                }
            }
        }
        let _ = self.persistence.save_state(&state_guard);
    }

    async fn mark_convert_job_done(&self, job_id: &str, result: HistoryResult) {
        let mut state_guard = self.state.lock().await;
        if let Some(j) = state_guard.jobs.iter_mut().find(|j| j.id == job_id) {
            j.completed_at = Some(chrono::Utc::now().timestamp_millis() as u64);
            j.progress = if result == HistoryResult::Completed {
                100.0
            } else {
                0.0
            };
            j.status = match result {
                HistoryResult::Completed
                | HistoryResult::CompletedWithWarnings
                | HistoryResult::CompletedWithErrors => JobStatus::Done,
                HistoryResult::Canceled => JobStatus::Canceled,
                HistoryResult::Failed => JobStatus::Failed,
            };
        }
        let _ = self.persistence.save_state(&state_guard);
    }

    async fn execute_grade_job(&self, job: &Job) {
        let Some(cfg) = job.grade.clone() else {
            self.convert_log(&job.id, "Grade export job has no grade settings.", true);
            self.finish_grade_job(job, None, HistoryResult::Failed, 0, 0.0, 0.0, "grade");
            self.mark_convert_job_done(&job.id, HistoryResult::Failed)
                .await;
            return;
        };
        let format = match cfg.export_format() {
            Ok(f) => f,
            Err(e) => {
                self.convert_log(&job.id, &format!("Grade export failed: {e}"), true);
                self.finish_grade_job(job, Some(&cfg), HistoryResult::Failed, 0, 0.0, 0.0, "grade");
                self.mark_convert_job_done(&job.id, HistoryResult::Failed)
                    .await;
                return;
            }
        };
        let grade = match crate::grade::parse_grade_settings(&cfg.settings) {
            Ok(g) => g,
            Err(e) => {
                self.convert_log(&job.id, &format!("Grade export failed: {e}"), true);
                self.finish_grade_job(job, Some(&cfg), HistoryResult::Failed, 0, 0.0, 0.0, "grade");
                self.mark_convert_job_done(&job.id, HistoryResult::Failed)
                    .await;
                return;
            }
        };
        let input_dir = PathBuf::from(&cfg.input_dir);
        let output_dir = PathBuf::from(&cfg.output_dir);
        let frame_count = rn_grade::discover_sequence(&input_dir)
            .map(|s| s.frames.len())
            .unwrap_or(0);
        let _ = self.event_tx.send(QueueEvent::JobStart {
            job_id: job.id.clone(),
            total_frames: frame_count,
            frames: (1..=frame_count as i32).collect(),
        });

        let token = CancelToken::new();
        *self.active_convert_cancel.lock().await = Some(token.clone());
        let job_id = job.id.clone();
        let event_tx = self.event_tx.clone();
        let token_for_run = token.clone();
        let pause_flag = Arc::clone(&self.pause_flag);
        let run_cfg = crate::grade::GradeRunConfig::from(&cfg);
        let started = std::time::Instant::now();
        let result = tokio::task::spawn_blocking(move || {
            crate::grade::run_grade_folder(
                &input_dir,
                &grade,
                &output_dir,
                format,
                &run_cfg,
                &token_for_run,
                Some(&pause_flag),
                |p| {
                    let _ = event_tx.send(QueueEvent::JobProgress {
                        job_id: job_id.clone(),
                        frame: p.current_frame.map(|f| f as i32),
                        sample_current: Some(p.frames_done as i32),
                        sample_total: Some(p.frames_total as i32),
                        progress: p.percent,
                        eta_seconds: p.eta_seconds,
                    });
                    if let (Some(frame), Some(path)) = (p.current_frame, p.saved_path) {
                        let _ = event_tx.send(QueueEvent::FrameDone {
                            job_id: job_id.clone(),
                            frame: frame as i32,
                            saved_path: Some(path),
                            eta_seconds: p.eta_seconds,
                        });
                    }
                },
            )
        })
        .await
        .unwrap_or_else(|e| Err(format!("Grade task failed: {e}")));
        *self.active_convert_cancel.lock().await = None;
        let elapsed = started.elapsed().as_secs_f64();

        let fmt_name = format.as_str();
        match result {
            Ok(crate::grade::GradeRunOutcome::Completed {
                frames_done,
                video_path,
            }) => {
                self.convert_log(
                    &job.id,
                    &format!(
                        "Graded {} frame(s) to {} ({}{})",
                        frames_done,
                        cfg.output_dir,
                        format.label(),
                        video_path
                            .as_ref()
                            .map(|v| format!(" + video {v}"))
                            .unwrap_or_default()
                    ),
                    false,
                );
                self.finish_grade_job(
                    job,
                    Some(&cfg),
                    HistoryResult::Completed,
                    frames_done,
                    elapsed,
                    elapsed,
                    fmt_name,
                );
                self.mark_convert_job_done(&job.id, HistoryResult::Completed)
                    .await;
                // "Also make a video file" keeps the same completion actions
                // as the rest of the queue (sound + post-queue action).
            }
            Ok(crate::grade::GradeRunOutcome::Canceled { frames_done }) => {
                self.convert_log(&job.id, "Grade export canceled", false);
                self.finish_grade_job(
                    job,
                    Some(&cfg),
                    HistoryResult::Canceled,
                    frames_done,
                    elapsed,
                    elapsed,
                    fmt_name,
                );
                self.mark_convert_job_done(&job.id, HistoryResult::Canceled)
                    .await;
            }
            Err(err) => {
                self.convert_log(&job.id, &format!("Grade export failed: {err}"), true);
                self.finish_grade_job(
                    job,
                    Some(&cfg),
                    HistoryResult::Failed,
                    0,
                    elapsed,
                    elapsed,
                    fmt_name,
                );
                self.mark_convert_job_done(&job.id, HistoryResult::Failed)
                    .await;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_grade_job(
        &self,
        job: &Job,
        cfg: Option<&crate::grade::GradeJobConfig>,
        result: HistoryResult,
        completed_frames: u32,
        job_wall_seconds: f64,
        render_seconds: f64,
        format_name: &str,
    ) {
        let total_seconds = if render_seconds > 0.0 {
            render_seconds
        } else {
            job_wall_seconds
        };
        let avg = if completed_frames > 0 {
            total_seconds / completed_frames as f64
        } else {
            0.0
        };
        let entry = HistoryEntry {
            id: format!("hist_{}_{}", job.id, chrono::Utc::now().timestamp_millis()),
            job_id: job.id.clone(),
            file_path: cfg
                .map(|c| c.input_dir.clone())
                .unwrap_or_else(|| job.blend_path.clone()),
            file_name: job.name.clone(),
            project: None,
            scene: "Quick Grade".to_string(),
            camera: "LightCraft".to_string(),
            frame_count: completed_frames,
            total_time_seconds: total_seconds,
            average_frame_time_seconds: avg,
            engine: format!("grade:{format_name}"),
            device: cfg
                .map(|c| c.device.clone())
                .unwrap_or_else(|| "auto".to_string()),
            result,
            failed_frames: Vec::new(),
            output_path: cfg
                .map(|c| c.output_dir.clone())
                .unwrap_or_else(|| job.output_dir.clone().unwrap_or_default()),
            timestamp: chrono::Utc::now().timestamp_millis() as u64,
        };
        let _ = self.history_store.append_entry(&entry);
        let _ = self.event_tx.send(QueueEvent::JobHistory(Box::new(entry)));
        let _ = self.event_tx.send(QueueEvent::JobDone {
            job_id: job.id.clone(),
            status: result,
            completed_frames: completed_frames as usize,
            failed_frames: 0,
        });
    }

    async fn execute_convert_job(&self, job: &Job) {
        let Some(cfg) = job.convert.clone() else {
            self.convert_log(&job.id, "Conversion job has no converter settings.", true);
            self.finish_convert_job(job, None, HistoryResult::Failed, 0, 0.0, 0.0);
            self.mark_convert_job_done(&job.id, HistoryResult::Failed)
                .await;
            return;
        };
        let total = cfg.frame_count;
        let frames: Vec<i32> = (1..=total as i32).collect();
        let _ = self.event_tx.send(QueueEvent::JobStart {
            job_id: job.id.clone(),
            total_frames: total as usize,
            frames,
        });

        let token = CancelToken::new();
        *self.active_convert_cancel.lock().await = Some(token.clone());

        let job_id = job.id.clone();
        let event_tx = self.event_tx.clone();
        let cfg_for_run = cfg.clone();
        let token_for_run = token.clone();
        let started = std::time::Instant::now();
        let result = tokio::task::spawn_blocking(move || {
            run_convert(&cfg_for_run, &token_for_run, |p: ConvertProgress| {
                let _ = event_tx.send(QueueEvent::JobProgress {
                    job_id: job_id.clone(),
                    frame: Some(p.frames_done as i32),
                    sample_current: None,
                    sample_total: None,
                    progress: p.percent,
                    eta_seconds: p.eta_seconds,
                });
            })
        })
        .await
        .unwrap_or_else(|e| Err(format!("Converter task failed: {e}")));

        *self.active_convert_cancel.lock().await = None;
        let elapsed = started.elapsed().as_secs_f64();

        match result {
            Ok(outcome) => {
                let result = if outcome.status == ConvertOutcomeStatus::Completed {
                    self.convert_log(
                        &job.id,
                        &format!(
                            "Converted {} frame(s) to {} with {}",
                            outcome.frames_done,
                            outcome.output_path.display(),
                            cfg.preset.label()
                        ),
                        false,
                    );
                    HistoryResult::Completed
                } else {
                    self.convert_log(&job.id, "Conversion canceled", false);
                    HistoryResult::Canceled
                };
                self.finish_convert_job(
                    job,
                    Some(&cfg),
                    result,
                    outcome.frames_done,
                    elapsed,
                    outcome.elapsed_seconds,
                );
                self.mark_convert_job_done(&job.id, result).await;
            }
            Err(err) => {
                self.convert_log(&job.id, &err, true);
                self.finish_convert_job(
                    job,
                    Some(&cfg),
                    HistoryResult::Failed,
                    0,
                    elapsed,
                    elapsed,
                );
                self.mark_convert_job_done(&job.id, HistoryResult::Failed)
                    .await;
            }
        }
    }

    fn convert_log(&self, job_id: &str, line: &str, is_error: bool) {
        let _ = self.event_tx.send(QueueEvent::LogLine {
            job_id: job_id.to_string(),
            stream: if is_error { "stderr" } else { "stdout" }.to_string(),
            line: line.to_string(),
            is_error,
        });
    }

    /// Write a history entry for a converter job (or stitch step) and set the
    /// final job status.
    #[allow(clippy::too_many_arguments)]
    fn finish_convert_job(
        &self,
        job: &Job,
        cfg: Option<&ConvertJobConfig>,
        result: HistoryResult,
        completed_frames: u32,
        job_wall_seconds: f64,
        encode_seconds: f64,
    ) {
        let total_seconds = if encode_seconds > 0.0 {
            encode_seconds
        } else {
            job_wall_seconds
        };
        let avg = if completed_frames > 0 {
            total_seconds / completed_frames as f64
        } else {
            0.0
        };
        let preset = cfg.map(|c| c.preset).unwrap_or_default();
        let entry = HistoryEntry {
            id: format!("hist_{}_{}", job.id, chrono::Utc::now().timestamp_millis()),
            job_id: job.id.clone(),
            file_path: cfg
                .map(|c| c.input_dir.clone())
                .unwrap_or_else(|| job.blend_path.clone()),
            file_name: job.name.clone(),
            project: None,
            scene: "Format & Proxy Converter".to_string(),
            camera: if job.kind == JobKind::Convert {
                "FFmpeg".to_string()
            } else {
                "Stitch".to_string()
            },
            frame_count: completed_frames,
            total_time_seconds: total_seconds,
            average_frame_time_seconds: avg,
            engine: format!("convert:{}", preset.id()),
            device: "ffmpeg".to_string(),
            result,
            failed_frames: Vec::new(),
            output_path: cfg
                .map(|c| c.output_path.clone())
                .unwrap_or_else(|| job.output_dir.clone().unwrap_or_default()),
            timestamp: chrono::Utc::now().timestamp_millis() as u64,
        };
        let _ = self.history_store.append_entry(&entry);
        let _ = self.event_tx.send(QueueEvent::JobHistory(Box::new(entry)));
        let _ = self.event_tx.send(QueueEvent::JobDone {
            job_id: job.id.clone(),
            status: result,
            completed_frames: completed_frames as usize,
            failed_frames: 0,
        });
    }

    /// Post-step for a Blender image-sequence job: stitch the frames into an
    /// H.264 MP4 with the same converter code path.
    async fn stitch_job_output(&self, job: &Job) {
        let blend = PathBuf::from(&job.blend_path);
        let ctx = crate::ranges::context_for(&blend, None, None);
        let pattern = job
            .output_pattern
            .clone()
            .unwrap_or_else(|| "frame_####.png".to_string());
        let expanded_pattern = match crate::ranges::expand_output_pattern(&pattern, &ctx) {
            Ok(p) => p,
            Err(tokens) => {
                self.convert_log(
                    &job.id,
                    &format!(
                        "Stitch to MP4 skipped: output pattern has unknown token {}",
                        tokens.join(", ")
                    ),
                    true,
                );
                return;
            }
        };
        let out_dir_raw = job
            .output_dir
            .clone()
            .unwrap_or_else(|| "//render/".to_string());
        let out_dir = if let Some(rest) = out_dir_raw.strip_prefix("//") {
            blend
                .parent()
                .unwrap_or_else(|| std::path::Path::new("."))
                .join(rest)
        } else {
            PathBuf::from(&out_dir_raw)
        };
        let full = if expanded_pattern.starts_with("//")
            || std::path::Path::new(&expanded_pattern).is_absolute()
        {
            PathBuf::from(&expanded_pattern)
        } else {
            out_dir.join(&expanded_pattern)
        };
        let Some(file_name) = full
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
        else {
            self.convert_log(&job.id, "Stitch to MP4 skipped: no output file name", true);
            return;
        };
        let Some((prefix, ext)) = file_name.rsplit_once('.') else {
            self.convert_log(
                &job.id,
                "Stitch to MP4 skipped: output pattern has no extension",
                true,
            );
            return;
        };
        let input_dir = full
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let frame_count = crate::ranges::resolve_frame_range(
            &job.range_config.clone().unwrap_or(FrameRangeConfig {
                mode: FrameRangeMode::Simple,
                simple: Some(job.range.clone()),
                ..Default::default()
            }),
            job.range.start,
            job.range.end,
            job.range.step,
        )
        .map(|r| r.frames.len() as u32)
        .unwrap_or(1);
        let stem = blend
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "render".to_string());
        let cfg = ConvertJobConfig {
            input_dir,
            input_pattern: format!("{prefix}.{ext}"),
            start_number: job.range.start,
            frame_count,
            fps: 24.0,
            preset: ConvertPreset::Mp4H264,
            quality: 18,
            output_path: out_dir
                .join(format!("{stem}.mp4"))
                .to_string_lossy()
                .to_string(),
        };
        self.convert_log(
            &job.id,
            &format!("Stitching frames to MP4: {}", cfg.output_path),
            false,
        );
        let token = CancelToken::new();
        *self.active_convert_cancel.lock().await = Some(token.clone());
        let job_id = job.id.clone();
        let event_tx = self.event_tx.clone();
        let cfg_for_run = cfg.clone();
        let token_for_run = token.clone();
        let started = std::time::Instant::now();
        let result = tokio::task::spawn_blocking(move || {
            run_convert(&cfg_for_run, &token_for_run, |p: ConvertProgress| {
                let _ = event_tx.send(QueueEvent::JobProgress {
                    job_id: job_id.clone(),
                    frame: Some(p.frames_done as i32),
                    sample_current: None,
                    sample_total: None,
                    progress: p.percent,
                    eta_seconds: p.eta_seconds,
                });
            })
        })
        .await
        .unwrap_or_else(|e| Err(format!("Stitch task failed: {e}")));
        *self.active_convert_cancel.lock().await = None;
        let elapsed = started.elapsed().as_secs_f64();
        match result {
            Ok(outcome) if outcome.status == ConvertOutcomeStatus::Completed => {
                self.convert_log(
                    &job.id,
                    &format!("Stitched video: {}", outcome.output_path.display()),
                    false,
                );
                self.finish_convert_job(
                    job,
                    Some(&cfg),
                    HistoryResult::Completed,
                    outcome.frames_done,
                    elapsed,
                    outcome.elapsed_seconds,
                );
            }
            Ok(_) => self.convert_log(&job.id, "Stitch to MP4 canceled", false),
            Err(err) => self.convert_log(&job.id, &format!("Stitch to MP4 failed: {err}"), true),
        }
    }
}

impl Clone for QueueEngine {
    fn clone(&self) -> Self {
        Self {
            options: QueueEngineOptions {
                app_data_dir: self.options.app_data_dir.clone(),
                runtime_dir: self.options.runtime_dir.clone(),
                logs_dir: self.options.logs_dir.clone(),
                runner_script: self.options.runner_script.clone(),
                blender_executable: self.options.blender_executable.clone(),
            },
            persistence: QueuePersistence::new(&self.options.app_data_dir),
            session_lock: SessionLockManager::new(&self.options.app_data_dir),
            history_store: HistoryStore::new(&self.options.app_data_dir),
            state: self.state.clone(),
            status: self.status.clone(),
            active_job_id: self.active_job_id.clone(),
            active_supervisor: self.active_supervisor.clone(),
            active_convert_cancel: self.active_convert_cancel.clone(),
            event_tx: self.event_tx.clone(),
            stop_flag: self.stop_flag.clone(),
            pause_flag: self.pause_flag.clone(),
            runner_alive: self.runner_alive.clone(),
            start_requested: self.start_requested.clone(),
        }
    }
}
