// Render Night - Headless Automation IPC Server
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Instant;

use blenderui::window::{App, UiSender, WeakEntity, WindowId};
use serde::{Deserialize, Serialize};

use crate::ui::AppView;

static AUTOMATION_RUNNING: AtomicBool = AtomicBool::new(false);
static AUTOMATION_STOP: AtomicBool = AtomicBool::new(false);

/// Window that the automation socket reports element bounds for. Set once by
/// `main` after the window is open; test drivers use it to click real OS input
/// at the exact place the app drew each widget.
#[derive(Clone, Copy)]
pub struct AutomationWindowId(pub WindowId);

/// Element rectangles are reported in window-local logical pixels. The driver
/// adds the X11 window origin (from xdotool) to get screen coordinates.
#[derive(Debug, Serialize)]
pub struct LayoutRect {
    pub id: String,
    pub found: bool,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Serialize)]
pub struct LayoutWindow {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

/// Ids that every screen is expected to keep stable for tests (test ids).
const DEFAULT_LAYOUT_IDS: &[&str] = &[
    "btn-start-queue",
    "btn-pause-queue",
    "btn-resume-queue",
    "btn-stop-queue",
    "btn-add-blend",
    "btn-browse-blend",
    "btn-toggle-dock",
    "nav-queue",
    "nav-history",
    "nav-tools",
    "nav-settings",
];

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum AutomationCommand {
    Ping,
    GetState,
    GetLayout {
        #[serde(default)]
        ids: Vec<String>,
    },
    AddBlend {
        path: String,
    },
    StartQueue,
    StopQueue,
    OpenGrade {
        path: String,
    },
    GetGrade,
    /// Configure a job from the headless test driver (output pattern,
    /// overrides, frame range). No effect on the normal mouse-driven UI.
    ConfigureJob {
        job_id: String,
        #[serde(default)]
        output_pattern: Option<String>,
        #[serde(default)]
        overrides: Option<serde_json::Map<String, serde_json::Value>>,
        #[serde(default)]
        range_start: Option<i32>,
        #[serde(default)]
        range_end: Option<i32>,
    },
    Quit,
}

#[derive(Debug, Serialize)]
pub struct AutomationResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jobs_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queue_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when_finished: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jobs: Option<Vec<serde_json::Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<Vec<LayoutRect>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<LayoutWindow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grade: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toasts: Option<Vec<serde_json::Value>>,
    /// Sequence Player snapshot for end-to-end tests.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sequence: Option<serde_json::Value>,
    /// History entries for end-to-end tests.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history: Option<Vec<serde_json::Value>>,
}
/// Serialize the Quick Grade session for e2e assertions (no pixels).
fn timeline_json(g: &crate::grade::GradeSession) -> serde_json::Value {
    let cache = g.timeline.cache.lock().ok().map(|c| {
        serde_json::json!({
            "building": c.building,
            "progress": c.progress,
            "total": c.total,
            "bytes": c.bytes,
            "budget_bytes": c.budget_bytes,
            "frames": c.entries.len(),
            "generation": c.generation,
            "settings_hash": c.settings_hash,
            "device": c.device_used,
            "fallback": c.fallback_reason,
        })
    });
    let bounds = g.cached_bounds("grade-timeline").map(|b| {
        serde_json::json!({
            "x": b.origin.x,
            "y": b.origin.y,
            "w": b.size.width,
            "h": b.size.height,
        })
    });
    let thumbs = g
        .timeline
        .thumbnail_worker
        .thumbs
        .lock()
        .map(|t| t.len())
        .unwrap_or(0);
    serde_json::json!({
        "playing": g.timeline.playing,
        "speed": g.timeline.speed,
        "measured_fps": g.timeline.measured_fps,
        "presented": g.timeline.presented,
        "dropped": g.timeline.dropped,
        "in_index": g.timeline.in_index,
        "out_index": g.timeline.out_index,
        "zoom": g.timeline.zoom,
        "graded": g.timeline.graded,
        "scrubbing": g.timeline.scrubbing,
        "timecode": g.frame_timecode(),
        "fps": g.frame_fps(),
        "generation": g.timeline.generation,
        "settings_hash": g.timeline.settings_hash,
        "thumb_count": thumbs,
        "cache": cache,
        "bounds": bounds,
    })
}

fn grade_json(state: &crate::state::AppState) -> Option<serde_json::Value> {
    let g = state.grade.as_ref()?;
    let viewer_mode = match g.viewer_mode {
        crate::grade::ViewerMode::Player => "player",
        crate::grade::ViewerMode::Grade => "grade",
    };
    let proxy_key = g.proxy.key();
    let mut out = serde_json::json!({
        "open": true,
        "sequence_dir": g.sequence_dir.to_string_lossy(),
        "frame": g.current_frame_label(),
        "frame_index": g.frame_index,
        "frames": g.frames.len(),
        "gaps": g.gaps.len(),
        "settings": g.settings,
        "undo_depth": g.undo.len(),
        "redo_depth": g.redo.len(),
        "version": g.version_name,
        "versions": g.versions,
        "slot": format!("{:?}", g.slot),
        "compare": format!("{:?}", g.compare),
        "show_original": g.show_original,
        "show_clipping": g.show_clipping,
        "show_histogram": g.show_histogram,
        "eyedropper": g.eyedropper,
        "preview_pending": g.preview_pending,
        "applying": g.applying_visible(),
        "elapsed_ms": g.preview_elapsed_ms,
        "device": g.preview_device,
        "fallback": g.preview_fallback,
        "error": g.preview_error,
        "status": g.status_message,
        "open_sections": g.open_sections.iter().collect::<Vec<_>>(),
        "group_popup": g.group_popup.as_ref().map(|p| serde_json::json!({
            "paste": p.paste,
            "selected": p.selected,
        })),
        "clipboard": g.clipboard.as_ref().map(|(_, gs)| gs.iter().map(|x| x.key()).collect::<Vec<_>>()),
        "preset_count": g.presets.len(),
        "favorites": g.favorites.iter().collect::<Vec<_>>(),
        "preset_amount": g.preset_amount,
        "last_preset": g.last_preset.as_ref().map(|(i, _)| *i),
        "zoom": g.zoom,
        "fit": g.fit,
        "pan_x": g.pan_x,
        "pan_y": g.pan_y,
        "wheel_eye": g.wheel_eye,
        "profile": g.profile.id,
        "active_curve": g.active_curve,
        "curve_points": g.active_curve_points(),
        "has_preview": g.graded.is_some(),
        "has_histogram": g.histogram.is_some(),
    });
    if let Some(obj) = out.as_object_mut() {
        obj.insert("viewer_mode".into(), serde_json::json!(viewer_mode));
        obj.insert("filmstrip_open".into(), serde_json::json!(g.filmstrip_open));
        obj.insert("proxy".into(), serde_json::json!(proxy_key));
    }
    if let Some(obj) = out.as_object_mut() {
        obj.insert("timeline".to_string(), timeline_json(g));
        obj.insert(
            "video_build".to_string(),
            match state.video_build_progress {
                Some((frames, total)) => serde_json::json!({ "frames": frames, "total": total }),
                None => serde_json::Value::Null,
            },
        );
    }
    Some(out)
}

/// Starts the IPC automation socket server listening for external test drivers
pub fn start_automation_server(
    socket_path: &Path,
    sender: UiSender,
    weak_view: WeakEntity<AppView>,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    if socket_path.exists() {
        let _ = std::fs::remove_file(socket_path);
    }
    if let Some(parent) = socket_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let listener = UnixListener::bind(socket_path)?;
    listener
        .set_nonblocking(true)
        .expect("Cannot set non-blocking on unix listener");

    AUTOMATION_RUNNING.store(true, Ordering::SeqCst);
    AUTOMATION_STOP.store(false, Ordering::SeqCst);

    let path_buf = socket_path.to_path_buf();
    let handle = std::thread::Builder::new()
        .name("rn-automation-ipc".to_string())
        .spawn(move || {
            crate::trace_event!(
                "AUTOMATION",
                "Automation IPC server listening on {}",
                path_buf.display()
            );

            while !AUTOMATION_STOP.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        handle_client(stream, &sender, &weak_view);
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    Err(e) => {
                        crate::trace_event!("AUTOMATION", "Listener accept error: {}", e);
                        break;
                    }
                }
            }

            let _ = std::fs::remove_file(&path_buf);
            AUTOMATION_RUNNING.store(false, Ordering::SeqCst);
            crate::trace_event!("AUTOMATION", "Automation IPC server stopped");
        })?;

    Ok(handle)
}

fn handle_client(stream: UnixStream, sender: &UiSender, weak_view: &WeakEntity<AppView>) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut writer = stream;

    let mut line = String::new();
    while let Ok(n) = reader.read_line(&mut line) {
        if n == 0 {
            break;
        }

        let cmd: Result<AutomationCommand, _> = serde_json::from_str(line.trim());
        line.clear();

        let response = match cmd {
            Ok(AutomationCommand::Ping) => AutomationResponse {
                ok: true,
                error: None,
                latency_ms: None,
                jobs_count: None,
                queue_status: None,
                when_finished: None,
                jobs: None,
                layout: None,
                window: None,
                grade: None,
                preview: None,
                toasts: None,
                sequence: None,
                history: None,
            },
            Ok(AutomationCommand::GetState) => {
                let (tx, rx) = mpsc::channel();
                let weak = *weak_view;
                let sent = sender.send(move |app: &mut App| {
                    let resp = weak.update(app, |view, _cx| {
                        let jobs: Vec<serde_json::Value> = view
                            .state
                            .queue_state
                            .jobs
                            .iter()
                            .map(|j| {
                                serde_json::json!({
                                    "id": j.id,
                                    "name": j.name,
                                    "blend_path": j.blend_path,
                                    "status": format!("{:?}", j.status),
                                    "start": j.range.start,
                                    "end": j.range.end,
                                })
                            })
                            .collect();

                        let p = &view.state.preview;
                        let preview_json = serde_json::json!({
                            "job_id": p.job_id,
                            "job_name": p.job_name,
                            "frame": p.frame,
                            "total_frames": p.total_frames,
                            "file_name": p.file_name,
                            "tone_mapped": p.tone_mapped,
                            "has_image": p.image.is_some(),
                            "error": p.error,
                            "is_video": p.is_video,
                            "video_finished": p.video_finished,
                            "decoding": p.decoding,
                            "resolution": p.resolution,
                        });
                        let toasts_json: Vec<serde_json::Value> = view
                            .state
                            .toasts
                            .iter()
                            .map(|t| {
                                serde_json::json!({
                                    "id": t.id,
                                    "message": t.message,
                                    "severity": format!("{:?}", t.severity),
                                    "actions": t.actions.iter().map(|a| a.label.clone()).collect::<Vec<_>>(),
                                })
                            })
                            .collect();

                        let history_json: Vec<serde_json::Value> = view
                            .state
                            .history_entries
                            .iter()
                            .map(|e| {
                                serde_json::json!({
                                    "id": e.id,
                                    "file_name": e.file_name,
                                    "output_path": e.output_path,
                                    "result": format!("{:?}", e.result),
                                })
                            })
                            .collect();
                        let sequence = view.state.sequence_player.as_ref().map(|p| {
                            serde_json::json!({
                                "open": view.state.is_sequence_player_open,
                                "playing": p.clock.is_playing,
                                "start": p.clock.start_frame,
                                "end": p.clock.end_frame,
                                "frame": p.clock.current_frame,
                                "fps": p.clock.fps,
                                "pattern": p.file_pattern,
                                "dir": p.sequence_dir.as_ref().map(|d| d.display().to_string()),
                                "has_frame": p.current_frame_data.is_some(),
                                "frame_width": p.current_frame_data.as_ref().map(|f| f.width),
                                "frame_height": p.current_frame_data.as_ref().map(|f| f.height),
                                "cached": p.cache.cached_frames().len(),
                            })
                        });
                        AutomationResponse {
                            ok: true,
                            error: None,
                            latency_ms: None,
                            jobs_count: Some(view.state.queue_state.jobs.len()),
                            queue_status: Some(format!("{:?}", view.state.queue_status)),
                            when_finished: Some(format!("{:?}", view.state.when_finished)),
                            jobs: Some(jobs),
                            layout: None,
                            window: None,
                            grade: None,
                            preview: Some(preview_json),
                            toasts: Some(toasts_json),
                            sequence,
                            history: Some(history_json),
                        }
                    });
                    let _ = tx.send(resp);
                });

                if sent {
                    rx.recv_timeout(std::time::Duration::from_secs(2))
                        .unwrap_or(None)
                        .unwrap_or_else(|| AutomationResponse {
                            ok: false,
                            error: Some("View entity unavailable".to_string()),
                            latency_ms: None,
                            jobs_count: None,
                            queue_status: None,
                            when_finished: None,
                            jobs: None,
                            layout: None,
                            window: None,
                            grade: None,
                            preview: None,
                            toasts: None,
                            sequence: None,
                            history: None,
                        })
                } else {
                    AutomationResponse {
                        ok: false,
                        error: Some("Failed to dispatch to UI thread".to_string()),
                        latency_ms: None,
                        jobs_count: None,
                        queue_status: None,
                        when_finished: None,
                        jobs: None,
                        layout: None,
                        window: None,
                        grade: None,
                        preview: None,
                        toasts: None,
                        sequence: None,
                        history: None,
                    }
                }
            }
            Ok(AutomationCommand::GetLayout { ids }) => {
                let (tx, rx) = mpsc::channel();
                let sent = sender.send(move |app: &mut App| {
                    let wanted: Vec<String> = if ids.is_empty() {
                        DEFAULT_LAYOUT_IDS.iter().map(|s| s.to_string()).collect()
                    } else {
                        ids
                    };
                    let win = app.try_global::<AutomationWindowId>().map(|w| w.0);
                    let mut rects = Vec::with_capacity(wanted.len());
                    for id in &wanted {
                        let b = win.and_then(|w| {
                            app.window(w).and_then(|window| {
                                window
                                    .bounds_of(id)
                                    .map(|b| (b.origin.x, b.origin.y, b.size.width, b.size.height))
                            })
                        });
                        rects.push(match b {
                            Some((x, y, w, h)) => LayoutRect {
                                id: id.clone(),
                                found: true,
                                x,
                                y,
                                w,
                                h,
                            },
                            None => LayoutRect {
                                id: id.clone(),
                                found: false,
                                x: 0.0,
                                y: 0.0,
                                w: 0.0,
                                h: 0.0,
                            },
                        });
                    }
                    let window = win.and_then(|w| {
                        app.window(w).map(|window| {
                            let size = window.viewport_size();
                            LayoutWindow {
                                width: f32::from(size.width),
                                height: f32::from(size.height),
                                scale: window.scale_factor(),
                            }
                        })
                    });
                    let _ = tx.send(AutomationResponse {
                        ok: true,
                        error: None,
                        latency_ms: None,
                        jobs_count: None,
                        queue_status: None,
                        when_finished: None,
                        jobs: None,
                        layout: Some(rects),
                        window,
                        grade: None,
                        preview: None,
                        toasts: None,
                        sequence: None,
                        history: None,
                    });
                });

                if sent {
                    rx.recv_timeout(std::time::Duration::from_secs(2))
                        .unwrap_or_else(|_| AutomationResponse {
                            ok: false,
                            error: Some("Layout dispatch timed out".to_string()),
                            latency_ms: None,
                            jobs_count: None,
                            queue_status: None,
                            when_finished: None,
                            jobs: None,
                            layout: None,
                            window: None,
                            grade: None,
                            preview: None,
                            toasts: None,
                            sequence: None,
                            history: None,
                        })
                } else {
                    AutomationResponse {
                        ok: false,
                        error: Some("Failed to dispatch to UI thread".to_string()),
                        latency_ms: None,
                        jobs_count: None,
                        queue_status: None,
                        when_finished: None,
                        jobs: None,
                        layout: None,
                        window: None,
                        grade: None,
                        preview: None,
                        toasts: None,
                        sequence: None,
                        history: None,
                    }
                }
            }
            Ok(AutomationCommand::AddBlend { path }) => {
                let (tx, rx) = mpsc::channel();
                let weak = *weak_view;
                let path_buf = PathBuf::from(path);

                let sent = sender.send(move |app: &mut App| {
                    let resp = weak.update(app, |view, cx| {
                        let t0 = Instant::now();
                        view.state.add_blend_files(vec![path_buf]);
                        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
                        cx.notify();

                        AutomationResponse {
                            ok: true,
                            error: None,
                            latency_ms: Some(elapsed_ms),
                            jobs_count: Some(view.state.queue_state.jobs.len()),
                            queue_status: Some(format!("{:?}", view.state.queue_status)),
                            when_finished: Some(format!("{:?}", view.state.when_finished)),
                            jobs: None,
                            layout: None,
                            window: None,
                            grade: None,
                            preview: None,
                            toasts: None,
                            sequence: None,
                            history: None,
                        }
                    });
                    let _ = tx.send(resp);
                });

                if sent {
                    rx.recv_timeout(std::time::Duration::from_secs(2))
                        .unwrap_or(None)
                        .unwrap_or_else(|| AutomationResponse {
                            ok: false,
                            error: Some("View update timed out".to_string()),
                            latency_ms: None,
                            jobs_count: None,
                            queue_status: None,
                            when_finished: None,
                            jobs: None,
                            layout: None,
                            window: None,
                            grade: None,
                            preview: None,
                            toasts: None,
                            sequence: None,
                            history: None,
                        })
                } else {
                    AutomationResponse {
                        ok: false,
                        error: Some("Failed to dispatch to UI thread".to_string()),
                        latency_ms: None,
                        jobs_count: None,
                        queue_status: None,
                        when_finished: None,
                        jobs: None,
                        layout: None,
                        window: None,
                        grade: None,
                        preview: None,
                        toasts: None,
                        sequence: None,
                        history: None,
                    }
                }
            }
            Ok(AutomationCommand::StartQueue) => {
                let (tx, rx) = mpsc::channel();
                let weak = *weak_view;

                let sent = sender.send(move |app: &mut App| {
                    let resp = weak.update(app, |view, cx| {
                        view.state.start_queue();
                        cx.notify();

                        AutomationResponse {
                            ok: true,
                            error: None,
                            latency_ms: None,
                            jobs_count: Some(view.state.queue_state.jobs.len()),
                            queue_status: Some(format!("{:?}", view.state.queue_status)),
                            when_finished: Some(format!("{:?}", view.state.when_finished)),
                            jobs: None,
                            layout: None,
                            window: None,
                            grade: None,
                            preview: None,
                            toasts: None,
                            sequence: None,
                            history: None,
                        }
                    });
                    let _ = tx.send(resp);
                });

                if sent {
                    rx.recv_timeout(std::time::Duration::from_secs(2))
                        .unwrap_or(None)
                        .unwrap_or_else(|| AutomationResponse {
                            ok: false,
                            error: Some("Start queue dispatch failed".to_string()),
                            latency_ms: None,
                            jobs_count: None,
                            queue_status: None,
                            when_finished: None,
                            jobs: None,
                            layout: None,
                            window: None,
                            grade: None,
                            preview: None,
                            toasts: None,
                            sequence: None,
                            history: None,
                        })
                } else {
                    AutomationResponse {
                        ok: false,
                        error: Some("Failed to dispatch to UI thread".to_string()),
                        latency_ms: None,
                        jobs_count: None,
                        queue_status: None,
                        when_finished: None,
                        jobs: None,
                        layout: None,
                        window: None,
                        grade: None,
                        preview: None,
                        toasts: None,
                        sequence: None,
                        history: None,
                    }
                }
            }
            Ok(AutomationCommand::StopQueue) => {
                let (tx, rx) = mpsc::channel();
                let weak = *weak_view;

                let sent = sender.send(move |app: &mut App| {
                    let resp = weak.update(app, |view, cx| {
                        view.state.stop_queue();
                        cx.notify();

                        AutomationResponse {
                            ok: true,
                            error: None,
                            latency_ms: None,
                            jobs_count: Some(view.state.queue_state.jobs.len()),
                            queue_status: Some(format!("{:?}", view.state.queue_status)),
                            when_finished: Some(format!("{:?}", view.state.when_finished)),
                            jobs: None,
                            layout: None,
                            window: None,
                            grade: None,
                            preview: None,
                            toasts: None,
                            sequence: None,
                            history: None,
                        }
                    });
                    let _ = tx.send(resp);
                });

                if sent {
                    rx.recv_timeout(std::time::Duration::from_secs(2))
                        .unwrap_or(None)
                        .unwrap_or_else(|| AutomationResponse {
                            ok: false,
                            error: Some("Stop queue dispatch failed".to_string()),
                            latency_ms: None,
                            jobs_count: None,
                            queue_status: None,
                            when_finished: None,
                            jobs: None,
                            layout: None,
                            window: None,
                            grade: None,
                            preview: None,
                            toasts: None,
                            sequence: None,
                            history: None,
                        })
                } else {
                    AutomationResponse {
                        ok: false,
                        error: Some("Failed to dispatch to UI thread".to_string()),
                        latency_ms: None,
                        jobs_count: None,
                        queue_status: None,
                        when_finished: None,
                        jobs: None,
                        layout: None,
                        window: None,
                        grade: None,
                        preview: None,
                        toasts: None,
                        sequence: None,
                        history: None,
                    }
                }
            }
            Ok(AutomationCommand::GetGrade) => {
                let (tx, rx) = mpsc::channel();
                let weak = *weak_view;
                let sent = sender.send(move |app: &mut App| {
                    let resp = weak.update(app, |view, _cx| {
                        let grade = grade_json(&view.state);
                        AutomationResponse {
                            ok: true,
                            error: None,
                            latency_ms: None,
                            jobs_count: None,
                            queue_status: None,
                            when_finished: None,
                            jobs: None,
                            layout: None,
                            window: None,
                            grade,
                            preview: None,
                            toasts: None,
                            sequence: None,
                            history: None,
                        }
                    });
                    let _ = tx.send(resp);
                });
                if sent {
                    rx.recv_timeout(std::time::Duration::from_secs(2))
                        .unwrap_or(None)
                        .unwrap_or_else(|| AutomationResponse {
                            ok: false,
                            error: Some("Grade state unavailable".to_string()),
                            latency_ms: None,
                            jobs_count: None,
                            queue_status: None,
                            when_finished: None,
                            jobs: None,
                            layout: None,
                            window: None,
                            grade: None,
                            preview: None,
                            toasts: None,
                            sequence: None,
                            history: None,
                        })
                } else {
                    AutomationResponse {
                        ok: false,
                        error: Some("Failed to dispatch to UI thread".to_string()),
                        latency_ms: None,
                        jobs_count: None,
                        queue_status: None,
                        when_finished: None,
                        jobs: None,
                        layout: None,
                        window: None,
                        grade: None,
                        preview: None,
                        toasts: None,
                        sequence: None,
                        history: None,
                    }
                }
            }
            Ok(AutomationCommand::ConfigureJob {
                job_id,
                output_pattern,
                overrides,
                range_start,
                range_end,
            }) => {
                let (tx, rx) = mpsc::channel();
                let weak = *weak_view;
                let sent = sender.send(move |app: &mut App| {
                    let resp = weak.update(app, |view, cx| {
                        let found = if let Some(job) = view
                            .state
                            .queue_state
                            .jobs
                            .iter_mut()
                            .find(|j| j.id == job_id)
                        {
                            if let Some(pattern) = output_pattern {
                                job.output_pattern = Some(pattern);
                            }
                            if let Some(ov) = overrides {
                                for (k, v) in ov {
                                    job.overrides.insert(k, v);
                                }
                            }
                            if let Some(start) = range_start {
                                job.range.start = start;
                            }
                            if let Some(end) = range_end {
                                job.range.end = end;
                            }
                            true
                        } else {
                            false
                        };
                        view.state.run_preflight_check();
                        cx.notify();
                        AutomationResponse {
                            ok: found,
                            error: if found {
                                None
                            } else {
                                Some("Job not found".to_string())
                            },
                            latency_ms: None,
                            jobs_count: Some(view.state.queue_state.jobs.len()),
                            queue_status: Some(format!("{:?}", view.state.queue_status)),
                            when_finished: Some(format!("{:?}", view.state.when_finished)),
                            jobs: None,
                            layout: None,
                            window: None,
                            grade: None,
                            preview: None,
                            toasts: None,
                            sequence: None,
                            history: None,
                        }
                    });
                    let _ = tx.send(resp);
                });
                if sent {
                    rx.recv_timeout(std::time::Duration::from_secs(2))
                        .unwrap_or(None)
                        .unwrap_or_else(|| AutomationResponse {
                            ok: false,
                            error: Some("Configure job dispatch failed".to_string()),
                            latency_ms: None,
                            jobs_count: None,
                            queue_status: None,
                            when_finished: None,
                            jobs: None,
                            layout: None,
                            window: None,
                            grade: None,
                            preview: None,
                            toasts: None,
                            sequence: None,
                            history: None,
                        })
                } else {
                    AutomationResponse {
                        ok: false,
                        error: Some("Failed to dispatch to UI thread".to_string()),
                        latency_ms: None,
                        jobs_count: None,
                        queue_status: None,
                        when_finished: None,
                        jobs: None,
                        layout: None,
                        window: None,
                        grade: None,
                        preview: None,
                        toasts: None,
                        sequence: None,
                        history: None,
                    }
                }
            }
            Ok(AutomationCommand::OpenGrade { path }) => {
                let (tx, rx) = mpsc::channel();
                let weak = *weak_view;
                let sent = sender.send(move |app: &mut App| {
                    let resp = weak.update(app, |view, cx| {
                        let target = Path::new(&path);
                        // Folders open a grade session; a video path starts the
                        // streamed proxy and opens the viewer on its first frames.
                        let result = if target.is_dir() {
                            view.state.open_grade_session(target)
                        } else if view.state.open_viewer_path(target) {
                            Ok(())
                        } else {
                            Err(format!("Cannot open {}", target.display()))
                        };
                        cx.notify();
                        let grade = grade_json(&view.state);
                        AutomationResponse {
                            ok: result.is_ok(),
                            error: result.err(),
                            latency_ms: None,
                            jobs_count: None,
                            queue_status: None,
                            when_finished: None,
                            jobs: None,
                            layout: None,
                            window: None,
                            grade,
                            preview: None,
                            toasts: None,
                            sequence: None,
                            history: None,
                        }
                    });
                    let _ = tx.send(resp);
                });
                if sent {
                    rx.recv_timeout(std::time::Duration::from_secs(5))
                        .unwrap_or(None)
                        .unwrap_or_else(|| AutomationResponse {
                            ok: false,
                            error: Some("Open grade dispatch timed out".to_string()),
                            latency_ms: None,
                            jobs_count: None,
                            queue_status: None,
                            when_finished: None,
                            jobs: None,
                            layout: None,
                            window: None,
                            grade: None,
                            preview: None,
                            toasts: None,
                            sequence: None,
                            history: None,
                        })
                } else {
                    AutomationResponse {
                        ok: false,
                        error: Some("Failed to dispatch to UI thread".to_string()),
                        latency_ms: None,
                        jobs_count: None,
                        queue_status: None,
                        when_finished: None,
                        jobs: None,
                        layout: None,
                        window: None,
                        grade: None,
                        preview: None,
                        toasts: None,
                        sequence: None,
                        history: None,
                    }
                }
            }
            Ok(AutomationCommand::Quit) => {
                let _ = writeln!(
                    writer,
                    "{}",
                    serde_json::to_string(&AutomationResponse {
                        ok: true,
                        error: None,
                        latency_ms: None,
                        jobs_count: None,
                        queue_status: None,
                        when_finished: None,
                        jobs: None,
                        layout: None,
                        window: None,
                        grade: None,
                        preview: None,
                        toasts: None,
                        sequence: None,
                        history: None,
                    })
                    .unwrap()
                );
                std::process::exit(0);
            }
            Err(e) => AutomationResponse {
                ok: false,
                error: Some(format!("Invalid command: {}", e)),
                latency_ms: None,
                jobs_count: None,
                queue_status: None,
                when_finished: None,
                jobs: None,
                layout: None,
                window: None,
                grade: None,
                preview: None,
                toasts: None,
                sequence: None,
                history: None,
            },
        };

        if let Ok(json) = serde_json::to_string(&response) {
            let _ = writeln!(writer, "{}", json);
            let _ = writer.flush();
        }
    }
}

/// Stops the automation IPC server
pub fn stop_automation_server() {
    AUTOMATION_STOP.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_documented_command() {
        let cases = [
            (r#"{"action":"ping"}"#, "ping"),
            (r#"{"action":"get_state"}"#, "get_state"),
            (r#"{"action":"get_layout"}"#, "get_layout"),
            (
                r#"{"action":"get_layout","ids":["btn-start-queue"]}"#,
                "get_layout",
            ),
            (r#"{"action":"start_queue"}"#, "start_queue"),
            (r#"{"action":"stop_queue"}"#, "stop_queue"),
            (r#"{"action":"get_grade"}"#, "get_grade"),
            (r#"{"action":"open_grade","path":"/tmp/seq"}"#, "open_grade"),
            (r#"{"action":"quit"}"#, "quit"),
            (
                r#"{"action":"add_blend","path":"/tmp/a.blend"}"#,
                "add_blend",
            ),
        ];
        for (json, name) in cases {
            let cmd: AutomationCommand = serde_json::from_str(json)
                .unwrap_or_else(|e| panic!("command {json} must parse: {e}"));
            let actual = match &cmd {
                AutomationCommand::Ping => "ping",
                AutomationCommand::GetState => "get_state",
                AutomationCommand::GetLayout { .. } => "get_layout",
                AutomationCommand::AddBlend { .. } => "add_blend",
                AutomationCommand::StartQueue => "start_queue",
                AutomationCommand::StopQueue => "stop_queue",
                AutomationCommand::OpenGrade { .. } => "open_grade",
                AutomationCommand::GetGrade => "get_grade",
                AutomationCommand::ConfigureJob { .. } => "configure_job",
                AutomationCommand::Quit => "quit",
            };
            assert_eq!(actual, name, "wrong variant for {json}");
        }
    }

    #[test]
    fn get_layout_defaults_ids_to_empty() {
        let cmd: AutomationCommand = serde_json::from_str(r#"{"action":"get_layout"}"#).unwrap();
        match cmd {
            AutomationCommand::GetLayout { ids } => assert!(ids.is_empty()),
            other => panic!("expected get_layout, got {other:?}"),
        }
    }

    #[test]
    fn unknown_action_is_rejected() {
        let cmd: Result<AutomationCommand, _> = serde_json::from_str(r#"{"action":"explode"}"#);
        assert!(cmd.is_err(), "unknown action must not be accepted");
    }

    #[test]
    fn layout_response_omits_empty_fields() {
        let resp = AutomationResponse {
            ok: true,
            error: None,
            latency_ms: None,
            jobs_count: None,
            queue_status: None,
            when_finished: None,
            jobs: None,
            layout: None,
            window: None,
            grade: None,
            preview: None,
            toasts: None,
            sequence: None,
            history: None,
        };
        let json = serde_json::to_string(&resp).unwrap();
        assert_eq!(json, r#"{"ok":true}"#);
    }

    #[test]
    fn layout_rect_serializes_all_geometry() {
        let rect = LayoutRect {
            id: "btn-start-queue".to_string(),
            found: true,
            x: 10.0,
            y: 20.0,
            w: 30.0,
            h: 40.0,
        };
        let json = serde_json::to_value(&rect).unwrap();
        assert_eq!(json["id"], "btn-start-queue");
        assert_eq!(json["found"], true);
        assert_eq!(json["x"], 10.0);
        assert_eq!(json["h"], 40.0);
    }
}
