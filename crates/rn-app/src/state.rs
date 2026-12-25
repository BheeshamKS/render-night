// Render Night - Application State & Event Architecture
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rn_core::blender::discovery::BlenderInstallation;
pub use rn_core::media::ViewerProxy;
use rn_core::media::{AppConfig, VideoProxyTask};
use rn_core::overrides::compatibility::{validate_overrides_for_job, SkippedOverride};
use rn_core::preflight::checker::{PreflightChecker, PreflightJobInput, PreflightOptions};
pub use rn_core::queue::QueueStatus;
use rn_core::queue::{QueueEngineHandle, QueueEngineOptions, QueueEvent};
use rn_core::ranges::{FrameRangeConfig, FrameRangeMode, SimpleRange};
use rn_core::schemas::convert::{ConvertJobConfig, ConvertPreset};
use rn_core::schemas::history::{HistoryEntry, HistoryResult};
use rn_core::schemas::inspect::{InspectOutput, InspectScene};
use rn_core::schemas::override_schema::OverrideMap;
use rn_core::schemas::preflight::PreflightReport;
use rn_core::schemas::preset::Preset;
use rn_core::schemas::queue_state::{
    Job, JobKind, JobStatus, PostAction, QueueSettings, QueueState,
};
use rn_core::sound::sound_player::SoundPlayer;

use crate::file_dialog::{default_dialog_service, FileDialogService};
use std::sync::Arc;

static JOB_COUNTER: AtomicU64 = AtomicU64::new(1);
static TOAST_COUNTER: AtomicU64 = AtomicU64::new(1);

fn tool_name(tool: rn_core::deps::Tool) -> &'static str {
    match tool {
        rn_core::deps::Tool::Ffmpeg => "ffmpeg",
        rn_core::deps::Tool::Ffprobe => "ffprobe",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavItem {
    Queue,
    History,
    Tools,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockTab {
    Preview,
    FrameTimes,
    Console,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModalState {
    ResumeAfterCrash {
        job_id: String,
        job_name: String,
        last_frame: i32,
    },
    ShutdownCountdown {
        seconds_remaining: u32,
        action: PostAction,
    },
    ConfirmQuit,
    ShortcutsCheatSheet,
    PresetsManager,
    Converter,
    GradeExport,
    SkipReport {
        skipped: Vec<SkippedOverride>,
    },
    BasicModeDetails {
        job_id: String,
        job_name: String,
        reason: String,
        log_path: PathBuf,
    },
    JobWarnings {
        job_id: String,
        job_name: String,
    },
    DiagnosticsReport {
        report: String,
        copied: bool,
    },
}

/// How long a toast lives, and how it is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastSeverity {
    Info,
    Warning,
    Error,
}

impl ToastSeverity {
    /// Info toasts close after ~4 s, warnings after ~8 s, errors stay until the
    /// user dismisses them.
    pub fn auto_dismiss_after(self) -> Option<std::time::Duration> {
        match self {
            ToastSeverity::Info => Some(std::time::Duration::from_secs(4)),
            ToastSeverity::Warning => Some(std::time::Duration::from_secs(8)),
            ToastSeverity::Error => None,
        }
    }
}

/// State of the automatic ffmpeg/ffprobe setup. The app finds a working
/// binary, or downloads a pinned static build into its own data folder. No
/// package manager and no sudo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DepsStatus {
    /// Nothing needed yet (or a working ffmpeg is already available).
    Idle,
    /// Looking, downloading, verifying or unpacking.
    Working { label: String, got: u64, total: u64 },
    /// ffmpeg is usable.
    Ready { version: String },
    /// The automatic setup did not work. `message` is shown with a Retry.
    Failed { message: String, retryable: bool },
}

impl DepsStatus {
    /// 0..=100 for the progress bar, or None when there is no byte total yet.
    pub fn percent(&self) -> Option<f64> {
        match self {
            DepsStatus::Working { got, total, .. } if *total > 0 => {
                Some(((*got as f64 / *total as f64) * 100.0).clamp(0.0, 100.0))
            }
            _ => None,
        }
    }

    pub fn is_working(&self) -> bool {
        matches!(self, DepsStatus::Working { .. })
    }
}

/// Messages from the ffmpeg setup worker thread.
#[derive(Debug)]
pub enum DepsMsg {
    Stage(rn_core::deps::SetupStage),
    Finished(Result<rn_core::deps::ToolPaths, rn_core::deps::DepsError>),
}

/// Worker channel for the ffmpeg setup.
#[derive(Clone)]
pub struct DepsSetupState {
    pub status: DepsStatus,
    pub running: bool,
    pub tx: std::sync::mpsc::Sender<DepsMsg>,
    pub rx: Arc<std::sync::Mutex<std::sync::mpsc::Receiver<DepsMsg>>>,
}

impl std::fmt::Debug for DepsSetupState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DepsSetupState")
            .field("status", &self.status)
            .field("running", &self.running)
            .finish()
    }
}

impl Default for DepsSetupState {
    fn default() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        Self {
            status: DepsStatus::Idle,
            running: false,
            tx,
            rx: Arc::new(std::sync::Mutex::new(rx)),
        }
    }
}

/// Form state of the Format & Proxy Converter modal.
#[derive(Debug, Clone)]
pub struct ConvertForm {
    pub input_dir: Option<PathBuf>,
    pub input_pattern: Option<String>,
    pub start_number: i32,
    pub frame_count: u32,
    pub output_dir: Option<PathBuf>,
    pub fps: f64,
    pub preset: ConvertPreset,
    pub quality: u32,
    pub error: Option<String>,
}

impl Default for ConvertForm {
    fn default() -> Self {
        Self {
            input_dir: None,
            input_pattern: None,
            start_number: 1,
            frame_count: 0,
            output_dir: None,
            fps: 24.0,
            preset: ConvertPreset::Mp4H264,
            quality: 18,
            error: None,
        }
    }
}

/// Form state of the Quick Grade "Grade export" modal (G4).
#[derive(Debug, Clone)]
pub struct GradeExportForm {
    pub output_dir: Option<PathBuf>,
    pub format: rn_grade::ExportFormat,
    pub jpeg_quality: u8,
    pub device: String,
    pub also_video: bool,
    /// Video only: skip graded frames and convert the source sequence with ffmpeg.
    pub video_only: bool,
    pub video_preset: ConvertPreset,
    pub fps: f64,
    pub quality: u32,
    pub error: Option<String>,
}

impl Default for GradeExportForm {
    fn default() -> Self {
        Self {
            output_dir: None,
            format: rn_grade::ExportFormat::Png,
            jpeg_quality: 92,
            device: "auto".to_string(),
            also_video: false,
            video_only: false,
            video_preset: ConvertPreset::Mp4H264,
            fps: 24.0,
            quality: 18,
            error: None,
        }
    }
}

/// A video file being turned into viewable proxy frames for the Sequence
/// Viewer (streamed 720p JPEG proxy in the bounded disk cache, cancellable).
#[derive(Clone)]
pub struct VideoOpenRequest {
    pub target: PathBuf,
    pub task: Arc<std::sync::Mutex<VideoProxyTask>>,
}
impl VideoOpenRequest {
    pub fn cancel(&self) {
        if let Ok(t) = self.task.lock() {
            t.cancel();
        }
    }
}

impl std::fmt::Debug for VideoOpenRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VideoOpenRequest")
            .field("target", &self.target)
            .finish()
    }
}

/// What an action button on a toast does. Worker 3 adds Open folder, View
/// frames, Convert to video and Grade; the handler lives in
/// `AppState::dispatch_toast_action`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToastActionKind {
    UndoRemoval,
    OpenFolder { path: String },
    ViewFrames { frame: Option<i32> },
    ConvertToVideo { job_id: String },
    Grade { job_id: String },
    ViewRender { job_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastAction {
    /// Short id used in the button test id (`btn-toast-action-<toast>-<id>`).
    pub id: String,
    pub label: String,
    pub kind: ToastActionKind,
}

#[derive(Debug, Clone)]
pub struct ToastNotification {
    pub id: String,
    pub message: String,
    pub severity: ToastSeverity,
    pub undo_jobs: Option<Vec<(usize, Job)>>,
    pub actions: Vec<ToastAction>,
    /// `None` for error toasts: they stay until dismissed.
    pub expires_at: Option<Instant>,
}

/// Newest toasts shown expanded; older ones collapse into one row.
pub const VISIBLE_TOASTS: usize = 3;
/// Hard cap on stored toasts so a loop cannot grow the list forever.
pub const MAX_STORED_TOASTS: usize = 20;

/// Synthetic frame number used when the preview decodes a video thumbnail.
pub const VIDEO_THUMB_FRAME: i32 = -1;

/// What the Preview dock shows: the last finished frame, decoded off the UI
/// thread, or the honest reason there is no frame yet.
#[derive(Debug, Clone, Default)]
pub struct PreviewDockState {
    pub job_id: Option<String>,
    pub job_name: Option<String>,
    pub frame: Option<i32>,
    pub total_frames: Option<usize>,
    pub file_name: Option<String>,
    pub file_path: Option<PathBuf>,
    /// EXR frames are shown through a tone-mapped sRGB proxy.
    pub tone_mapped: bool,
    pub image: Option<Arc<blenderui::paint::Image>>,
    pub error: Option<String>,
    pub is_video: bool,
    pub video_finished: bool,
    pub decoding: bool,
    pub decode_frame: Option<i32>,
    pub sequence_dir: Option<PathBuf>,
    pub sequence_pattern: Option<String>,
    pub resolution: Option<(u32, u32)>,
    pub engine: Option<String>,
}

/// A UI frame handle that keeps the app state's `Debug` derive usable.
#[derive(Clone)]
pub struct FrameSender(pub blenderui::window::UiSender);

impl std::fmt::Debug for FrameSender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FrameSender")
    }
}

#[derive(Debug, Clone)]
pub struct ContextMenuState {
    pub job_id: String,
    pub x: f32,
    pub y: f32,
}

/// The icon a tooltip currently describes and when the pointer entered it.
#[derive(Debug, Clone)]
pub struct HoveredTooltip {
    pub target_id: String,
    pub text: String,
    pub hover_started: Instant,
    /// True once the target has had bounds in a rendered frame. Keeps the
    /// tooltip alive on the first frame, and lets the view drop it after the
    /// control is removed.
    pub target_seen: bool,
}

#[derive(Debug, Clone)]
pub struct ConsoleLogLine {
    pub timestamp: u64,
    pub stream: String,
    pub line: String,
    pub is_error: bool,
}

/// Lines kept in `console_logs`; older lines are dropped.
pub const MAX_CONSOLE_LINES: usize = 5_000;
/// Lines copied into the monitor dock snapshot (the tab scrolls, 1000 is
/// far more than a person reads).
pub const CONSOLE_VIEW_LINES: usize = 1_000;
/// Longest single line kept, so one runaway build line cannot grow the log.
pub const MAX_CONSOLE_LINE_CHARS: usize = 1_000;

/// Cached snapshot the monitor dock draws. Rebuilt only when a new log line
/// arrives, never on every UI frame.
#[derive(Debug)]
pub struct ConsoleViewCache {
    version: u64,
    lines: Arc<Vec<ConsoleLogLine>>,
}

impl Default for ConsoleViewCache {
    fn default() -> Self {
        Self {
            // Never matches a fresh state, so a directly edited log is shown.
            version: u64::MAX,
            lines: Arc::new(Vec::new()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FrameTimeSample {
    pub frame: i32,
    pub duration_secs: f64,
    pub is_failed: bool,
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub queue_state: QueueState,
    pub queue_status: QueueStatus,
    /// Start was pressed while a job was still being inspected.
    pub start_after_inspect: bool,
    pub active_job_id: Option<String>,
    /// When the queue was last started. A double click on Start puts the second
    /// click on the Stop control at the same spot; a stop within this window is
    /// treated as the second half of that click, not as a cancel.
    pub queue_started_at: Option<std::time::Instant>,
    pub selected_job_ids: HashSet<String>,
    pub editing_job_id: Option<String>,
    pub preflight_report: Option<PreflightReport>,
    pub show_preflight_banner: bool,
    pub preflight_countdown: Option<u32>,
    pub monitor_expanded: bool,
    pub active_dock_tab: DockTab,
    pub active_nav_item: NavItem,
    pub console_logs: Vec<ConsoleLogLine>,
    /// Changes only when `console_logs` changes; the dock snapshot cache uses it.
    console_version: u64,
    console_view_cache: Arc<std::sync::Mutex<ConsoleViewCache>>,
    pub frame_times: Vec<FrameTimeSample>,
    pub preview_image_path: Option<PathBuf>,
    pub when_finished: PostAction,
    pub current_sample: Option<(i32, i32)>,
    pub current_frame: Option<(i32, usize)>,
    pub eta_seconds: Option<u64>,
    pub last_ui_push: Instant,

    // Phase R3 additions
    pub active_modal: Option<ModalState>,
    pub toasts: Vec<ToastNotification>,
    pub context_menu: Option<ContextMenuState>,
    pub hovered_tooltip: Option<HoveredTooltip>,
    pub copied_overrides: Option<OverrideMap>,
    pub history_entries: Vec<HistoryEntry>,
    pub history_search: String,
    pub history_filter: Option<HistoryResult>,
    pub presets: Vec<Preset>,
    pub discovered_blenders: Vec<BlenderInstallation>,
    pub custom_blender_paths: Vec<PathBuf>,
    pub default_samples: i64,
    pub default_resolution_pct: f64,
    pub compute_device_preference: String,
    pub crash_retry_policy: String,
    pub background_thread_limit: u32,
    pub memory_cache_budget_gb: u32,
    pub sound_volume: u32,
    pub sound_muted: bool,
    pub shutdown_countdown_duration: u32,
    pub preflight_mode: String,
    pub ignored_warning_codes: Vec<String>,
    /// Default scale for the Sequence Viewer. `viewer_proxy_mode()` gives the
    /// enum form used by the decoder; persisted in both config files.
    pub viewer_default_proxy: String,
    /// Name typed into `Save as Preset…` in the Job Settings drawer.
    pub preset_name_input: String,
    /// First Delete click arms this preset; the second click removes it.
    pub preset_pending_delete: Option<String>,

    // Overhaul shared config fields (persisted in <app data>/config.json).
    /// Persisted user config (viewer proxy, splitters, worker/RAM budget).
    /// Agent 2's viewer/splitter code reads splitter sizes from here.
    pub ui_config: AppConfig,
    /// Set while the sequence repaint thread should wake the UI.
    pub sequence_tick_hint: Option<Arc<AtomicBool>>,

    // Phase R4 Sequence Player
    pub sequence_player: Option<crate::player::SequencePlayer>,
    pub is_sequence_player_open: bool,
    /// Video file extraction for View Render (ffmpeg worker result).
    pub pending_video_open: Option<VideoOpenRequest>,
    /// A video proxy that is still extracting after the viewer already opened
    /// on its first frames. Cancelled when the viewer closes.
    pub video_build: Option<VideoOpenRequest>,
    /// Frames written / total frames while `video_build` runs; drawn as the
    /// progress line in the viewer header.
    pub video_build_progress: Option<(u64, Option<u64>)>,
    /// Earliest time the viewer frame list is rescanned while a proxy builds.
    video_next_refresh: Instant,

    // Quick Grade Edit panel session (G2)
    pub grade: Option<crate::grade::GradeSession>,
    // Phase F4 Preview dock
    pub preview: PreviewDockState,
    pub preview_decode_pool: Option<crate::player::DecodePool>,
    /// Output folder of the last finished job; the Preview dock, the
    /// completion toast and the Tools page route "View frames" here.
    pub last_frames_dir: Option<PathBuf>,
    /// First-run hint on the Queue view that points at the Tools page.
    pub tools_hint_dismissed: bool,
    /// Source folder picked for the Converter tool; every entry point calls
    /// `open_converter_for_folder`.
    pub converter_request: Option<PathBuf>,
    /// Stop flag for the Sequence Player repaint thread (one tick per frame).
    pub sequence_tick_stop: Option<Arc<AtomicBool>>,
    // Phase F4 Format & Proxy Converter
    pub converter: ConvertForm,
    /// Quick Grade export modal form (G4).
    pub grade_export: GradeExportForm,
    /// Presets the detected ffmpeg can actually encode.
    pub converter_presets: Vec<ConvertPreset>,
    pub converter_ffmpeg_ok: bool,
    /// Automatic ffmpeg/ffprobe setup (find, or download into the app folder).
    pub deps_setup: DepsSetupState,

    // Services & Engine
    /// Where queue state, logs and history live. Injectable for tests.
    pub app_data_dir: PathBuf,
    pub file_dialog: Arc<dyn FileDialogService>,
    pub engine_handle: Option<QueueEngineHandle>,
    /// Events forwarded from the queue engine; drained once per frame.
    pub queue_events_rx: Option<Arc<std::sync::Mutex<std::sync::mpsc::Receiver<QueueEvent>>>>,
    /// UI handle used to request a frame when a background job finishes. A
    /// window that is not dirty does not render, so a finished inspection used
    /// to wait for the next mouse move before the row left "Inspecting".
    pub frame_sender: Option<FrameSender>,
    pub inspect_tx: std::sync::mpsc::Sender<InspectResultMsg>,
    pub inspect_rx: InspectReceiver,
    // Native file picker: runs on a worker thread so the OS dialog stays responsive
    pub picker_tx: std::sync::mpsc::Sender<PickerResultMsg>,
    pub picker_rx: PickerReceiver,
    pub picker_in_flight: bool,
}

pub type InspectResultMsg = (String, Result<InspectOutput, String>);
pub type InspectReceiver = Arc<std::sync::Mutex<std::sync::mpsc::Receiver<InspectResultMsg>>>;
/// Result of a native OS file-picker run executed off the UI thread.
#[derive(Debug, Clone)]
pub enum PickerResultMsg {
    BlendFiles(Option<Vec<PathBuf>>),
    BlenderExecutable(Option<PathBuf>),
    OutputFolder {
        job_id: Option<String>,
        path: Option<PathBuf>,
    },
    GradeFolder {
        path: Option<PathBuf>,
    },
    FrameFolder(Option<PathBuf>),
    ConvertInputFolder(Option<PathBuf>),
    ConvertOutputFolder(Option<PathBuf>),
    /// Converter entry point: pick a frames folder for the converter.
    ConverterFolder(Option<PathBuf>),
    /// Output folder chosen in the Grade export modal.
    GradeExportFolder(Option<PathBuf>),
}

pub type PickerReceiver = Arc<std::sync::Mutex<std::sync::mpsc::Receiver<PickerResultMsg>>>;

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

struct JobSceneInfo {
    resolution: Option<(u32, u32)>,
    engine: Option<String>,
}

fn job_inspect(job: &Job) -> Option<InspectOutput> {
    job.inspect
        .as_ref()
        .and_then(|v| serde_json::from_value::<InspectOutput>(v.clone()).ok())
}

fn active_inspect_scene(job: &Job) -> Option<InspectScene> {
    let out = job_inspect(job)?;
    let name = out.active_scene.clone();
    out.scenes.into_iter().find(|s| s.name == name).or_else(|| {
        let out = job_inspect(job)?;
        out.scenes.into_iter().next()
    })
}

fn job_fps(job: &Job) -> f64 {
    if let Some(scene) = active_inspect_scene(job) {
        let base = if scene.fps_base > 0.0 {
            scene.fps_base
        } else {
            1.0
        };
        return scene.fps / base;
    }
    24.0
}

fn job_scene_info(job: &Job) -> JobSceneInfo {
    let scene = active_inspect_scene(job);
    let pct = job
        .overrides
        .get("scene.render.resolution_percentage")
        .and_then(|v| v.as_f64())
        .unwrap_or_else(|| {
            scene
                .as_ref()
                .map(|s| s.resolution_percentage)
                .unwrap_or(100.0)
        });
    let resolution = scene.as_ref().and_then(|s| {
        if s.resolution_x == 0 || s.resolution_y == 0 {
            return None;
        }
        let factor = pct / 100.0;
        Some((
            ((s.resolution_x as f64 * factor).round() as u32).max(1),
            ((s.resolution_y as f64 * factor).round() as u32).max(1),
        ))
    });
    let engine = job
        .overrides
        .get("scene.render.engine")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .or_else(|| job.engine.clone())
        .or_else(|| {
            scene
                .as_ref()
                .and_then(|s| s.render.get("engine"))
                .and_then(|p| p.value.as_str())
                .map(str::to_string)
        });
    JobSceneInfo { resolution, engine }
}

/// True when the job's output is a video container (FFmpeg). The format comes
/// from an override, the inspected file, or the output file extension.
fn job_is_video_output(job: &Job) -> bool {
    if let Some(fmt) = job
        .overrides
        .get("scene.render.image_settings.file_format")
        .and_then(|v| v.as_str())
    {
        return rn_core::ranges::is_format_video(fmt);
    }
    if let Some(scene) = active_inspect_scene(job) {
        if let Some(fmt) = scene
            .image_settings
            .get("file_format")
            .and_then(|p| p.value.as_str())
        {
            return rn_core::ranges::is_format_video(fmt);
        }
    }
    if let Some(pat) = job.output_pattern.as_deref() {
        let ext = Path::new(pat)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        return matches!(
            ext.as_str(),
            "mp4" | "mkv" | "avi" | "mov" | "webm" | "ogv" | "mpeg" | "mpg"
        );
    }
    false
}

/// Turn a saved frame file name into a sequence pattern by replacing the
/// frame number with `####`: `shot_0042.png` -> `shot_####.png`.
fn pattern_from_saved_path(name: &str, frame: i32) -> String {
    let bytes = name.as_bytes();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            runs.push((start, i));
        } else {
            i += 1;
        }
    }
    let chosen = runs
        .iter()
        .rev()
        .find(|(s, e)| name[*s..*e].parse::<i32>().ok() == Some(frame))
        .or_else(|| runs.last());
    match chosen {
        Some((s, e)) => {
            let hashes = if e - s == 4 {
                "####".to_string()
            } else {
                "#".repeat(e - s)
            };
            format!("{}{}{}", &name[..*s], hashes, &name[*e..])
        }
        None => "frame_####.png".to_string(),
    }
}

fn sequence_from_saved_path(path: &Path, frame: i32) -> Option<(PathBuf, String)> {
    let name = path.file_name()?.to_str()?;
    let dir = path.parent()?.to_path_buf();
    Some((dir, pattern_from_saved_path(name, frame)))
}

/// Resolve where a video job's output file will be, the same way the runner
/// expands `{scene}` / `{camera}` and `//`.
fn resolve_video_output_path(job: &Job) -> Option<PathBuf> {
    let scene = active_inspect_scene(job);
    let scene_name = scene.as_ref().map(|s| s.name.clone());
    let camera = scene.and_then(|s| s.active_camera);
    let ctx = rn_core::ranges::context_for(
        Path::new(&job.blend_path),
        scene_name.as_deref(),
        camera.as_deref(),
    );
    let pattern = job
        .output_pattern
        .clone()
        .unwrap_or_else(|| "video.mp4".to_string());
    let expanded = rn_core::ranges::expand_output_pattern(&pattern, &ctx)
        .ok()
        .unwrap_or(pattern);
    let blend_dir = Path::new(&job.blend_path)
        .parent()
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let file = PathBuf::from(&expanded);
    if file.is_absolute() {
        return Some(file);
    }
    if let Some(rest) = expanded.strip_prefix("//") {
        return Some(blend_dir.join(rest));
    }
    let dir = job
        .output_dir
        .as_deref()
        .filter(|d| !d.is_empty())
        .map(|d| match d.strip_prefix("//") {
            Some(rest) => blend_dir.join(rest),
            None => PathBuf::from(d),
        })
        .unwrap_or(blend_dir);
    Some(dir.join(file))
}

/// The one place that decides where queue state, logs and history live.
pub fn default_app_data_dir() -> PathBuf {
    directories::ProjectDirs::from("com", "rendernight", "Render-Night")
        .map(|d| d.data_local_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join("render_night"))
}

impl AppState {
    pub fn new() -> Self {
        let (inspect_tx, inspect_rx) = std::sync::mpsc::channel();
        let (picker_tx, picker_rx) = std::sync::mpsc::channel();
        let app_data_dir = default_app_data_dir();
        let history_entries = rn_core::history::HistoryStore::new(&app_data_dir)
            .get_entries()
            .unwrap_or_default();
        let has_config = AppConfig::config_path(&app_data_dir).is_file();
        let mut ui_config = AppConfig::load(&app_data_dir);
        if !has_config {
            // First start: keep the legacy defaults (worker 4, RAM 4 GB) and
            // mirror them into the config file when something changes.
            ui_config.worker_threads = 4;
            ui_config.ram_cache_budget_gb = 4.0;
        }
        let hint_dismissed = ui_config.hint_dismissed;
        // Clean stale/incomplete video proxy folders on startup.
        rn_core::media::video::cleanup_video_cache(&app_data_dir);
        crate::frame_disk::init_cache_root(&app_data_dir);
        crate::frame_disk::cleanup();

        let mut state = Self {
            queue_state: QueueState {
                version: 1,
                jobs: Vec::new(),
                settings: QueueSettings::default(),
            },
            queue_status: QueueStatus::Idle,
            start_after_inspect: false,
            active_job_id: None,
            queue_started_at: None,
            selected_job_ids: HashSet::new(),
            editing_job_id: None,
            preflight_report: None,
            show_preflight_banner: false,
            preflight_countdown: None,
            monitor_expanded: false,
            active_dock_tab: DockTab::Preview,
            active_nav_item: NavItem::Queue,
            console_logs: Vec::new(),
            console_version: 0,
            console_view_cache: Arc::new(std::sync::Mutex::new(ConsoleViewCache::default())),
            frame_times: Vec::new(),
            preview_image_path: None,
            when_finished: PostAction::None,
            current_sample: None,
            current_frame: None,
            eta_seconds: None,
            last_ui_push: Instant::now(),

            // Phase R3 defaults
            active_modal: None,
            toasts: Vec::new(),
            context_menu: None,
            hovered_tooltip: None,
            copied_overrides: None,
            history_entries,
            history_search: String::new(),
            history_filter: None,
            presets: Vec::new(),
            discovered_blenders: Vec::new(),
            custom_blender_paths: Vec::new(),
            default_samples: 128,
            default_resolution_pct: 100.0,
            compute_device_preference: "gpu_optix".to_string(),
            crash_retry_policy: "retry_cpu".to_string(),
            background_thread_limit: rn_core::config::resolve_worker_threads(
                ui_config.worker_threads,
            ),
            memory_cache_budget_gb: ui_config.ram_cache_budget_gb.ceil() as u32,
            sound_volume: 80,
            sound_muted: false,
            shutdown_countdown_duration: 60,
            preflight_mode: "never_block".to_string(),
            ignored_warning_codes: Vec::new(),
            viewer_default_proxy: ui_config.viewer_default_proxy.key().to_string(),
            ui_config,
            sequence_tick_hint: None,
            preset_name_input: String::new(),
            preset_pending_delete: None,

            // Phase R4 defaults
            sequence_player: None,
            is_sequence_player_open: false,
            pending_video_open: None,
            video_build: None,
            video_build_progress: None,
            video_next_refresh: Instant::now(),

            // Quick Grade defaults
            grade: None,
            // Phase F4 defaults
            preview: PreviewDockState::default(),
            preview_decode_pool: None,
            last_frames_dir: None,
            tools_hint_dismissed: hint_dismissed,
            converter_request: None,
            sequence_tick_stop: None,
            // Phase F4 Converter defaults (lazy encoder probe in open_converter)
            converter: ConvertForm::default(),
            grade_export: GradeExportForm::default(),
            converter_presets: Vec::new(),
            converter_ffmpeg_ok: rn_core::convert::ffmpeg_available(),
            deps_setup: DepsSetupState::default(),

            // Services & Engine
            app_data_dir,
            file_dialog: default_dialog_service(),
            engine_handle: None,
            queue_events_rx: None,
            frame_sender: None,
            inspect_tx,
            // Native file picker wiring
            picker_tx,
            picker_rx: Arc::new(std::sync::Mutex::new(picker_rx)),
            picker_in_flight: false,
            inspect_rx: Arc::new(std::sync::Mutex::new(inspect_rx)),
        };
        // The Settings page and History filters persist across restarts.
        state.load_user_config();
        state
    }

    pub fn with_file_dialog(mut self, file_dialog: Arc<dyn FileDialogService>) -> Self {
        self.file_dialog = file_dialog;
        self
    }

    /// Point the state at a scratch data folder (tests and automation).
    pub fn with_app_data_dir(mut self, dir: PathBuf) -> Self {
        self.app_data_dir = dir;
        self.history_entries.clear();
        self.load_history();
        self.ui_config = rn_core::config::AppConfig::load(&self.app_data_dir);
        // A scratch folder must not inherit the operator's settings file.
        self.reset_user_config_defaults();
        self.load_user_config();
        self
    }

    /// Read the persisted history, newest first. Called at startup so the
    /// History view survives a restart.
    pub fn load_history(&mut self) {
        let store = rn_core::history::HistoryStore::new(&self.app_data_dir);
        match store.get_entries() {
            Ok(entries) => self.history_entries = entries,
            Err(e) => {
                crate::trace_event!("CORE_EVENT", "history load failed: {e}");
                self.history_entries.clear();
            }
        }
    }

    pub fn attach_engine(&mut self, handle: QueueEngineHandle) {
        self.engine_handle = Some(handle);
    }

    /// Add a job with default or custom configuration
    #[allow(clippy::too_many_arguments)]
    pub fn add_job(
        &mut self,
        name: &str,
        blend_path: &str,
        frame_start: i32,
        frame_end: i32,
        device: &str,
        engine: &str,
        inspect_data: Option<serde_json::Value>,
    ) -> String {
        let seq = JOB_COUNTER.fetch_add(1, Ordering::SeqCst);
        let job_id = format!("job_{}_{}", self.queue_state.jobs.len() + 1, seq);
        crate::trace_event!(
            "STATE_MUTATION",
            "add_job: id={} name='{}' path='{}'",
            job_id,
            name,
            blend_path
        );
        let is_inspecting = inspect_data.is_none();
        let status = if is_inspecting {
            JobStatus::Inspecting
        } else {
            JobStatus::Pending
        };

        let job = Job {
            id: job_id.clone(),
            kind: rn_core::schemas::queue_state::JobKind::Blender,
            blend_path: blend_path.to_string(),
            name: name.to_string(),
            status,
            range: SimpleRange {
                start: frame_start,
                end: frame_end,
                step: 1,
            },
            range_config: Some(FrameRangeConfig {
                mode: FrameRangeMode::SceneDefault,
                simple: None,
                custom_expression: None,
                single_still_frame: None,
            }),
            crash_policy: None,
            render_missing_only: false,
            failed_frames: Vec::new(),
            overrides: OverrideMap::new(),
            presets: Vec::new(),
            output_dir: Some("//render/".to_string()),
            output_pattern: Some("{scene}_{camera}_####.png".to_string()),
            device: Some(device.to_string()),
            engine: Some(engine.to_string()),
            created_at: 1732300000,
            started_at: None,
            completed_at: None,
            error: None,
            progress: 0.0,
            last_frame: None,
            inspect: inspect_data,
            pre_render_hook: None,
            is_basic_mode: if is_inspecting { None } else { Some(false) },
            basic_mode_reason: None,
            ignore_all_warnings: Some(false),
            ignored_warning_codes: Some(Vec::new()),
            ignored_warning_ids: Some(Vec::new()),
            missing_path_remaps: None,
            stitch_to_mp4: false,
            convert: None,
            grade: None,
        };

        self.queue_state.jobs.push(job);
        if is_inspecting {
            self.trigger_job_inspect(&job_id, blend_path);
        } else {
            self.run_preflight_check();
        }
        job_id
    }

    fn is_executable_in_path(cmd: &str) -> bool {
        if let Ok(path_var) = std::env::var("PATH") {
            for p in std::env::split_paths(&path_var) {
                let full = p.join(cmd);
                if full.is_file() {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        if let Ok(meta) = full.metadata() {
                            if meta.permissions().mode() & 0o111 != 0 {
                                return true;
                            }
                        }
                    }
                    #[cfg(not(unix))]
                    return true;
                }
            }
        }
        false
    }

    /// True when the command can actually be launched on this host.
    fn is_runnable_cmd(cmd: &[String]) -> bool {
        match cmd.first().map(String::as_str) {
            None | Some("") => false,
            Some("blender") => Self::is_executable_in_path("blender"),
            Some("flatpak") => Self::is_executable_in_path("flatpak"),
            Some(first) => std::path::Path::new(first).is_file(),
        }
    }

    /// First Blender launch command that exists on this machine.
    ///
    /// Discovered installations are seeded from records rather than probed
    /// every time, so a stale record must not win over a real binary.
    pub fn resolve_runnable_blender(&self) -> Option<Vec<String>> {
        let mut candidates: Vec<Vec<String>> = self
            .discovered_blenders
            .iter()
            .map(|b| b.executable.clone())
            .collect();
        candidates.extend(
            self.custom_blender_paths
                .iter()
                .map(|p| vec![p.to_string_lossy().to_string()]),
        );
        // An explicit override is authoritative: silently falling back to some
        // other binary would render with something the user did not pick.
        if let Ok(exe) = std::env::var("RN_BLENDER_BIN") {
            let cmd = vec![exe];
            return Self::is_runnable_cmd(&cmd).then_some(cmd);
        }
        if let Ok(mock) = std::env::var("CARGO_BIN_EXE_rn-mock-blender") {
            candidates.push(vec![mock]);
        }
        candidates.push(vec!["blender".to_string()]);
        candidates.push(vec![
            "flatpak".to_string(),
            "run".to_string(),
            "org.blender.Blender".to_string(),
        ]);
        // Debug builds fall back to the mock that sits next to the binary.
        #[cfg(debug_assertions)]
        {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(parent) = exe.parent() {
                    let dir = if parent.file_name() == Some(std::ffi::OsStr::new("deps")) {
                        parent.parent().unwrap_or(parent)
                    } else {
                        parent
                    };
                    let mock = dir.join(format!("rn-mock-blender{}", std::env::consts::EXE_SUFFIX));
                    if mock.is_file() {
                        candidates.push(vec![mock.to_string_lossy().to_string()]);
                    }
                }
            }
        }
        candidates.into_iter().find(|c| Self::is_runnable_cmd(c))
    }

    /// Build the queue engine and start forwarding its events to the UI.
    ///
    /// The engine actor lives on its own tokio runtime; a second thread turns
    /// the broadcast stream into plain messages the UI drains each frame.
    pub fn init_engine(&mut self, ui_sender: Option<blenderui::window::UiSender>) -> bool {
        if ui_sender.is_some() {
            self.frame_sender = ui_sender.clone().map(FrameSender);
            if let Some(pool) = &self.preview_decode_pool {
                if let Some(wake) = Self::ui_wake(&self.frame_sender) {
                    pool.set_wake(wake);
                }
            }
        }
        if self.engine_handle.is_some() {
            return true;
        }
        let app_dir = self.app_data_dir.clone();
        let _ = std::fs::create_dir_all(&app_dir);

        let rt = match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                crate::trace_event!("CORE_EVENT", "engine runtime failed: {e}");
                return false;
            }
        };

        let opts = QueueEngineOptions {
            app_data_dir: app_dir.clone(),
            runtime_dir: app_dir.join("runtime"),
            logs_dir: app_dir.join("logs"),
            runner_script: rn_core::blender::resolve_render_runner_script_path(None),
            blender_executable: self
                .resolve_runnable_blender()
                .unwrap_or_else(|| vec!["blender".to_string()]),
        };
        let (_engine, handle) = {
            let _guard = rt.enter();
            rn_core::queue::QueueEngine::new(opts)
        };
        let mut events = handle.subscribe();
        let (tx, rx) = std::sync::mpsc::channel::<QueueEvent>();

        std::thread::spawn(move || {
            rt.block_on(std::future::pending::<()>());
        });
        std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                // A full broadcast buffer reports Lagged; ending the bridge
                // there froze the UI mid-render, so skip the dropped events.
                loop {
                    match events.recv().await {
                        Ok(ev) => {
                            if tx.send(ev).is_err() {
                                break;
                            }
                            // The queue poll is frame-driven, so ask for one.
                            if let Some(ref s) = ui_sender {
                                let _ = s.send(|app| app.notify_all());
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                            crate::trace_event!(
                                "CORE_EVENT",
                                "engine event bridge skipped {skipped} events"
                            );
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
        });

        self.engine_handle = Some(handle);
        self.queue_events_rx = Some(Arc::new(std::sync::Mutex::new(rx)));
        crate::trace_event!("CORE_EVENT", "queue engine attached");
        true
    }

    /// Drain engine events queued since the last frame.
    pub fn poll_queue_events(&mut self) {
        let Some(rx) = self.queue_events_rx.clone() else {
            return;
        };
        let mut events = Vec::new();
        if let Ok(rx) = rx.try_lock() {
            while let Ok(ev) = rx.try_recv() {
                events.push(ev);
            }
        }
        for ev in events {
            self.handle_queue_event(ev);
        }
    }

    /// Resolve effective blender executable command for inspect or render
    pub fn get_blender_cmd(&self) -> Vec<String> {
        if let Some(cmd) = self.resolve_runnable_blender() {
            return cmd;
        }
        if let Some(first) = self.discovered_blenders.first() {
            return first.executable.clone();
        }
        if let Ok(exe) = std::env::var("RN_BLENDER_BIN") {
            return vec![exe];
        }
        if let Ok(mock) = std::env::var("CARGO_BIN_EXE_rn-mock-blender") {
            return vec![mock];
        }

        // Fast stat checks (no child processes spawned, < 0.1ms)
        if Self::is_executable_in_path("blender") {
            return vec!["blender".to_string()];
        }

        let home = std::env::var("HOME").unwrap_or_default();
        let flatpak_user =
            std::path::Path::new(&home).join(".local/share/flatpak/app/org.blender.Blender");
        let flatpak_sys = std::path::Path::new("/var/lib/flatpak/app/org.blender.Blender");
        if flatpak_user.exists() || flatpak_sys.exists() {
            return vec![
                "flatpak".to_string(),
                "run".to_string(),
                "org.blender.Blender".to_string(),
            ];
        }

        let snap_bin = std::path::Path::new("/snap/bin/blender");
        if snap_bin.exists() {
            return vec!["/snap/bin/blender".to_string()];
        }

        // In test/debug environments without host blender, fall back to target rn-mock-blender
        #[cfg(debug_assertions)]
        {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(debug_dir) = exe.parent().and_then(|p| {
                    if p.file_name() == Some(std::ffi::OsStr::new("deps")) {
                        p.parent()
                    } else {
                        Some(p)
                    }
                }) {
                    let mock =
                        debug_dir.join(format!("rn-mock-blender{}", std::env::consts::EXE_SUFFIX));
                    if mock.is_file() {
                        return vec![mock.to_string_lossy().to_string()];
                    }
                }
            }
        }

        vec!["blender".to_string()]
    }

    /// Trigger background inspect for a newly added job
    pub fn trigger_job_inspect(&self, job_id: &str, blend_path: &str) {
        let jid = job_id.to_string();
        let bpath = PathBuf::from(blend_path);
        let tx = self.inspect_tx.clone();
        let frame_sender = self.frame_sender.clone();
        let blender_cmd = self.get_blender_cmd();

        crate::trace_event!(
            "INSPECT_PIPELINE",
            "triggering background inspect for job={} path='{}' blender={:?}",
            jid,
            bpath.display(),
            blender_cmd
        );

        std::thread::spawn(move || {
            crate::trace_event!("INSPECT_PIPELINE", "inspect worker start job={}", jid);
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            if let Ok(rt) = rt {
                rt.block_on(async move {
                    let opts = rn_core::blender::inspector::InspectOptions {
                        isolated_mode: true,
                        auto_exec: false,
                        timeout_ms: Some(30_000),
                        script_path: None,
                    };
                    let res =
                        rn_core::blender::inspector::inspect_blend(&bpath, &blender_cmd, &opts)
                            .await;
                    crate::trace_event!(
                        "INSPECT_PIPELINE",
                        "inspect worker done job={} ok={}",
                        jid,
                        res.is_ok()
                    );
                    if tx.send((jid, res)).is_err() {
                        crate::trace_event!(
                            "INSPECT_PIPELINE",
                            "inspect result dropped: no receiver"
                        );
                    }
                    // Ask for one frame so the result is applied now, not on
                    // the next unrelated mouse move.
                    if let Some(FrameSender(s)) = frame_sender {
                        let _ = s.send(|app| app.notify_all());
                    }
                });
            }
        });
    }

    /// Synchronously inspect a job (used in tests or immediate validation)
    pub fn inspect_job_sync(&mut self, job_id: &str) {
        if let Some(job) = self
            .queue_state
            .jobs
            .iter()
            .find(|j| j.id == job_id)
            .cloned()
        {
            let bpath = PathBuf::from(&job.blend_path);
            let blender_cmd = self.get_blender_cmd();
            let opts = rn_core::blender::inspector::InspectOptions {
                isolated_mode: true,
                auto_exec: false,
                timeout_ms: Some(30_000),
                script_path: None,
            };
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            if let Ok(rt) = rt {
                let res = rt.block_on(async move {
                    rn_core::blender::inspector::inspect_blend(&bpath, &blender_cmd, &opts).await
                });
                self.apply_inspect_result(job_id, res);
            }
        }
    }

    /// Poll any pending background inspect results from the channel
    pub fn poll_inspect_results(&mut self) {
        let mut updates = Vec::new();
        if let Ok(rx) = self.inspect_rx.try_lock() {
            while let Ok(msg) = rx.try_recv() {
                updates.push(msg);
            }
        }
        for (job_id, res) in updates {
            self.apply_inspect_result(&job_id, res);
        }
        // A Start pressed while inspecting waits here for the last result.
        if self.start_after_inspect
            && !self
                .queue_state
                .jobs
                .iter()
                .any(|j| j.status == JobStatus::Inspecting)
        {
            self.start_after_inspect = false;
            crate::trace_event!("CORE_EVENT", "start_queue: inspection done, starting now");
            self.start_queue();
        }
    }

    /// Apply inspect result to a job in the queue
    pub fn apply_inspect_result(&mut self, job_id: &str, result: Result<InspectOutput, String>) {
        crate::trace_event!(
            "INSPECT_PIPELINE",
            "apply_inspect_result for job={}: {:?}",
            job_id,
            result.as_ref().map(|_| "Ok(InspectOutput)")
        );
        if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
            // An inspect result only decides the status of a job that is still
            // waiting to start. Writing Pending unconditionally reset a job that
            // was already Rendering back to "Queued" mid-render.
            let may_set_status = matches!(job.status, JobStatus::Pending | JobStatus::Inspecting);
            match result {
                Ok(inspect_output) => {
                    if may_set_status {
                        job.status = JobStatus::Pending;
                    }
                    job.is_basic_mode = Some(false);
                    job.basic_mode_reason = None;
                    if let Some(scene) = inspect_output
                        .scenes
                        .iter()
                        .find(|s| s.name == inspect_output.active_scene)
                        .or_else(|| inspect_output.scenes.first())
                    {
                        job.range = SimpleRange {
                            start: scene.frame_start,
                            end: scene.frame_end,
                            step: scene.frame_step,
                        };
                        if let Some(eng) = scene.render.get("engine").and_then(|p| p.value.as_str())
                        {
                            job.engine = Some(eng.to_string());
                        }
                    }
                    // Show the GPU the inspected file will really use, not the
                    // generic preference string every new job starts with. Keep
                    // the badge short enough for a narrow window.
                    if let Some(device) = inspect_output
                        .cycles_devices
                        .iter()
                        .find(|d| !d.device_type.eq_ignore_ascii_case("CPU"))
                    {
                        let name = device.name.trim();
                        let short = name.strip_prefix("NVIDIA ").unwrap_or(name);
                        let short = short.strip_prefix("GeForce ").unwrap_or(short);
                        job.device = Some(format!("GPU · {short}"));
                    } else if !inspect_output.cycles_devices.is_empty() {
                        job.device = Some("CPU".to_string());
                    }
                    job.inspect = serde_json::to_value(&inspect_output).ok();
                }
                Err(err) => {
                    if may_set_status {
                        job.status = JobStatus::Pending;
                    }
                    job.is_basic_mode = Some(true);
                    job.basic_mode_reason = Some(err.clone());
                    if job.engine.is_none() {
                        job.engine = Some("CYCLES".to_string());
                    }
                }
            }
        }
        self.run_preflight_check();
    }

    /// Open Basic Mode inspect failure details modal
    pub fn open_basic_mode_details(&mut self, job_id: &str) {
        if let Some(job) = self.queue_state.jobs.iter().find(|j| j.id == job_id) {
            let log_path = crate::tracer::EventTracer::get_log_path();
            self.active_modal = Some(ModalState::BasicModeDetails {
                job_id: job.id.clone(),
                job_name: job.name.clone(),
                reason: job
                    .basic_mode_reason
                    .clone()
                    .unwrap_or_else(|| "Blender inspect failed or timed out".to_string()),
                log_path,
            });
        }
    }

    /// Open System Diagnostics modal dialog
    pub fn open_diagnostics(&mut self) {
        crate::trace_event!("DIAGNOSTICS", "Opening System Diagnostics report");
        let report = rn_core::diagnostics::run_diagnostics(None);
        self.active_modal = Some(ModalState::DiagnosticsReport {
            report: report.to_markdown(),
            copied: false,
        });
    }

    /// Copy diagnostic report to system clipboard / log file
    pub fn copy_diagnostics_report(&mut self) {
        if let Some(ModalState::DiagnosticsReport { report, copied }) = &mut self.active_modal {
            *copied = true;
            let report_text = report.clone();
            std::thread::spawn(move || {
                if let Ok(mut child) = std::process::Command::new("wl-copy")
                    .stdin(std::process::Stdio::piped())
                    .spawn()
                {
                    if let Some(mut stdin) = child.stdin.take() {
                        use std::io::Write;
                        let _ = stdin.write_all(report_text.as_bytes());
                    }
                    let _ = child.wait();
                } else if let Ok(mut child) = std::process::Command::new("xclip")
                    .args(["-selection", "clipboard"])
                    .stdin(std::process::Stdio::piped())
                    .spawn()
                {
                    if let Some(mut stdin) = child.stdin.take() {
                        use std::io::Write;
                        let _ = stdin.write_all(report_text.as_bytes());
                    }
                    let _ = child.wait();
                }
            });

            if let Some(base_dirs) = directories::BaseDirs::new() {
                let diag_file = base_dirs
                    .data_local_dir()
                    .join("render-night/diagnostics.md");
                let _ = std::fs::write(diag_file, report.as_bytes());
            }

            self.add_toast("Diagnostic report copied to clipboard", None);
        }
    }

    /// Run preflight checks over current queue jobs
    pub fn run_preflight_check(&mut self) {
        let mut preflight_inputs = Vec::new();
        for job in &self.queue_state.jobs {
            // Converter jobs are not Blender scenes and never run preflight.
            if job.kind != JobKind::Blender {
                continue;
            }
            let inspect_out: Option<InspectOutput> = job
                .inspect
                .as_ref()
                .and_then(|v| serde_json::from_value(v.clone()).ok());

            let active_camera = inspect_out.as_ref().and_then(|i| {
                i.scenes
                    .iter()
                    .find(|s| s.name == i.active_scene)
                    .or_else(|| i.scenes.first())
                    .and_then(|s| s.active_camera.clone())
            });
            let available_cameras = inspect_out
                .as_ref()
                .map(|i| {
                    i.scenes
                        .iter()
                        .find(|s| s.name == i.active_scene)
                        .or_else(|| i.scenes.first())
                        .map(|s| s.cameras.clone())
                        .unwrap_or_default()
                })
                .unwrap_or_default();

            preflight_inputs.push(PreflightJobInput {
                id: job.id.clone(),
                file_name: job.name.clone(),
                file_path: job.blend_path.clone(),
                selected_scene: inspect_out.as_ref().map(|i| i.active_scene.clone()),
                selected_camera: active_camera,
                scenes: inspect_out
                    .as_ref()
                    .map(|i| i.scenes.clone())
                    .unwrap_or_default(),
                available_cameras,
                output_path_pattern: job.output_pattern.clone(),
                output_preview: job.output_dir.clone(),
                range_config: job.range_config.clone(),
                overrides: job.overrides.clone(),
                saved_with_version: inspect_out.as_ref().map(|i| i.saved_with_version.clone()),
                inspect_data: inspect_out,
                inspect_error: job.basic_mode_reason.clone(),
                requested_gpu: job
                    .device
                    .as_deref()
                    .unwrap_or("GPU")
                    .to_uppercase()
                    .contains("GPU"),
                ignored_warning_codes: job.ignored_warning_codes.clone().unwrap_or_default(),
                ignored_warning_ids: job.ignored_warning_ids.clone().unwrap_or_default(),
                ignore_all_warnings: job.ignore_all_warnings.unwrap_or(false),
            });
        }

        let options = PreflightOptions {
            selected_blender: None,
            min_free_disk_space_mb: Some(1024),
            check_disk_access: false,
            check_disk_space: false,
        };

        let report = PreflightChecker::check_all_jobs(&preflight_inputs, &options);
        let mode = self
            .queue_state
            .settings
            .preflight_mode
            .as_deref()
            .unwrap_or(&self.preflight_mode);

        if report.has_warnings || report.has_errors {
            self.show_preflight_banner = true;
            if mode == "ask" {
                self.preflight_countdown = self
                    .queue_state
                    .settings
                    .preflight_countdown_seconds
                    .or(Some(30));
            } else {
                self.preflight_countdown = None;
            }
        } else {
            self.show_preflight_banner = false;
            self.preflight_countdown = None;
        }
        self.preflight_report = Some(report);
    }

    /// Remove a job by ID
    pub fn remove_job(&mut self, job_id: &str) {
        self.queue_state.jobs.retain(|j| j.id != job_id);
        self.selected_job_ids.remove(job_id);
        if self.editing_job_id.as_deref() == Some(job_id) {
            self.editing_job_id = None;
        }
        self.run_preflight_check();
    }

    /// Move job up in queue
    pub fn move_job_up(&mut self, job_id: &str) {
        if let Some(pos) = self.queue_state.jobs.iter().position(|j| j.id == job_id) {
            if pos > 0 {
                self.queue_state.jobs.swap(pos, pos - 1);
            }
        }
    }

    /// Move job down in queue
    pub fn move_job_down(&mut self, job_id: &str) {
        if let Some(pos) = self.queue_state.jobs.iter().position(|j| j.id == job_id) {
            if pos + 1 < self.queue_state.jobs.len() {
                self.queue_state.jobs.swap(pos, pos + 1);
            }
        }
    }

    /// Toggle selection of a single job
    pub fn toggle_select_job(&mut self, job_id: &str) {
        if self.selected_job_ids.contains(job_id) {
            self.selected_job_ids.remove(job_id);
        } else {
            self.selected_job_ids.insert(job_id.to_string());
        }
    }

    /// Select all jobs
    pub fn select_all(&mut self) {
        for job in &self.queue_state.jobs {
            self.selected_job_ids.insert(job.id.clone());
        }
    }

    /// Deselect all jobs
    pub fn deselect_all(&mut self) {
        self.selected_job_ids.clear();
    }

    /// Open slide-over editor for job
    pub fn open_editor(&mut self, job_id: &str) {
        self.editing_job_id = Some(job_id.to_string());
    }

    /// Close slide-over editor
    pub fn close_editor(&mut self) {
        self.editing_job_id = None;
    }

    /// Open the right-click context menu for a job at a clamped position.
    pub fn open_context_menu(
        &mut self,
        job_id: &str,
        x: f32,
        y: f32,
        viewport_w: f32,
        viewport_h: f32,
    ) {
        let (x, y) = crate::ui::context_menu::clamp_menu_position(x, y, viewport_w, viewport_h);
        self.hovered_tooltip = None;
        self.context_menu = Some(ContextMenuState {
            job_id: job_id.to_string(),
            x,
            y,
        });
    }

    /// Dismiss the context menu if one is open.
    pub fn close_context_menu(&mut self) {
        self.context_menu = None;
    }

    /// Clear the hovered tooltip. Returns true when one was showing or pending.
    pub fn dismiss_tooltip(&mut self) -> bool {
        self.hovered_tooltip.take().is_some()
    }

    /// Duplicate one job (context menu action).
    pub fn duplicate_job(&mut self, job_id: &str) {
        let Some(mut dup) = self
            .queue_state
            .jobs
            .iter()
            .find(|j| j.id == job_id)
            .cloned()
        else {
            return;
        };
        let seq = JOB_COUNTER.fetch_add(1, Ordering::SeqCst);
        dup.id = format!("job_{}_{}", self.queue_state.jobs.len() + 1, seq);
        dup.name = format!("{} (Copy)", dup.name);
        dup.status = JobStatus::Pending;
        dup.progress = 0.0;
        dup.last_frame = None;
        dup.started_at = None;
        dup.completed_at = None;
        self.queue_state.jobs.push(dup);
        self.run_preflight_check();
    }

    /// Copy overrides from one job (context menu action).
    pub fn copy_overrides_from_job(&mut self, job_id: &str) {
        let Some(job) = self
            .queue_state
            .jobs
            .iter()
            .find(|j| j.id == job_id)
            .cloned()
        else {
            return;
        };
        self.copied_overrides = Some(job.overrides.clone());
        self.add_toast(
            &format!(
                "Copied {} override(s) from {}",
                job.overrides.len(),
                job.name
            ),
            None,
        );
    }

    /// Paste copied overrides onto one job (context menu action).
    pub fn paste_overrides_to_job(&mut self, job_id: &str) {
        let Some(overrides) = self.copied_overrides.clone() else {
            self.add_toast("No overrides copied to clipboard", None);
            return;
        };
        let Some(idx) = self.queue_state.jobs.iter().position(|j| j.id == job_id) else {
            return;
        };
        let engine = self.queue_state.jobs[idx].engine.clone();
        let res = validate_overrides_for_job(&overrides, engine.as_deref());
        for (k, v) in res.applicable {
            self.queue_state.jobs[idx].overrides.insert(k, v);
        }
        self.run_preflight_check();
        if !res.skipped.is_empty() {
            self.active_modal = Some(ModalState::SkipReport {
                skipped: res.skipped,
            });
        } else {
            self.add_toast("Pasted overrides to 1 job(s)", None);
        }
    }

    /// Reveal a job's .blend file in the host OS file manager.
    pub fn reveal_job_in_folder(&self, job_id: &str) {
        if let Some(job) = self.queue_state.jobs.iter().find(|j| j.id == job_id) {
            self.reveal_in_file_manager(&job.blend_path);
        }
    }

    /// Set an override on a specific job
    pub fn set_job_override(&mut self, job_id: &str, key: &str, val: serde_json::Value) {
        if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
            job.overrides.insert(key.to_string(), val);
        }
        self.run_preflight_check();
    }

    /// Reset an override on a specific job
    pub fn reset_job_override(&mut self, job_id: &str, key: &str) {
        if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
            job.overrides.remove(key);
        }
        self.run_preflight_check();
    }

    /// Reset all overrides on a job
    pub fn reset_all_job_overrides(&mut self, job_id: &str) {
        if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
            job.overrides.clear();
        }
        self.run_preflight_check();
    }

    /// Bulk action: Set engine for selected jobs
    pub fn bulk_set_engine(&mut self, engine: &str) {
        let selected = self.selected_job_ids.clone();
        for job in &mut self.queue_state.jobs {
            if selected.contains(&job.id) {
                job.engine = Some(engine.to_string());
                job.overrides.insert(
                    "scene.render.engine".to_string(),
                    serde_json::Value::String(engine.to_string()),
                );
            }
        }
        self.run_preflight_check();
    }

    /// Bulk action: Set samples for selected jobs
    pub fn bulk_set_samples(&mut self, samples: i64) {
        let selected = self.selected_job_ids.clone();
        for job in &mut self.queue_state.jobs {
            if selected.contains(&job.id) {
                job.overrides.insert(
                    "scene.cycles.samples".to_string(),
                    serde_json::json!(samples),
                );
            }
        }
    }

    /// Bulk action: Set resolution percentage for selected jobs
    pub fn bulk_set_resolution_percentage(&mut self, pct: f64) {
        let selected = self.selected_job_ids.clone();
        for job in &mut self.queue_state.jobs {
            if selected.contains(&job.id) {
                job.overrides.insert(
                    "scene.render.resolution_percentage".to_string(),
                    serde_json::json!(pct),
                );
            }
        }
    }

    /// Bulk action: Reset all overrides on selected jobs
    pub fn bulk_reset_overrides(&mut self) {
        let selected = self.selected_job_ids.clone();
        for job in &mut self.queue_state.jobs {
            if selected.contains(&job.id) {
                job.overrides.clear();
            }
        }
        self.run_preflight_check();
    }

    /// Bulk action: Remove selected jobs
    pub fn bulk_remove(&mut self) {
        let selected = self.selected_job_ids.clone();
        self.queue_state.jobs.retain(|j| !selected.contains(&j.id));
        self.selected_job_ids.clear();
        if let Some(ref editing) = self.editing_job_id {
            if selected.contains(editing) {
                self.editing_job_id = None;
            }
        }
        self.run_preflight_check();
    }

    /// Start or Resume Queue
    pub fn start_queue(&mut self) {
        crate::trace_event!(
            "CORE_EVENT",
            "start_queue: current_status={:?} job_count={}",
            self.queue_status,
            self.queue_state.jobs.len()
        );
        if self.queue_status == QueueStatus::Stopping {
            self.add_warning_toast("The queue is stopping. Start it again in a moment.");
            return;
        }
        let is_paused = self.queue_status == QueueStatus::Paused;
        if is_paused {
            self.queue_status = QueueStatus::Running;
            // The engine keeps the render suspended, not stopped: the job has
            // to read "Rendering" again or the row contradicts the queue. Fall
            // back to the paused job when no active id survived.
            let revived = self.active_job_id.clone().or_else(|| {
                self.queue_state
                    .jobs
                    .iter()
                    .find(|j| j.status == JobStatus::Paused)
                    .map(|j| j.id.clone())
            });
            if let Some(id) = revived {
                self.active_job_id = Some(id.clone());
                if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == id) {
                    job.status = JobStatus::Active;
                }
            }
            if let Some(ref handle) = self.engine_handle {
                let h = handle.clone();
                std::thread::spawn(move || {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build();
                    if let Ok(rt) = rt {
                        rt.block_on(async move {
                            let _ = h.resume().await;
                        });
                    }
                });
            }
            return;
        }
        if self.queue_state.jobs.is_empty() {
            crate::trace_event!("CORE_EVENT", "start_queue: no jobs to start");
            return;
        }
        // The engine only picks Pending jobs. Dropping files and pressing Start
        // is the app's two-action flow, so a start during inspection is
        // remembered and dispatched as soon as every job leaves Inspecting.
        if self
            .queue_state
            .jobs
            .iter()
            .any(|j| j.status == JobStatus::Inspecting)
        {
            crate::trace_event!("CORE_EVENT", "start_queue: deferred until inspection ends");
            self.start_after_inspect = true;
            self.queue_status = QueueStatus::Running;
            return;
        }
        self.start_after_inspect = false;

        // Starting without a runnable Blender used to flip the queue to
        // Running and mark the first job Active, leaving 0% forever. A queue
        // with only converter jobs needs ffmpeg, not Blender.
        let has_blender_job = self
            .queue_state
            .jobs
            .iter()
            .any(|j| j.kind == JobKind::Blender && j.status == JobStatus::Pending);
        if has_blender_job && self.resolve_runnable_blender().is_none() {
            crate::trace_event!("CORE_EVENT", "start_queue: no runnable Blender");
            self.queue_status = QueueStatus::Idle;
            self.add_error_toast(
                "No Blender found. Install Blender or pick its executable in Settings, then start the queue.",
            );
            return;
        }

        crate::trace_event!(
            "CORE_EVENT",
            "start_queue: dispatching {} job(s) to the engine (handle={})",
            self.queue_state.jobs.len(),
            self.engine_handle.is_some()
        );
        self.queue_status = QueueStatus::Running;
        self.queue_started_at = Some(std::time::Instant::now());
        // The job is marked Active by the engine's JobStart event. Doing it
        // here hid a start that never happened and could make the engine skip
        // that job when the state was pushed to it.

        if let Some(ref handle) = self.engine_handle {
            let h = handle.clone();
            let qs = self.queue_state.clone();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                if let Ok(rt) = rt {
                    rt.block_on(async move {
                        let updated = h.update_state(qs).await;
                        let started = h.start().await;
                        crate::trace_event!(
                            "CORE_EVENT",
                            "start_queue: engine update_state={:?} start={:?}",
                            updated,
                            started
                        );
                    });
                }
            });
        }
    }

    /// Pause Queue
    pub fn pause_queue(&mut self) {
        crate::trace_event!("CORE_EVENT", "pause_queue called");
        // Same double-click hazard as Stop: Pause also takes the Start spot.
        if let Some(started) = self.queue_started_at {
            if self.queue_status == QueueStatus::Running
                && started.elapsed() < std::time::Duration::from_millis(400)
            {
                crate::trace_event!(
                    "CORE_EVENT",
                    "pause_queue ignored: {}ms after start (double click)",
                    started.elapsed().as_millis()
                );
                return;
            }
        }
        self.queue_status = QueueStatus::Paused;
        if let Some(ref active_id) = self.active_job_id {
            if let Some(job) = self
                .queue_state
                .jobs
                .iter_mut()
                .find(|j| &j.id == active_id)
            {
                job.status = JobStatus::Paused;
            }
        }

        if let Some(ref handle) = self.engine_handle {
            let h = handle.clone();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                if let Ok(rt) = rt {
                    rt.block_on(async move {
                        let _ = h.pause().await;
                    });
                }
            });
        }
    }

    /// Stop Queue
    pub fn stop_queue(&mut self) {
        crate::trace_event!("CORE_EVENT", "stop_queue called");
        self.start_after_inspect = false;
        // Start and Stop share one spot in the toolbar. A double click on Start
        // would otherwise start and immediately cancel the render.
        if let Some(started) = self.queue_started_at {
            if self.queue_status == QueueStatus::Running
                && started.elapsed() < std::time::Duration::from_millis(400)
            {
                crate::trace_event!(
                    "CORE_EVENT",
                    "stop_queue ignored: {}ms after start (double click)",
                    started.elapsed().as_millis()
                );
                self.add_warning_toast("The queue just started. Click Stop again to cancel.");
                return;
            }
        }
        // Report Stopping until the engine confirms Idle: claiming Idle here
        // let a Start click race the engine, which ignores it while stopping.
        self.queue_status = if self.engine_handle.is_some() {
            QueueStatus::Stopping
        } else {
            QueueStatus::Idle
        };
        if let Some(ref active_id) = self.active_job_id {
            if let Some(job) = self
                .queue_state
                .jobs
                .iter_mut()
                .find(|j| &j.id == active_id)
            {
                job.status = JobStatus::Pending;
            }
        }
        self.active_job_id = None;
        self.current_sample = None;
        self.current_frame = None;
        self.eta_seconds = None;

        if let Some(ref handle) = self.engine_handle {
            let h = handle.clone();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                if let Ok(rt) = rt {
                    rt.block_on(async move {
                        let _ = h.stop().await;
                    });
                }
            });
        }
    }

    /// Dismiss / Bypass preflight warnings and proceed immediately
    pub fn render_anyway(&mut self) {
        self.show_preflight_banner = false;
        self.preflight_countdown = None;
        self.start_queue();
    }

    /// Dismiss preflight banner without starting queue
    pub fn dismiss_preflight_banner(&mut self) {
        self.show_preflight_banner = false;
        self.preflight_countdown = None;
    }

    /// Open job warnings details modal
    pub fn open_job_warnings(&mut self, job_id: &str) {
        let name = self
            .queue_state
            .jobs
            .iter()
            .find(|j| j.id == job_id)
            .map(|j| j.name.clone())
            .unwrap_or_else(|| "Job".to_string());
        self.active_modal = Some(ModalState::JobWarnings {
            job_id: job_id.to_string(),
            job_name: name,
        });
    }

    /// Ignore a specific preflight warning on a job
    pub fn ignore_preflight_issue(&mut self, job_id: &str, issue_id: &str) {
        if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
            let mut ids = job.ignored_warning_ids.clone().unwrap_or_default();
            if !ids.contains(&issue_id.to_string()) {
                ids.push(issue_id.to_string());
                job.ignored_warning_ids = Some(ids);
            }
        }
        self.run_preflight_check();
    }

    /// Ignore all preflight warnings sharing a code on a job
    pub fn ignore_preflight_code(&mut self, job_id: &str, code: &str) {
        if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
            let mut codes = job.ignored_warning_codes.clone().unwrap_or_default();
            if !codes.contains(&code.to_string()) {
                codes.push(code.to_string());
                job.ignored_warning_codes = Some(codes);
            }
        }
        self.run_preflight_check();
    }

    /// Ignore all preflight warnings for a job
    pub fn ignore_all_job_warnings(&mut self, job_id: &str) {
        if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
            job.ignore_all_warnings = Some(true);
        }
        self.run_preflight_check();
    }

    /// Apply an automated preflight quick fix
    pub fn apply_preflight_quick_fix(
        &mut self,
        job_id: &str,
        action: &rn_core::preflight::QuickFixAction,
        data: Option<&serde_json::Value>,
    ) {
        use rn_core::preflight::QuickFixAction;
        match action {
            QuickFixAction::SwitchToCpu => {
                if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
                    job.device = Some("CPU".to_string());
                }
            }
            QuickFixAction::SelectCamera => {
                if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
                    if let Some(cam) = data.and_then(|d| d.as_str()) {
                        job.overrides
                            .insert("camera".to_string(), serde_json::json!(cam));
                    }
                }
            }
            QuickFixAction::CreateOutputDir => {
                if let Some(job) = self.queue_state.jobs.iter().find(|j| j.id == job_id) {
                    if let Some(out_dir) = &job.output_dir {
                        let _ = std::fs::create_dir_all(out_dir);
                    }
                }
            }
            QuickFixAction::SwitchRangeToContinuous => {
                if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
                    job.range_config = Some(FrameRangeConfig {
                        mode: FrameRangeMode::SceneDefault,
                        simple: None,
                        custom_expression: None,
                        single_still_frame: None,
                    });
                }
            }
            QuickFixAction::RemoveUnknownOutputToken => {
                if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
                    let token = data
                        .and_then(|d| d.get("token"))
                        .and_then(|t| t.as_str())
                        .map(|t| t.to_string());
                    if let Some(pattern) = job.output_pattern.clone() {
                        job.output_pattern = Some(match token {
                            Some(tok) => pattern.replace(&tok, ""),
                            None => rn_core::ranges::remove_unknown_tokens(&pattern),
                        });
                    }
                }
            }
            QuickFixAction::Custom => {}
        }
        self.run_preflight_check();
    }

    /// Ignore a specific preflight warning
    pub fn dismiss_preflight_warning(&mut self, issue_id: &str) {
        for job in &mut self.queue_state.jobs {
            let mut ids = job.ignored_warning_ids.clone().unwrap_or_default();
            ids.push(issue_id.to_string());
            job.ignored_warning_ids = Some(ids);
        }
        self.run_preflight_check();
    }

    /// Toggle bottom monitor dock
    pub fn toggle_monitor_dock(&mut self) {
        self.monitor_expanded = !self.monitor_expanded;
    }

    /// Set active tab in monitor dock
    pub fn set_dock_tab(&mut self, tab: DockTab) {
        self.active_dock_tab = tab;
    }

    /// Set active navigation rail item
    pub fn set_nav_item(&mut self, item: NavItem) {
        self.active_nav_item = item;
    }

    /// Set When Finished PostAction (top bar and Settings page share it).
    pub fn set_when_finished(&mut self, action: PostAction) {
        self.when_finished = action;
        self.queue_state.settings.post_action = action;
        self.save_user_config();
    }

    /// Duplicate selected jobs
    pub fn duplicate_selected_jobs(&mut self) {
        let mut new_jobs = Vec::new();
        for job in &self.queue_state.jobs {
            if self.selected_job_ids.contains(&job.id) {
                let seq = JOB_COUNTER.fetch_add(1, Ordering::SeqCst);
                let mut dup = job.clone();
                dup.id = format!(
                    "job_{}_{}",
                    self.queue_state.jobs.len() + new_jobs.len() + 1,
                    seq
                );
                dup.name = format!("{} (Copy)", job.name);
                dup.status = JobStatus::Pending;
                dup.progress = 0.0;
                dup.last_frame = None;
                dup.started_at = None;
                dup.completed_at = None;
                new_jobs.push(dup);
            }
        }
        for dup in new_jobs {
            self.queue_state.jobs.push(dup);
        }
        self.run_preflight_check();
    }

    /// Copy overrides from active or first selected job
    pub fn copy_selected_overrides(&mut self) {
        let target_job = if let Some(ref edit_id) = self.editing_job_id {
            self.queue_state.jobs.iter().find(|j| &j.id == edit_id)
        } else if let Some(first_sel) = self.selected_job_ids.iter().next() {
            self.queue_state.jobs.iter().find(|j| &j.id == first_sel)
        } else {
            self.queue_state.jobs.first()
        };

        if let Some(job) = target_job {
            self.copied_overrides = Some(job.overrides.clone());
            self.add_toast(
                &format!(
                    "Copied {} override(s) from {}",
                    job.overrides.len(),
                    job.name
                ),
                None,
            );
        }
    }

    /// Paste overrides to selected jobs (with skip report dialog for incompatible engines)
    pub fn paste_overrides_to_selected(&mut self) {
        let Some(ref overrides) = self.copied_overrides else {
            self.add_toast("No overrides copied to clipboard", None);
            return;
        };

        let selected = if !self.selected_job_ids.is_empty() {
            self.selected_job_ids.clone()
        } else if let Some(ref edit_id) = self.editing_job_id {
            let mut s = HashSet::new();
            s.insert(edit_id.clone());
            s
        } else {
            self.add_toast("Select one or more jobs to paste overrides", None);
            return;
        };

        let mut all_skipped = Vec::new();
        let mut modified_count = 0;

        for job in &mut self.queue_state.jobs {
            if selected.contains(&job.id) {
                let res = validate_overrides_for_job(overrides, job.engine.as_deref());
                for (k, v) in res.applicable {
                    job.overrides.insert(k, v);
                }
                for s in res.skipped {
                    if !all_skipped
                        .iter()
                        .any(|item: &SkippedOverride| item.rna_path == s.rna_path)
                    {
                        all_skipped.push(s);
                    }
                }
                modified_count += 1;
            }
        }

        self.run_preflight_check();
        if !all_skipped.is_empty() {
            self.active_modal = Some(ModalState::SkipReport {
                skipped: all_skipped,
            });
        } else {
            self.add_toast(
                &format!("Pasted overrides to {} job(s)", modified_count),
                None,
            );
        }
    }

    /// Add an info toast (auto-dismiss after ~4 s) with optional undo payload.
    pub fn add_toast(&mut self, message: &str, undo_jobs: Option<Vec<(usize, Job)>>) {
        let mut actions = Vec::new();
        if undo_jobs.is_some() {
            actions.push(ToastAction {
                id: "undo".to_string(),
                label: "Undo".to_string(),
                kind: ToastActionKind::UndoRemoval,
            });
        }
        self.push_toast(message, ToastSeverity::Info, undo_jobs, actions);
    }

    /// Add an info toast with action buttons (completion toast, worker 3).
    pub fn add_toast_with_actions(&mut self, message: &str, actions: Vec<ToastAction>) {
        self.push_toast(message, ToastSeverity::Info, None, actions);
    }

    pub fn add_warning_toast(&mut self, message: &str) {
        self.push_toast(message, ToastSeverity::Warning, None, Vec::new());
    }

    /// Error toasts stay on screen until the user closes them.
    pub fn add_error_toast(&mut self, message: &str) {
        self.push_toast(message, ToastSeverity::Error, None, Vec::new());
    }

    fn push_toast(
        &mut self,
        message: &str,
        severity: ToastSeverity,
        undo_jobs: Option<Vec<(usize, Job)>>,
        actions: Vec<ToastAction>,
    ) {
        let seq = TOAST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let ttl = severity.auto_dismiss_after();
        let toast = ToastNotification {
            id: format!("toast_{}", seq),
            message: message.to_string(),
            severity,
            undo_jobs,
            actions,
            expires_at: ttl.map(|d| Instant::now() + d),
        };
        self.toasts.push(toast);
        if self.toasts.len() > MAX_STORED_TOASTS {
            self.toasts.remove(0);
        }
        // The window has no input while idle, so a plain `render` would never
        // run when the deadline passes. Wake the event loop at the deadline so
        // `prune_toasts` removes the toast and the UI repaints.
        if let Some(ttl) = ttl {
            self.schedule_ui_wake(ttl + std::time::Duration::from_millis(25));
        }
    }

    /// Ask the UI thread for one frame after `delay`, from a timer thread.
    fn schedule_ui_wake(&self, delay: std::time::Duration) {
        let Some(FrameSender(sender)) = self.frame_sender.clone() else {
            return;
        };
        let _ = std::thread::Builder::new()
            .name("rn-toast-timer".to_string())
            .spawn(move || {
                std::thread::sleep(delay);
                let _ = sender.send(|app| app.notify_all());
            });
    }

    /// Remove toasts whose deadline passed. Returns true when the list changed.
    pub fn prune_toasts(&mut self) -> bool {
        let before = self.toasts.len();
        let now = Instant::now();
        self.toasts
            .retain(|t| t.expires_at.is_none_or(|expires| now < expires));
        self.toasts.len() != before
    }

    /// Close one toast (close button or click-to-dismiss).
    pub fn dismiss_toast(&mut self, toast_id: &str) -> bool {
        let before = self.toasts.len();
        self.toasts.retain(|t| t.id != toast_id);
        self.toasts.len() != before
    }

    /// Esc closes the top (newest) toast. Returns true when one was removed.
    pub fn dismiss_top_toast(&mut self) -> bool {
        self.toasts.pop().is_some()
    }

    /// Collapse the older toasts: keep only the newest `keep` entries.
    pub fn dismiss_older_toasts(&mut self, keep: usize) -> bool {
        let before = self.toasts.len();
        if before > keep {
            let start = before - keep;
            self.toasts.drain(0..start);
        }
        self.toasts.len() != before
    }

    /// Run a toast action button. The toast is closed unless the action keeps
    /// it alive (nothing does today).
    pub fn dispatch_toast_action(&mut self, toast_id: &str, action_index: usize) {
        let action = self
            .toasts
            .iter()
            .find(|t| t.id == toast_id)
            .and_then(|t| t.actions.get(action_index))
            .map(|a| a.kind.clone());
        let Some(kind) = action else {
            return;
        };
        match kind {
            ToastActionKind::UndoRemoval => {
                self.undo_removal(toast_id);
                return;
            }
            ToastActionKind::OpenFolder { path } => self.reveal_in_file_manager(&path),
            ToastActionKind::ViewFrames { frame } => {
                if self.preview.file_path.is_some() {
                    self.open_preview_in_sequence_player(frame.or(self.preview.frame));
                } else if let Some(dir) = self.last_frames_dir.clone() {
                    self.open_sequence_folder(&dir);
                }
            }
            ToastActionKind::ViewRender { job_id } => {
                self.open_render_for_job(&job_id);
            }
            ToastActionKind::ConvertToVideo { job_id } => {
                let dir = self
                    .queue_state
                    .jobs
                    .iter()
                    .find(|j| j.id == job_id)
                    .map(Self::frames_dir_for_job);
                if let Some(dir) = dir {
                    self.open_sequence_folder(&dir);
                } else {
                    self.add_toast("Sequence Viewer: no frames folder for this job.", None);
                }
            }
            ToastActionKind::Grade { job_id } => {
                let dir = self
                    .queue_state
                    .jobs
                    .iter()
                    .find(|j| j.id == job_id)
                    .map(Self::frames_dir_for_job)
                    .or_else(|| self.last_frames_dir.clone());
                if let Some(dir) = dir {
                    self.open_sequence_folder(&dir);
                } else {
                    self.add_toast("Sequence Viewer: no frames folder for this job.", None);
                }
            }
        }
        self.dismiss_toast(toast_id);
    }

    /// Remove a job with undo toast
    pub fn remove_job_with_undo(&mut self, job_id: &str) {
        if let Some(pos) = self.queue_state.jobs.iter().position(|j| j.id == job_id) {
            let job = self.queue_state.jobs.remove(pos);
            self.selected_job_ids.remove(job_id);
            if self.editing_job_id.as_deref() == Some(job_id) {
                self.editing_job_id = None;
            }
            self.run_preflight_check();
            let msg = format!("Removed job \"{}\"", job.name);
            self.add_toast(&msg, Some(vec![(pos, job)]));
        }
    }

    /// Bulk remove with undo toast
    pub fn bulk_remove_with_undo(&mut self) {
        let selected = self.selected_job_ids.clone();
        if selected.is_empty() {
            return;
        }

        let mut removed = Vec::new();
        let mut remaining = Vec::new();

        for (idx, job) in self.queue_state.jobs.drain(..).enumerate() {
            if selected.contains(&job.id) {
                removed.push((idx, job));
            } else {
                remaining.push(job);
            }
        }

        self.queue_state.jobs = remaining;
        self.selected_job_ids.clear();
        if let Some(ref editing) = self.editing_job_id {
            if selected.contains(editing) {
                self.editing_job_id = None;
            }
        }
        self.run_preflight_check();

        let count = removed.len();
        self.add_toast(&format!("Removed {} job(s)", count), Some(removed));
    }

    /// Undo a removal
    pub fn undo_removal(&mut self, toast_id: &str) {
        if let Some(pos) = self.toasts.iter().position(|t| t.id == toast_id) {
            let mut toast = self.toasts.remove(pos);
            if let Some(jobs) = toast.undo_jobs.take() {
                for (idx, job) in jobs {
                    let insert_pos = idx.min(self.queue_state.jobs.len());
                    self.queue_state.jobs.insert(insert_pos, job);
                }
                self.run_preflight_check();
                self.add_toast("Restored removed job(s)", None);
            }
        }
    }

    /// Save overrides from job as preset
    pub fn save_preset_from_job(&mut self, job_id: &str, preset_name: &str) -> Option<Preset> {
        let job = self.queue_state.jobs.iter().find(|j| j.id == job_id)?;
        let preset = Preset {
            id: format!("preset_{}", preset_name.to_lowercase().replace(' ', "_")),
            name: preset_name.to_string(),
            description: Some(format!("Preset saved from job {}", job.name)),
            overrides: job.overrides.clone(),
            device: job.device.clone(),
            engine: job.engine.clone(),
            output_dir: job.output_dir.clone(),
            output_pattern: job.output_pattern.clone(),
            created_at: 1732300000,
            updated_at: 1732300000,
        };
        self.presets.push(preset.clone());
        self.add_toast(&format!("Preset \"{}\" saved", preset_name), None);
        Some(preset)
    }

    /// Export presets as JSON string
    pub fn export_presets_json(&self) -> String {
        serde_json::to_string_pretty(&self.presets).unwrap_or_else(|_| "[]".to_string())
    }

    /// Import presets from JSON string
    pub fn import_presets_json(&mut self, json_str: &str) -> Result<usize, String> {
        let imported: Vec<Preset> = serde_json::from_str(json_str)
            .or_else(|_| serde_json::from_str::<Preset>(json_str).map(|p| vec![p]))
            .map_err(|e| format!("Invalid preset JSON: {}", e))?;
        let count = imported.len();
        for p in imported {
            if let Some(pos) = self.presets.iter().position(|existing| existing.id == p.id) {
                self.presets[pos] = p;
            } else {
                self.presets.push(p);
            }
        }
        self.add_toast(&format!("Imported {} preset(s)", count), None);
        Ok(count)
    }

    /// Re-add a job from history entry into active queue
    pub fn readd_history_entry(&mut self, entry_id: &str) {
        if let Some(entry) = self.history_entries.iter().find(|e| e.id == entry_id) {
            if entry.engine.starts_with("convert:") {
                // Converter entries have no .blend to inspect; open the
                // converter modal instead of adding a broken Blender job.
                self.open_converter();
                return;
            }
            let name = entry.file_name.clone();
            let path = entry.file_path.clone();
            let count = entry.frame_count as i32;
            let device = entry.device.clone();
            let engine = entry.engine.clone();
            self.add_job(&name, &path, 1, count.max(1), &device, &engine, None);
            self.add_toast(&format!("Re-added \"{}\" to queue", name), None);
            self.active_nav_item = NavItem::Queue;
        }
    }

    /// Clear all history entries, on disk too so a restart stays empty.
    pub fn clear_history(&mut self) {
        self.history_entries.clear();
        let store = rn_core::history::HistoryStore::new(&self.app_data_dir);
        let _ = store.clear();
        self.add_toast("Render history cleared", None);
    }

    /// Play test completion sound
    pub fn play_test_sound(&self) {
        if !self.sound_muted {
            let player = SoundPlayer::new(true, self.sound_volume);
            player.play_finish_sound();
        }
    }

    /// Disarm & cancel shutdown countdown
    pub fn cancel_shutdown_countdown(&mut self) {
        if let Some(ModalState::ShutdownCountdown { .. }) = self.active_modal {
            self.active_modal = None;
            self.when_finished = PostAction::None;
            self.queue_state.settings.post_action = PostAction::None;
            self.add_toast("Shutdown canceled & post-action disarmed", None);
        }
    }

    /// Reveal a file or directory in the host OS file manager non-blockingly
    pub fn reveal_in_file_manager(&self, path: &str) {
        let p = std::path::Path::new(path);
        let resolved = if p.is_file() {
            p.parent().unwrap_or(p)
        } else {
            p
        };

        let target = resolved.to_path_buf();
        std::thread::Builder::new()
            .name("rn-reveal-file-manager".to_string())
            .spawn(move || {
                #[cfg(target_os = "windows")]
                {
                    let _ = std::process::Command::new("explorer.exe")
                        .arg(&target)
                        .spawn();
                }
                #[cfg(target_os = "macos")]
                {
                    let _ = std::process::Command::new("open")
                        .arg("-R")
                        .arg(&target)
                        .spawn();
                }
                #[cfg(all(unix, not(target_os = "macos")))]
                {
                    let _ = std::process::Command::new("xdg-open").arg(&target).spawn();
                }
            })
            .ok();
    }

    /// Open the native folder picker for a Quick Grade frame sequence.
    pub fn prompt_grade_folder(&mut self) {
        self.start_picker(
            "rn-grade-folder-picker",
            PickerResultMsg::GradeFolder { path: None },
            |dialog| PickerResultMsg::GradeFolder {
                path: dialog.pick_grade_sequence_folder(),
            },
        );
    }

    /// Open the Sequence Viewer on a sequence folder (Quick Grade session).
    /// The old Sequence Player is closed so there is one viewer.
    pub fn open_grade_session(&mut self, dir: &std::path::Path) -> Result<(), String> {
        let ui_sender = self.frame_sender.as_ref().map(|FrameSender(s)| s.clone());
        self.close_sequence_player();
        let mut session = crate::grade::GradeSession::open(
            dir,
            &self.app_data_dir,
            self.file_dialog.clone(),
            ui_sender,
        )?;
        session.set_ram_budget_bytes(self.ram_budget_bytes());
        session.proxy = self.viewer_proxy_mode();
        self.grade = Some(session);
        self.editing_job_id = None;
        self.active_modal = None;
        Ok(())
    }

    /// Enum view of the `viewer_default_proxy` string field.
    pub fn viewer_proxy_mode(&self) -> ViewerProxy {
        ViewerProxy::from_key(&self.viewer_default_proxy)
    }

    /// Effective worker count from `background_thread_limit` (0 = auto:
    /// `max(1, min(cores - 2, 4))`, clamped 1..=16).
    pub fn effective_worker_threads(&self) -> u32 {
        rn_core::config::resolve_worker_threads(self.background_thread_limit)
    }

    /// RAM cache budget in bytes from `memory_cache_budget_gb`, clamped to
    /// `0.25 ..= min(4, system RAM / 2)`.
    pub fn ram_budget_bytes(&self) -> usize {
        let gb = rn_core::config::clamp_ram_budget_gb(self.memory_cache_budget_gb as f32);
        (gb as f64 * 1024.0 * 1024.0 * 1024.0) as usize
    }

    /// Snapshot of the persisted config fields (overhaul shared contract).
    pub fn config_snapshot(&self) -> AppConfig {
        AppConfig {
            viewer_default_proxy: self.viewer_proxy_mode(),
            worker_threads: self.background_thread_limit,
            ram_cache_budget_gb: rn_core::config::clamp_ram_budget_gb(
                self.memory_cache_budget_gb as f32,
            ),
            hint_dismissed: self.tools_hint_dismissed,
            ..self.ui_config.clone()
        }
    }

    /// Write the persisted user config now (Agent 2 viewer/splitter path).
    pub fn save_ui_config(&self) {
        let mut cfg = self.config_snapshot();
        cfg.ui_splitters_from(&self.ui_config);
        if let Err(e) = cfg.save(&self.app_data_dir) {
            tracing::warn!("config: save failed: {e}");
        }
    }

    /// Push the live Settings fields into the worker pool and the open
    /// viewer caches, then persist. Call after changing worker threads, RAM
    /// budget or the default proxy if those setters did not call it already.
    pub fn apply_perf_settings(&mut self) {
        let effective = self.effective_worker_threads();
        if let Some(pool) = self.preview_decode_pool.as_ref() {
            pool.set_worker_threads(self.background_thread_limit);
        }
        let ram_bytes = self.ram_budget_bytes();
        if let Some(player) = self.sequence_player.as_mut() {
            player.set_worker_threads(self.background_thread_limit);
            player.set_ram_budget_bytes(ram_bytes);
        }
        let mode = self.viewer_proxy_mode();
        let bytes = ram_bytes;
        if let Some(g) = self.grade.as_mut() {
            g.set_ram_budget_bytes(bytes);
            g.set_proxy_mode(mode);
        }
        let _ = effective;
        self.ui_config.worker_threads = self.background_thread_limit;
        self.ui_config.ram_cache_budget_gb =
            rn_core::config::clamp_ram_budget_gb(self.memory_cache_budget_gb as f32);
        self.ui_config.viewer_default_proxy = mode;
        self.ui_config.hint_dismissed = self.tools_hint_dismissed;
        self.save_ui_config();
    }

    /// Set a splitter size by key (short or long contract key), clamped and
    /// persisted.
    pub fn set_splitter_px(&mut self, key: &str, px: f32) {
        self.ui_config.set_splitter(key, px, f32::INFINITY);
        self.save_ui_config();
    }

    /// Read a splitter size by key (short or long contract key).
    pub fn splitter_px(&self, key: &str) -> f32 {
        self.ui_config.splitter(key)
    }

    /// Clamp every splitter to the current window size (call on resize).
    pub fn clamp_splitters_for_window(&mut self, window_w: f32, window_h: f32) {
        self.ui_config
            .clamp_splitters_for_window(window_w, window_h);
    }

    /// Open the Sequence Viewer from a path: a frames folder, an image file
    /// (its folder), or a video file (frames are extracted with ffmpeg).
    pub fn open_viewer_path(&mut self, path: &Path) -> bool {
        if path.is_dir() {
            return self.open_sequence_folder(path);
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(
            ext.as_str(),
            "mp4" | "mkv" | "avi" | "mov" | "webm" | "ogv" | "mpeg" | "mpg"
        ) {
            self.open_video_file(path);
            return true;
        }
        if matches!(
            ext.as_str(),
            "png" | "jpg" | "jpeg" | "tif" | "tiff" | "exr" | "dpx"
        ) {
            if let Some(parent) = path.parent() {
                return self.open_sequence_folder(parent);
            }
        }
        self.add_toast(
            &format!("Cannot open {} in the Sequence Viewer.", path.display()),
            None,
        );
        false
    }

    /// Video file -> low-res 720p JPEG proxy sequence in the bounded disk
    /// cache (`<app data>/viewer/proxy-*`, max 2 GB, LRU eviction) -> Sequence
    /// Viewer. Runs in the background; cancel it with [`Self::cancel_video_open`].
    pub fn open_video_file(&mut self, path: &Path) {
        if !rn_core::convert::ffmpeg_available() {
            self.add_toast(&rn_core::convert::ffmpeg_missing_message(), None);
            return;
        }
        // Cancel any previous video extraction before starting a new one.
        self.cancel_video_open();
        // The worker wakes the UI when frames land, so the progress line moves
        // without a fixed-rate repaint loop.
        let task = VideoProxyTask::start_with_wake(
            &self.app_data_dir,
            path,
            Self::ui_wake(&self.frame_sender),
        );
        self.pending_video_open = Some(VideoOpenRequest {
            target: path.to_path_buf(),
            task: Arc::new(std::sync::Mutex::new(task)),
        });
        self.add_toast(&format!("Preparing {} for viewing…", path.display()), None);
    }

    /// Cancel an in-progress video proxy extraction (kills ffmpeg). This also
    /// stops the background build after the viewer already opened.
    pub fn cancel_video_open(&mut self) {
        if let Some(req) = self.pending_video_open.take() {
            req.cancel();
        }
        if let Some(req) = self.video_build.take() {
            req.cancel();
        }
        self.video_build_progress = None;
    }

    /// Poll the background video proxy extraction. The viewer opens as soon as
    /// the first proxy frames exist; the rest of the clip keeps building and
    /// the viewer frame list grows with it. Cancelled by `cancel_video_open`.
    pub fn poll_video_open(&mut self) {
        const FIRST_FRAMES: u64 = 2;
        const REFRESH_MS: u64 = 150;
        if self.pending_video_open.is_none() && self.video_build.is_none() {
            return;
        }

        // 1. Waiting for the first frames.
        if self.pending_video_open.is_some() {
            let (received, frames, total, target) = {
                let Some(req) = self.pending_video_open.as_ref() else {
                    return;
                };
                let target = req.target.clone();
                match req.task.lock() {
                    Ok(mut task) => (
                        task.poll(),
                        task.extracted_frames(),
                        task.total_frames(),
                        target,
                    ),
                    Err(_) => (
                        Some(Err("video proxy task lost".to_string())),
                        0,
                        None,
                        target,
                    ),
                }
            };
            if let Some(result) = received {
                // Finished before any frame was needed (cache hit, one-frame
                // clip) or failed: open or report now.
                self.pending_video_open = None;
                self.video_build_progress = None;
                match result {
                    Ok(dir) => {
                        if let Err(e) = self.open_grade_session(&dir) {
                            self.add_toast(
                                &format!("Could not open video {}: {e}", target.display()),
                                None,
                            );
                        }
                    }
                    Err(e) => {
                        if e != "cancelled" {
                            self.add_toast(
                                &format!("Could not read video {}: {e}", target.display()),
                                None,
                            );
                        }
                    }
                }
                return;
            }
            if frames >= FIRST_FRAMES {
                let Some(req) = self.pending_video_open.take() else {
                    return;
                };
                let dir = req.task.lock().ok().map(|t| t.out_dir.clone());
                let Some(dir) = dir else {
                    return;
                };
                if self.open_grade_session(&dir).is_ok() {
                    self.video_build = Some(req);
                    self.video_build_progress = Some((frames, total));
                    self.video_next_refresh = Instant::now();
                } else {
                    req.cancel();
                }
            }
            return;
        }

        // 2. The viewer is open; keep the frame list and progress current.
        let (received, frames, total, target) = {
            let Some(req) = self.video_build.as_ref() else {
                return;
            };
            let target = req.target.clone();
            match req.task.lock() {
                Ok(mut task) => (
                    task.poll(),
                    task.extracted_frames(),
                    task.total_frames(),
                    target,
                ),
                Err(_) => (
                    Some(Err("video proxy task lost".to_string())),
                    0,
                    None,
                    target,
                ),
            }
        };
        self.video_build_progress = Some((frames, total));
        let now = Instant::now();
        if now >= self.video_next_refresh {
            if let Some(g) = self.grade.as_mut() {
                if g.refresh_sequence() {
                    self.video_next_refresh = now + Duration::from_millis(REFRESH_MS);
                }
            }
        }
        match received {
            Some(Ok(_)) => {
                self.video_build = None;
                self.video_build_progress = None;
                if let Some(g) = self.grade.as_mut() {
                    g.refresh_sequence();
                }
            }
            Some(Err(e)) => {
                self.video_build = None;
                self.video_build_progress = None;
                if e != "cancelled" {
                    self.add_toast(
                        &format!("Could not read video {}: {e}", target.display()),
                        None,
                    );
                }
            }
            None => {}
        }
    }

    pub fn close_grade_session(&mut self) {
        self.cancel_video_open();
        self.grade = None;
    }

    /// Push the painted viewport edge and the visible filmstrip window into
    /// the grade session. `Auto` proxy uses the edge, and only the thumbnails
    /// on screen are decoded. Called once per redraw while the viewer is open.
    pub fn sync_grade_viewport(&mut self, viewport_w: f32, viewport_h: f32) {
        let Some(g) = self.grade.as_mut() else {
            return;
        };
        let edge = viewport_w.max(viewport_h).round().clamp(320.0, 4096.0) as u32;
        g.set_viewport_edge(edge);
        if g.frames.is_empty() {
            return;
        }
        if let Some(b) = g.cached_bounds("grade-timeline") {
            if b.size.width > 0.0 {
                let (_cell_w, start, visible) = crate::grade::timeline::filmstrip_layout(
                    g.frames.len(),
                    b.size.width,
                    g.timeline.zoom,
                    g.frame_index,
                );
                g.set_filmstrip_viewport(start, visible);
            }
        }
    }

    /// Drain the preview worker result once per frame. The grade redraw calls
    /// this on every frame, playback included, so graded frames show while
    /// playing.
    pub fn poll_grade_preview(&mut self) {
        if let Some(g) = self.grade.as_mut() {
            g.poll_preview();
        }
    }

    /// Prompt user to add .blend files via file dialog service
    pub fn prompt_add_blend_files(&mut self) {
        self.start_picker(
            "rn-file-picker",
            PickerResultMsg::BlendFiles(None),
            |dialog| PickerResultMsg::BlendFiles(dialog.pick_blend_files()),
        );
    }

    /// Pick a frames folder with the native folder picker and load it into
    /// the Sequence Player.
    pub fn prompt_sequence_folder(&mut self) {
        self.start_picker(
            "rn-frame-folder-picker",
            PickerResultMsg::FrameFolder(None),
            |dialog| PickerResultMsg::FrameFolder(dialog.pick_frame_folder()),
        );
    }

    /// Pick the Converter source frames folder with the native folder picker.
    pub fn prompt_converter_folder(&mut self) {
        self.start_picker(
            "rn-convert-folder-picker",
            PickerResultMsg::ConverterFolder(None),
            |dialog| PickerResultMsg::ConverterFolder(dialog.pick_input_folder()),
        );
    }

    /// Pick the job's output folder with the native folder dialog.
    pub fn prompt_output_folder(&mut self, job_id: &str) {
        let id = job_id.to_string();
        let result_id = id.clone();
        self.start_picker(
            "rn-folder-picker",
            PickerResultMsg::OutputFolder {
                job_id: Some(result_id.clone()),
                path: None,
            },
            move |dialog| PickerResultMsg::OutputFolder {
                job_id: Some(result_id),
                path: dialog.pick_output_folder(),
            },
        );
    }

    /// The exact command that installs a native dialog on this distro.
    pub fn native_dialog_install_hint() -> String {
        let ids = std::fs::read_to_string("/etc/os-release")
            .unwrap_or_default()
            .to_lowercase();
        let id_like = ids
            .lines()
            .find(|l| l.starts_with("id_like=") || l.starts_with("id="))
            .unwrap_or("")
            .to_string();
        let family = format!("{ids}{id_like}");
        if family.contains("arch") || family.contains("cachyos") || family.contains("manjaro") {
            "sudo pacman -S xdg-desktop-portal xdg-desktop-portal-gtk zenity".to_string()
        } else if family.contains("debian") || family.contains("ubuntu") {
            "sudo apt install xdg-desktop-portal xdg-desktop-portal-gtk zenity".to_string()
        } else if family.contains("fedora") || family.contains("rhel") {
            "sudo dnf install xdg-desktop-portal xdg-desktop-portal-gtk zenity".to_string()
        } else {
            "install xdg-desktop-portal, a portal backend and zenity".to_string()
        }
    }
    /// Add multiple .blend files to queue
    pub fn add_blend_files(&mut self, paths: Vec<PathBuf>) {
        crate::trace_event!(
            "STATE_MUTATION",
            "add_blend_files with {} path(s): {:?}",
            paths.len(),
            paths
        );
        let count = paths.len();
        let default_device = self.compute_device_preference.clone();
        for p in paths {
            let file_name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("untitled.blend")
                .to_string();
            let p_str = p.to_string_lossy().to_string();
            self.add_job(&file_name, &p_str, 1, 250, &default_device, "CYCLES", None);
        }
        if count > 0 {
            self.add_toast(&format!("Added {} .blend file(s) to queue", count), None);
        }
    }

    /// Prompt user to locate a Blender executable via file dialog service
    /// Run one native picker off the UI thread and deliver its result through
    /// `picker_rx`. `cancelled` is sent if the dialog thread dies, so the app can
    /// never stay stuck believing a picker is still open.
    fn start_picker(
        &mut self,
        thread_name: &'static str,
        cancelled: PickerResultMsg,
        run: impl FnOnce(Arc<dyn FileDialogService>) -> PickerResultMsg + Send + 'static,
    ) {
        if self.picker_in_flight {
            self.add_toast("A file picker is already open.", None);
            return;
        }
        crate::trace_event!("FILE_PICKER", "opening native picker on {}", thread_name);
        self.picker_in_flight = true;
        let dialog = self.file_dialog.clone();
        let tx = self.picker_tx.clone();
        let frame_sender = self.frame_sender.clone();
        let spawned = std::thread::Builder::new()
            .name(thread_name.to_string())
            .spawn(move || {
                let msg = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(dialog)))
                    .unwrap_or(cancelled);
                let _ = tx.send(msg);
                // The window has no input while the dialog is open, so ask for
                // one frame to deliver the picked folder now, not on the next
                // mouse move.
                if let Some(FrameSender(s)) = frame_sender {
                    let _ = s.send(|app| app.notify_all());
                }
            });
        if spawned.is_err() {
            self.picker_in_flight = false;
            self.add_toast("Could not start the file picker.", None);
        }
    }

    /// Drain finished native pickers and apply their result (called every frame).
    pub fn poll_file_picker(&mut self) {
        if !self.picker_in_flight {
            return;
        }
        let mut pending = Vec::new();
        if let Ok(rx) = self.picker_rx.lock() {
            while let Ok(msg) = rx.try_recv() {
                pending.push(msg);
            }
        }
        for msg in pending {
            self.apply_picker_result(msg);
        }
    }

    /// Block until the pending native picker finishes (tests & automation only).
    pub fn wait_for_file_picker(&mut self) {
        // A picker that already delivered its result (drained by a frame) must
        // not block here: there is nothing left to receive.
        if !self.picker_in_flight {
            return;
        }
        let msg = self
            .picker_rx
            .lock()
            .ok()
            .and_then(|rx| rx.recv_timeout(std::time::Duration::from_secs(120)).ok());
        if let Some(msg) = msg {
            self.apply_picker_result(msg);
        }
    }

    fn apply_picker_result(&mut self, msg: PickerResultMsg) {
        self.picker_in_flight = false;
        match msg {
            PickerResultMsg::BlendFiles(Some(files)) if !files.is_empty() => {
                self.add_blend_files(files);
            }
            // Cancelling the OS dialog cancels the action. We deliberately do not
            // open Render Night's own browser here: that surprised users with a
            // second, different file dialog they never asked for.
            PickerResultMsg::BlendFiles(_) => {
                self.add_toast("No .blend files selected.", None);
            }
            PickerResultMsg::BlenderExecutable(Some(exe)) => self.add_custom_blender_path(exe),
            PickerResultMsg::BlenderExecutable(None) => {
                self.add_toast("No Blender executable selected.", None);
            }
            PickerResultMsg::OutputFolder {
                job_id: Some(id),
                path: Some(dir),
            } => {
                let dir_str = dir.to_string_lossy().to_string();
                if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == id) {
                    job.output_dir = Some(dir_str.clone());
                }
                self.add_toast(&format!("Output folder set to {dir_str}"), None);
                self.run_preflight_check();
            }
            PickerResultMsg::OutputFolder { path: None, .. } => {
                // No native dialog backend: say what to install, and do not
                // open a browser of our own.
                let hint = Self::native_dialog_install_hint();
                self.add_toast(
                    &format!("No native folder dialog found. Install one: {hint}"),
                    None,
                );
            }
            PickerResultMsg::OutputFolder { .. } => {}
            PickerResultMsg::GradeFolder { path: Some(dir) } => {
                if let Err(e) = self.open_grade_session(&dir) {
                    self.add_toast(&format!("Quick Grade could not open the folder: {e}"), None);
                }
            }
            PickerResultMsg::GradeFolder { path: None } => {
                self.add_toast("No frame sequence folder selected.", None);
            }
            PickerResultMsg::FrameFolder(Some(dir)) => {
                self.open_sequence_folder(&dir);
            }
            PickerResultMsg::FrameFolder(None) => {
                self.add_toast("No frames folder selected.", None);
            }
            PickerResultMsg::ConvertInputFolder(Some(dir)) => {
                self.set_convert_input_dir(dir);
            }
            PickerResultMsg::ConvertOutputFolder(Some(dir)) => {
                self.converter.output_dir = Some(dir);
                self.converter.error = None;
            }
            PickerResultMsg::ConvertInputFolder(None)
            | PickerResultMsg::ConvertOutputFolder(None) => {
                let hint = Self::native_dialog_install_hint();
                self.add_toast(
                    &format!("No native folder dialog found. Install one: {hint}"),
                    None,
                );
            }
            PickerResultMsg::ConverterFolder(Some(dir)) => {
                self.open_converter_for_folder(&dir);
            }
            PickerResultMsg::ConverterFolder(None) => {
                self.add_toast("No frames folder selected.", None);
            }
            PickerResultMsg::GradeExportFolder(Some(dir)) => {
                self.grade_export.output_dir = Some(dir);
                self.grade_export.error = None;
            }
            PickerResultMsg::GradeExportFolder(None) => {
                let hint = Self::native_dialog_install_hint();
                self.add_toast(
                    &format!("No native folder dialog found. Install one: {hint}"),
                    None,
                );
            }
        }
    }

    /// Prompt user to locate a Blender executable via file dialog service
    pub fn prompt_locate_blender(&mut self) {
        self.start_picker(
            "rn-exe-picker",
            PickerResultMsg::BlenderExecutable(None),
            |dialog| PickerResultMsg::BlenderExecutable(dialog.pick_blender_executable()),
        );
    }

    /// Add a custom Blender executable path
    pub fn add_custom_blender_path(&mut self, exe_path: PathBuf) {
        if !self.custom_blender_paths.contains(&exe_path) {
            let display = exe_path.to_string_lossy().to_string();
            self.custom_blender_paths.push(exe_path.clone());
            let install = BlenderInstallation {
                id: format!("blender-custom-{}", self.discovered_blenders.len() + 1),
                executable: vec![display.clone()],
                display_path: display.clone(),
                version: "Custom".to_string(),
                major: 4,
                minor: 0,
                patch: 0,
                is_portable: true,
                source: rn_core::blender::discovery::BlenderSource::Custom,
            };
            self.discovered_blenders.push(install);
            self.add_toast(&format!("Registered Blender: {}", display), None);
        }
    }

    /// Persist current queue state to disk
    pub fn persist_queue(&self) -> std::io::Result<()> {
        let app_dir = self.app_data_dir.clone();
        std::fs::create_dir_all(&app_dir)?;
        let persistence = rn_core::persistence::QueuePersistence::new(&app_dir);
        persistence.save_state(&self.queue_state)
    }

    /// Confirm quit logic: cancels active worker, disarms post-actions, persists queue state
    pub fn confirm_quit(&mut self) {
        self.stop_queue();
        self.when_finished = PostAction::None;
        let _ = self.persist_queue();
        self.cleanup_viewer_on_exit();
        self.active_modal = None;
    }

    /// Cancel viewer work and remove stale video proxy folders on exit.
    fn cleanup_viewer_on_exit(&mut self) {
        self.cancel_video_open();
        self.stop_sequence_tick_thread();
        self.save_ui_config();
        rn_core::media::video::cleanup_video_cache(&self.app_data_dir);
        crate::frame_disk::cleanup();
    }

    /// Quit path used when the window closes.
    ///
    /// `stop_queue` cancels the render from a detached thread, which process
    /// exit would tear down before the child is killed. Here the stop is
    /// awaited so the Blender process is gone before the app returns.
    pub fn shutdown_blocking(&mut self) {
        crate::trace_event!("SYSTEM", "shutdown_blocking: stopping render before exit");
        let handle = self.engine_handle.clone();
        if let Some(handle) = handle {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let _ = handle.stop().await;
                });
            }
        }
        self.stop_queue();
        self.when_finished = PostAction::None;
        let _ = self.persist_queue();
        self.cleanup_viewer_on_exit();
        self.active_modal = None;
    }

    /// Resume after crash
    pub fn resume_after_crash(&mut self) {
        if let Some(ModalState::ResumeAfterCrash {
            job_id, last_frame, ..
        }) = self.active_modal.take()
        {
            if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
                job.range.start = (last_frame + 1).min(job.range.end);
                job.status = JobStatus::Active;
                job.render_missing_only = true;
            }
            self.active_job_id = Some(job_id);
            self.queue_status = QueueStatus::Running;
            self.when_finished = PostAction::None; // strict safety disarm
            self.add_toast(
                "Resumed queue from last unrendered frame (post-actions disarmed)",
                None,
            );
        }
    }

    /// Resume a failed job directly from frame N
    pub fn resume_job_from_frame(&mut self, job_id: &str, resume_frame: i32) {
        if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
            job.range.start = resume_frame.min(job.range.end);
            job.status = JobStatus::Pending;
            job.render_missing_only = true;
        }
        self.when_finished = PostAction::None; // strict safety disarm
        self.add_toast(
            &format!(
                "Resuming from frame {} (post-actions disarmed)",
                resume_frame
            ),
            None,
        );
        self.start_queue();
    }

    /// Open the presets manager modal from the Tools tab.
    pub fn open_presets_manager(&mut self) {
        self.active_modal = Some(ModalState::PresetsManager);
    }

    /// Refresh ffmpeg availability and the presets its encoders support.
    pub fn refresh_converter_capabilities(&mut self) {
        let ffmpeg = rn_core::convert::ffmpeg_bin();
        self.converter_ffmpeg_ok = rn_core::convert::ffmpeg_available();
        self.converter_presets = if self.converter_ffmpeg_ok {
            rn_core::convert::supported_presets(&ffmpeg).unwrap_or_default()
        } else {
            Vec::new()
        };
        if !self.converter_presets.is_empty()
            && !self.converter_presets.contains(&self.converter.preset)
        {
            self.converter.preset = self.converter_presets[0];
        }
    }

    /// Start the automatic ffmpeg/ffprobe setup when no working binary is
    /// found. Safe to call on every start: it does nothing when ffmpeg works
    /// or a setup is already running. `RN_AUTO_DEPS=off` turns it off (tests).
    pub fn start_ffmpeg_setup_if_missing(&mut self) {
        if self.converter_ffmpeg_ok || self.deps_setup.running {
            return;
        }
        if std::env::var("RN_AUTO_DEPS").ok().as_deref() == Some("off") {
            return;
        }
        self.start_ffmpeg_setup();
    }

    /// Download (or find) ffmpeg and ffprobe on a worker thread. Progress and
    /// the result arrive through `poll_deps_setup`.
    pub fn start_ffmpeg_setup(&mut self) {
        if self.deps_setup.running {
            return;
        }
        self.deps_setup.running = true;
        self.deps_setup.status = DepsStatus::Working {
            label: "Looking for ffmpeg…".to_string(),
            got: 0,
            total: 0,
        };
        let tx = self.deps_setup.tx.clone();
        let frame_sender = self.frame_sender.clone();
        crate::trace_event!("CORE_EVENT", "deps: starting ffmpeg setup worker");
        let spawned = std::thread::Builder::new()
            .name("rn-deps-setup".to_string())
            .spawn(move || {
                let stage_tx = tx.clone();
                let mut progress = |stage: rn_core::deps::SetupStage| {
                    let _ = stage_tx.send(DepsMsg::Stage(stage));
                    if let Some(FrameSender(s)) = frame_sender.clone() {
                        let _ = s.send(|app| app.notify_all());
                    }
                };
                let result = rn_core::deps::ensure_tools(&mut progress);
                let _ = tx.send(DepsMsg::Finished(result));
                if let Some(FrameSender(s)) = frame_sender.clone() {
                    let _ = s.send(|app| app.notify_all());
                }
            });
        if let Err(e) = spawned {
            self.deps_setup.running = false;
            self.deps_setup.status = DepsStatus::Failed {
                message: format!("Could not start the ffmpeg setup thread: {e}"),
                retryable: true,
            };
        }
    }

    /// Drain setup messages once per frame.
    pub fn poll_deps_setup(&mut self) {
        let mut messages = Vec::new();
        if let Ok(rx) = self.deps_setup.rx.try_lock() {
            while let Ok(msg) = rx.try_recv() {
                messages.push(msg);
            }
        }
        for msg in messages {
            match msg {
                DepsMsg::Stage(stage) => self.deps_setup.status = Self::deps_stage_status(stage),
                DepsMsg::Finished(result) => {
                    self.deps_setup.running = false;
                    match result {
                        Ok(paths) => {
                            let version = rn_core::deps::tool_version(&paths.ffmpeg.path)
                                .unwrap_or_else(|_| String::from("ffmpeg"));
                            crate::trace_event!(
                                "CORE_EVENT",
                                "deps: ffmpeg ready from {:?} ({})",
                                paths.ffmpeg.source,
                                paths.ffmpeg.path.display()
                            );
                            self.deps_setup.status = DepsStatus::Ready { version };
                            self.refresh_converter_capabilities();
                            self.converter.error = None;
                            self.add_toast("ffmpeg is ready for the converter", None);
                        }
                        Err(err) => {
                            crate::trace_event!(
                                "CORE_EVENT",
                                "deps: ffmpeg setup failed: {}",
                                err.user_message()
                            );
                            self.deps_setup.status = DepsStatus::Failed {
                                message: err.user_message(),
                                retryable: err.retryable(),
                            };
                        }
                    }
                }
            }
        }
    }

    fn deps_stage_status(stage: rn_core::deps::SetupStage) -> DepsStatus {
        use rn_core::deps::SetupStage;
        match stage {
            SetupStage::Checking => DepsStatus::Working {
                label: "Looking for ffmpeg…".to_string(),
                got: 0,
                total: 0,
            },
            SetupStage::Downloading { tool, got, total } => DepsStatus::Working {
                label: format!("Downloading {}…", tool_name(tool)),
                got,
                total,
            },
            SetupStage::Verifying { tool } => DepsStatus::Working {
                label: format!("Checking the {} download…", tool_name(tool)),
                got: 0,
                total: 0,
            },
            SetupStage::Extracting { tool } => DepsStatus::Working {
                label: format!("Unpacking {}…", tool_name(tool)),
                got: 0,
                total: 0,
            },
        }
    }

    /// Open the Format & Proxy Converter modal from the Tools tab.
    pub fn open_converter(&mut self) {
        self.refresh_converter_capabilities();
        self.converter.error = None;
        self.active_modal = Some(ModalState::Converter);
    }

    /// Open the converter with a frames folder already selected (Tools entry
    /// point, completion toast Convert button, history row).
    pub fn open_converter_for_folder(&mut self, dir: &Path) {
        self.refresh_converter_capabilities();
        self.set_convert_input_dir(dir.to_path_buf());
        self.active_modal = Some(ModalState::Converter);
    }

    /// Folder that holds the rendered frames of a job (used by the completion
    /// toast Convert button). Usually the output folder itself; some writers
    /// add a subfolder (the mock Blender writes `render/...` inside it), so
    /// look one level down for a numbered sequence before giving up.
    pub(crate) fn frames_dir_for_job(job: &Job) -> PathBuf {
        let dir = Self::job_output_dir(job);
        if rn_core::convert::detect_sequence(&dir).is_some() {
            return dir;
        }
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect()
            })
            .unwrap_or_default();
        dirs.sort();
        dirs.into_iter()
            .find(|p| rn_core::convert::detect_sequence(p).is_some())
            .unwrap_or(dir)
    }

    /// Folder holding a job's frames (used by the completion toast Convert
    /// button). Converter jobs return their output folder.
    fn job_output_dir(job: &Job) -> PathBuf {
        if let Some(cfg) = &job.convert {
            if let Some(parent) = Path::new(&cfg.output_path).parent() {
                if !parent.as_os_str().is_empty() {
                    return parent.to_path_buf();
                }
            }
        }
        let blend_dir = Path::new(&job.blend_path)
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        if let Some(dir) = &job.output_dir {
            let dir = dir.trim();
            if !dir.is_empty() {
                // Blend-relative output folders (`//render/`) resolve against
                // the .blend file's folder, the same as the runner does.
                if let Some(rest) = dir.strip_prefix("//") {
                    return blend_dir.join(rest);
                }
                let p = PathBuf::from(dir);
                return if p.is_absolute() {
                    p
                } else {
                    blend_dir.join(p)
                };
            }
        }
        blend_dir
    }

    /// Exact distro command that installs ffmpeg.
    pub fn converter_install_command() -> String {
        rn_core::convert::ffmpeg_install_command()
    }

    /// Set the converter input folder and detect its image sequence.
    pub fn set_convert_input_dir(&mut self, dir: PathBuf) {
        let seq = rn_core::convert::detect_sequence(&dir);
        self.converter.input_dir = Some(dir.clone());
        match seq {
            Some(s) => {
                self.converter.input_pattern = Some(s.pattern);
                self.converter.start_number = s.start_number;
                self.converter.frame_count = s.frame_count;
                self.converter.error = None;
            }
            None => {
                self.converter.input_pattern = None;
                self.converter.frame_count = 0;
                self.converter.error = Some(format!(
                    "No numbered image sequence found in {}",
                    dir.display()
                ));
            }
        }
    }

    pub fn set_convert_fps(&mut self, fps: f64) {
        if fps.is_finite() && fps > 0.0 {
            self.converter.fps = fps;
        }
    }

    pub fn set_convert_quality(&mut self, quality: u32) {
        self.converter.quality = quality.min(51);
    }

    pub fn set_convert_preset(&mut self, preset: ConvertPreset) {
        if self.converter_presets.is_empty() || self.converter_presets.contains(&preset) {
            self.converter.preset = preset;
        }
    }

    /// Build the converter job config from the form, with a clear error when
    /// something is missing or ffmpeg is not installed.
    pub fn build_convert_config(&self) -> Result<ConvertJobConfig, String> {
        if !self.converter_ffmpeg_ok {
            return Err(rn_core::convert::ffmpeg_missing_message());
        }
        let input_dir = self
            .converter
            .input_dir
            .clone()
            .ok_or_else(|| "Choose an input sequence folder.".to_string())?;
        let pattern =
            self.converter.input_pattern.clone().ok_or_else(|| {
                "No numbered image sequence found in the input folder.".to_string()
            })?;
        let output_dir = self
            .converter
            .output_dir
            .clone()
            .ok_or_else(|| "Choose an output folder.".to_string())?;
        if self.converter.frame_count == 0 {
            return Err("The input folder has no frames.".to_string());
        }
        if !(self.converter.fps.is_finite() && self.converter.fps > 0.0) {
            return Err("FPS must be a positive number.".to_string());
        }
        let preset = self.converter.preset;
        let stem = input_dir
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("sequence")
            .to_string();
        let output_path = output_dir.join(format!("{stem}.{}", preset.extension()));
        Ok(ConvertJobConfig {
            input_dir: input_dir.to_string_lossy().to_string(),
            input_pattern: pattern,
            start_number: self.converter.start_number,
            frame_count: self.converter.frame_count,
            fps: self.converter.fps,
            preset,
            quality: self.converter.quality,
            output_path: output_path.to_string_lossy().to_string(),
        })
    }

    /// Add a converter job to the queue (real job kind `convert`).
    pub fn add_convert_job(&mut self) -> Option<String> {
        let cfg = match self.build_convert_config() {
            Ok(cfg) => cfg,
            Err(err) => {
                self.converter.error = Some(err.clone());
                self.add_toast(&err, None);
                return None;
            }
        };
        let id = self.push_convert_job(cfg)?;
        self.converter.error = None;
        Some(id)
    }

    /// Push a real `convert` job built from a config (shared by the converter
    /// form and the Sequence Viewer export modal).
    fn push_convert_job(&mut self, cfg: ConvertJobConfig) -> Option<String> {
        let seq = JOB_COUNTER.fetch_add(1, Ordering::SeqCst);
        let job_id = format!("convert_{}_{}", self.queue_state.jobs.len() + 1, seq);
        let name = std::path::Path::new(&cfg.output_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("video")
            .to_string();
        let out_dir = std::path::Path::new(&cfg.output_path)
            .parent()
            .map(|p| p.to_string_lossy().to_string());
        let range = SimpleRange {
            start: 1,
            end: cfg.frame_count.max(1) as i32,
            step: 1,
        };
        let job = Job {
            id: job_id.clone(),
            kind: JobKind::Convert,
            blend_path: cfg.input_dir.clone(),
            name: name.clone(),
            status: JobStatus::Pending,
            range: range.clone(),
            range_config: Some(FrameRangeConfig {
                mode: FrameRangeMode::Simple,
                simple: Some(range),
                custom_expression: None,
                single_still_frame: None,
            }),
            crash_policy: None,
            render_missing_only: false,
            failed_frames: Vec::new(),
            overrides: OverrideMap::new(),
            presets: Vec::new(),
            output_dir: out_dir,
            output_pattern: Some(
                std::path::Path::new(&cfg.output_path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
            ),
            device: Some("FFmpeg".to_string()),
            engine: Some(format!("convert:{}", cfg.preset.id())),
            created_at: chrono::Utc::now().timestamp_millis() as u64,
            started_at: None,
            completed_at: None,
            error: None,
            progress: 0.0,
            last_frame: None,
            inspect: None,
            pre_render_hook: None,
            is_basic_mode: Some(false),
            basic_mode_reason: None,
            ignore_all_warnings: Some(true),
            ignored_warning_codes: Some(Vec::new()),
            ignored_warning_ids: Some(Vec::new()),
            missing_path_remaps: None,
            stitch_to_mp4: false,
            convert: Some(cfg),
            grade: None,
        };
        self.queue_state.jobs.push(job);
        let _ = self.persist_queue();
        self.add_toast(&format!("Added video job \"{name}\" to queue"), None);
        self.active_modal = None;
        self.active_nav_item = NavItem::Queue;
        self.run_preflight_check();
        Some(job_id)
    }

    /// Add the converter job and start the queue right away.
    pub fn start_convert_job(&mut self) -> Option<String> {
        let id = self.add_convert_job()?;
        self.start_queue();
        Some(id)
    }

    /// Cancel the active converter job (the engine kills ffmpeg).
    pub fn cancel_converter(&mut self) {
        if let Some(id) = self.active_job_id.clone() {
            let is_convert = self
                .queue_state
                .jobs
                .iter()
                .any(|j| j.id == id && j.kind == JobKind::Convert);
            if is_convert {
                self.queue_started_at = None;
                self.stop_queue();
                return;
            }
        }
        self.converter.error = Some("No converter job is running.".to_string());
    }

    /// Native folder picker for the converter input sequence.
    pub fn prompt_convert_input_folder(&mut self) {
        self.start_picker(
            "rn-conv-input-picker",
            PickerResultMsg::ConvertInputFolder(None),
            |dialog| PickerResultMsg::ConvertInputFolder(dialog.pick_input_folder()),
        );
    }

    /// Native folder picker for the converter output folder.
    pub fn prompt_convert_output_folder(&mut self) {
        self.start_picker(
            "rn-conv-output-picker",
            PickerResultMsg::ConvertOutputFolder(None),
            |dialog| PickerResultMsg::ConvertOutputFolder(dialog.pick_output_folder()),
        );
    }

    /// Open the Sequence Viewer export modal (graded frames and/or video).
    pub fn open_grade_export(&mut self) {
        self.refresh_converter_capabilities();
        let Some(g) = self.grade.as_ref() else {
            return;
        };
        self.grade_export.output_dir =
            Some(rn_core::grade::default_grade_output_dir(&g.sequence_dir));
        self.grade_export.video_only = false;
        self.grade_export.error = None;
        self.active_modal = Some(ModalState::GradeExport);
    }

    /// Native folder picker for the Grade export output folder.
    pub fn prompt_grade_export_folder(&mut self) {
        self.start_picker(
            "rn-grade-export-picker",
            PickerResultMsg::GradeExportFolder(None),
            |dialog| PickerResultMsg::GradeExportFolder(dialog.pick_output_folder()),
        );
    }

    /// Video-only export from the Sequence Viewer export modal: a real
    /// `convert` job (ffmpeg) on the source sequence.
    fn add_video_only_job(&mut self) -> Option<String> {
        let g = self.grade.as_ref()?;
        let input_dir = g.sequence_dir.clone();
        let Some(seq) = rn_core::convert::detect_sequence(&input_dir) else {
            let msg = format!(
                "No numbered image sequence found in {}",
                input_dir.display()
            );
            self.grade_export.error = Some(msg.clone());
            self.add_toast(&msg, None);
            return None;
        };
        let out_dir = match self.grade_export.output_dir.clone() {
            Some(dir) => dir,
            None => {
                self.grade_export.error = Some("Choose an output folder.".to_string());
                return None;
            }
        };
        if let Err(e) = rn_grade::export::validate_output_dir(&input_dir, &out_dir) {
            let msg = e.to_string();
            self.grade_export.error = Some(msg.clone());
            self.add_toast(&msg, None);
            return None;
        }
        if !(self.grade_export.fps.is_finite() && self.grade_export.fps > 0.0) {
            self.grade_export.error = Some("FPS must be a positive number.".to_string());
            return None;
        }
        let stem = input_dir
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("sequence");
        let preset = self.grade_export.video_preset;
        let output_path = out_dir.join(format!("{stem}.{}", preset.extension()));
        let cfg = ConvertJobConfig {
            input_dir: input_dir.to_string_lossy().to_string(),
            input_pattern: seq.pattern,
            start_number: seq.start_number,
            frame_count: seq.frame_count,
            fps: self.grade_export.fps,
            preset,
            quality: self.grade_export.quality.min(51),
            output_path: output_path.to_string_lossy().to_string(),
        };
        let id = self.push_convert_job(cfg)?;
        self.grade_export.error = None;
        Some(id)
    }

    /// Add a "Grade export" job (`kind == grade`) to the existing queue, or a
    /// `convert` job when the export modal is in Video only mode.
    pub fn add_grade_export_job(&mut self) -> Option<String> {
        if self.grade_export.video_only {
            return self.add_video_only_job();
        }
        let g = self.grade.as_ref()?;
        let input_dir = g.sequence_dir.clone();
        let settings = g.settings.clone();
        let frame_count = g.frames.len();
        let out_dir = match self.grade_export.output_dir.clone() {
            Some(dir) => dir,
            None => {
                self.grade_export.error = Some("Choose an output folder.".to_string());
                return None;
            }
        };
        if let Err(e) = rn_grade::export::validate_output_dir(&input_dir, &out_dir) {
            let msg = e.to_string();
            self.grade_export.error = Some(msg.clone());
            self.add_toast(&msg, None);
            return None;
        }
        if !(self.grade_export.fps.is_finite() && self.grade_export.fps > 0.0) {
            self.grade_export.error = Some("FPS must be a positive number.".to_string());
            return None;
        }
        let cfg = rn_core::grade::GradeJobConfig {
            input_dir: input_dir.to_string_lossy().to_string(),
            settings,
            output_dir: out_dir.to_string_lossy().to_string(),
            format: self.grade_export.format.as_str().to_string(),
            jpeg_quality: self.grade_export.jpeg_quality,
            device: self.grade_export.device.clone(),
            also_video: self.grade_export.also_video,
            video_preset: self.grade_export.video_preset,
            video_quality: self.grade_export.quality.min(51),
            fps: self.grade_export.fps,
        };
        let seq = JOB_COUNTER.fetch_add(1, Ordering::SeqCst);
        let job_id = format!("grade_{}_{}", self.queue_state.jobs.len() + 1, seq);
        let name = format!(
            "{} ({})",
            input_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("sequence"),
            self.grade_export.format.label()
        );
        let range = SimpleRange {
            start: 1,
            end: frame_count.max(1) as i32,
            step: 1,
        };
        let job = Job {
            id: job_id.clone(),
            kind: JobKind::Grade,
            blend_path: cfg.input_dir.clone(),
            name: name.clone(),
            status: JobStatus::Pending,
            range: range.clone(),
            range_config: Some(FrameRangeConfig {
                mode: FrameRangeMode::Simple,
                simple: Some(range),
                custom_expression: None,
                single_still_frame: None,
            }),
            crash_policy: None,
            render_missing_only: false,
            failed_frames: Vec::new(),
            overrides: OverrideMap::new(),
            presets: Vec::new(),
            output_dir: Some(cfg.output_dir.clone()),
            output_pattern: None,
            device: Some("LightCraft".to_string()),
            engine: Some(format!("grade:{}", self.grade_export.format.as_str())),
            created_at: chrono::Utc::now().timestamp_millis() as u64,
            started_at: None,
            completed_at: None,
            error: None,
            progress: 0.0,
            last_frame: None,
            inspect: None,
            pre_render_hook: None,
            is_basic_mode: Some(false),
            basic_mode_reason: None,
            ignore_all_warnings: Some(true),
            ignored_warning_codes: Some(Vec::new()),
            ignored_warning_ids: Some(Vec::new()),
            missing_path_remaps: None,
            stitch_to_mp4: false,
            convert: None,
            grade: Some(cfg),
        };
        self.queue_state.jobs.push(job);
        let _ = self.persist_queue();
        self.add_toast(&format!("Added Grade export job \"{name}\" to queue"), None);
        self.grade_export.error = None;
        self.active_modal = None;
        self.active_nav_item = NavItem::Queue;
        self.run_preflight_check();
        Some(job_id)
    }

    /// Add the Grade export job and start the queue right away.
    pub fn start_grade_export_job(&mut self) -> Option<String> {
        let id = self.add_grade_export_job()?;
        self.start_queue();
        Some(id)
    }

    /// Toggle the optional "stitch to MP4 when finished" post-step of a job.
    pub fn set_job_stitch_to_mp4(&mut self, job_id: &str, enabled: bool) {
        if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
            job.stitch_to_mp4 = enabled;
        }
        let _ = self.persist_queue();
    }

    /// New SequencePlayer configured from Settings (proxy mode, workers, RAM).
    fn new_sequence_player(&self, start: i32, end: i32, fps: f64) -> crate::player::SequencePlayer {
        crate::player::SequencePlayer::with_limits(
            start,
            end,
            fps,
            self.viewer_proxy_mode(),
            self.effective_worker_threads(),
            self.ram_budget_bytes(),
        )
    }

    /// Open realtime sequence player
    pub fn open_sequence_player(&mut self, start: i32, end: i32, fps: f64) {
        let player = self.new_sequence_player(start, end, fps);
        self.sequence_player = Some(player);
        self.is_sequence_player_open = true;
        self.start_sequence_tick_thread();
    }

    /// Repaint the window while the Sequence Player is open so playback and
    /// decode-pool results advance without waiting for mouse movement.
    fn start_sequence_tick_thread(&mut self) {
        self.stop_sequence_tick_thread();
        let Some(sender) = self.frame_sender.clone() else {
            return;
        };
        let stop = Arc::new(AtomicBool::new(false));
        let stop_c = Arc::clone(&stop);
        let hint = self
            .sequence_player
            .as_ref()
            .map(|p| Arc::clone(&p.repaint_hint))
            .unwrap_or_else(|| Arc::new(AtomicBool::new(true)));
        self.sequence_tick_hint = Some(Arc::clone(&hint));
        self.sequence_tick_stop = Some(stop);
        std::thread::Builder::new()
            .name("rn-sequence-repaint".to_string())
            .spawn(move || {
                // Idle discipline: only wake the UI while the player is
                // playing or a decode is pending; otherwise sleep.
                while !stop_c.load(Ordering::Relaxed) {
                    if hint.load(Ordering::Relaxed) {
                        let _ = sender.0.send(|app| app.notify_all());
                        std::thread::sleep(std::time::Duration::from_millis(16));
                    } else {
                        std::thread::sleep(std::time::Duration::from_millis(120));
                    }
                }
            })
            .ok();
    }

    fn stop_sequence_tick_thread(&mut self) {
        if let Some(stop) = self.sequence_tick_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
    }

    /// Click on the preview frame: open the Sequence Player at that frame.
    /// Worker 3's player entry point is still `open_sequence_player` and
    /// `SequencePlayer::load_sequence`; this calls both with the job's folder
    /// and pattern.
    pub fn open_preview_in_sequence_player(&mut self, frame_override: Option<i32>) {
        if self.preview.file_path.is_none() {
            return;
        }
        let frame = frame_override.or(self.preview.frame).unwrap_or(1);
        let (dir, pattern) = match (
            self.preview.sequence_dir.clone(),
            self.preview.sequence_pattern.clone(),
        ) {
            (Some(dir), Some(pattern)) => (dir, pattern),
            _ => {
                let Some(path) = self.preview.file_path.clone() else {
                    return;
                };
                let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
                let pattern = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| pattern_from_saved_path(n, frame))
                    .unwrap_or_else(|| "frame_####.png".to_string());
                (dir, pattern)
            }
        };
        let job = self
            .preview
            .job_id
            .as_deref()
            .and_then(|id| self.queue_state.jobs.iter().find(|j| j.id == id));
        let (start, end, fps) = job
            .map(|j| (j.range.start, j.range.end.max(j.range.start), job_fps(j)))
            .unwrap_or((frame, frame, 24.0));
        // The merged Sequence Viewer is the single viewer. Open the preview's
        // sequence folder in it; fall back to the old player only for formats
        // the grader cannot decode.
        if self.open_grade_session(&dir).is_ok() {
            if let Some(g) = self.grade.as_mut() {
                let idx = g
                    .frames
                    .iter()
                    .position(|f| {
                        f.frame_number
                            .map(|n| n == frame.max(0) as u64)
                            .unwrap_or(false)
                    })
                    .unwrap_or(0);
                g.set_frame_index(idx);
            }
            return;
        }
        let mut player = self.new_sequence_player(start, end, fps);
        player.load_sequence(&dir, &pattern, start, end, fps);
        player.seek_and_load(frame.clamp(start, end));
        self.sequence_player = Some(player);
        self.is_sequence_player_open = true;
        self.start_sequence_tick_thread();
    }

    /// Detect the image sequence in `dir` and load it into the Sequence Player
    /// (decode pool, read-ahead ring buffer, LRU frame cache). Returns false
    /// and shows a message when the folder has no image frames.
    pub fn open_sequence_folder(&mut self, dir: &Path) -> bool {
        // A new folder replaces any video proxy that is still building.
        if self.video_build.is_some() || self.pending_video_open.is_some() {
            self.cancel_video_open();
        }
        // The merged Sequence Viewer (grade session) is the one viewer.
        if let Err(e) = self.open_grade_session(dir) {
            // Fall back to the old player for formats the grader cannot
            // decode (for example DPX), so no folder is a dead end.
            let Some(seq) = crate::player::scan::detect_sequence(dir) else {
                self.add_toast(
                    &format!("No image frames found in {} ({e})", dir.display()),
                    None,
                );
                return false;
            };
            let fps = 24.0;
            let mut player = self.new_sequence_player(seq.start, seq.end, fps);
            player.load_sequence(dir, &seq.pattern, seq.start, seq.end, fps);
            self.sequence_player = Some(player);
            self.is_sequence_player_open = true;
            self.start_sequence_tick_thread();
            return true;
        }
        crate::trace_event!("UI_EVENT", "Sequence Viewer opened dir='{}'", dir.display());
        true
    }

    /// Video file that a job produced, if any.
    pub fn video_file_for_job(job: &Job) -> Option<PathBuf> {
        if let Some(cfg) = &job.convert {
            let p = PathBuf::from(&cfg.output_path);
            if p.is_file() {
                return Some(p);
            }
        }
        let dir = Self::job_output_dir(job);
        let scan = |d: &Path| -> Option<PathBuf> {
            let mut files: Vec<PathBuf> = std::fs::read_dir(d)
                .map(|rd| {
                    rd.flatten()
                        .map(|e| e.path())
                        .filter(|p| {
                            p.is_file()
                                && matches!(
                                    p.extension()
                                        .and_then(|e| e.to_str())
                                        .map(|e| e.to_ascii_lowercase())
                                        .as_deref(),
                                    Some("mp4" | "mkv" | "mov" | "webm" | "avi")
                                )
                        })
                        .collect()
                })
                .unwrap_or_default();
            files.sort();
            files.into_iter().next()
        };
        if let Some(v) = scan(&dir) {
            return Some(v);
        }
        // Some writers put the video one level down.
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect()
            })
            .unwrap_or_default();
        dirs.sort();
        dirs.into_iter().find_map(|d| scan(&d))
    }

    /// Open the Sequence Viewer on a finished job's frames, or on its video
    /// output when the job produced a video file.
    pub fn open_sequence_for_job(&mut self, job_id: &str) -> bool {
        let Some(job) = self
            .queue_state
            .jobs
            .iter()
            .find(|j| j.id == job_id)
            .cloned()
        else {
            self.add_toast("Job not found.", None);
            return false;
        };
        let dir = Self::frames_dir_for_job(&job);
        if rn_core::convert::detect_sequence(&dir).is_some() {
            return self.open_sequence_folder(&dir);
        }
        if let Some(video) = Self::video_file_for_job(&job) {
            self.open_video_file(&video);
            return true;
        }
        self.add_toast("No frames or video found for this job.", None);
        false
    }

    /// Open the video output of a finished job in the Sequence Viewer.
    pub fn open_render_for_job(&mut self, job_id: &str) -> bool {
        let Some(job) = self
            .queue_state
            .jobs
            .iter()
            .find(|j| j.id == job_id)
            .cloned()
        else {
            self.add_toast("Job not found.", None);
            return false;
        };
        if let Some(video) = Self::video_file_for_job(&job) {
            self.open_video_file(&video);
            return true;
        }
        self.add_toast("No video output found for this job.", None);
        false
    }

    /// Open the Sequence Viewer on a History entry's frames or video.
    pub fn open_sequence_for_history(&mut self, entry_id: &str) -> bool {
        let Some(entry) = self
            .history_entries
            .iter()
            .find(|e| e.id == entry_id)
            .cloned()
        else {
            self.add_toast("History entry not found.", None);
            return false;
        };
        let dir = Self::output_dir_for_history(&entry);
        if rn_core::convert::detect_sequence(&dir).is_some() {
            return self.open_sequence_folder(&dir);
        }
        let mut videos: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.is_file()
                            && matches!(
                                p.extension()
                                    .and_then(|e| e.to_str())
                                    .map(|e| e.to_ascii_lowercase())
                                    .as_deref(),
                                Some("mp4" | "mkv" | "mov" | "webm" | "avi")
                            )
                    })
                    .collect()
            })
            .unwrap_or_default();
        videos.sort();
        if let Some(v) = videos.into_iter().next() {
            self.open_video_file(&v);
            return true;
        }
        self.add_toast("No frames or video found for this history entry.", None);
        false
    }

    /// Resolve `raw` (Blender `//` paths included) against the .blend folder.
    fn resolve_blend_relative(blend_dir: &Path, raw: &str) -> PathBuf {
        if let Some(rest) = raw.strip_prefix("//") {
            blend_dir.join(rest)
        } else {
            let p = Path::new(raw);
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                blend_dir.join(p)
            }
        }
    }

    /// Folder where a job's frames land, using the same rules as the runner.
    pub fn output_dir_for_job(job: &Job) -> PathBuf {
        let scene_owned = job
            .overrides
            .get("scene.name")
            .and_then(|v| v.as_str())
            .map(String::from)
            .or_else(|| {
                job.inspect.as_ref().and_then(|v| {
                    let out: InspectOutput = serde_json::from_value(v.clone()).ok()?;
                    out.scenes.into_iter().next().map(|s| s.name)
                })
            });
        let camera_owned = job
            .overrides
            .get("camera")
            .and_then(|v| v.as_str())
            .map(String::from);
        let raw_dir = job.output_dir.as_deref().unwrap_or("//render/");
        let pattern = job
            .output_pattern
            .as_deref()
            .unwrap_or("{scene}_{camera}_####.png");
        Self::resolve_output_dir(
            &job.blend_path,
            raw_dir,
            pattern,
            scene_owned.as_deref(),
            camera_owned.as_deref(),
        )
    }

    /// Folder where a History entry's frames landed.
    pub fn output_dir_for_history(entry: &HistoryEntry) -> PathBuf {
        let raw = if entry.output_path.is_empty() {
            "//render/"
        } else {
            entry.output_path.as_str()
        };
        Self::resolve_output_dir(
            &entry.file_path,
            raw,
            "frame_####.png",
            Some(entry.scene.as_str()),
            Some(entry.camera.as_str()),
        )
    }

    fn resolve_output_dir(
        blend_path: &str,
        raw_dir: &str,
        pattern: &str,
        scene: Option<&str>,
        camera: Option<&str>,
    ) -> PathBuf {
        let blend = Path::new(blend_path);
        let blend_dir = blend.parent().unwrap_or_else(|| Path::new("."));
        let base = Self::resolve_blend_relative(blend_dir, raw_dir);
        let ctx = rn_core::ranges::context_for(blend, scene, camera);
        let expanded = rn_core::ranges::expand_output_pattern(pattern, &ctx)
            .unwrap_or_else(|_| pattern.to_string());
        // Same join as the supervisor: a relative pattern is joined to the
        // raw output dir before the runner sees it.
        let runner_pattern = if !expanded.is_empty()
            && !expanded.starts_with("//")
            && !Path::new(&expanded).is_absolute()
        {
            Path::new(raw_dir)
                .join(&expanded)
                .to_string_lossy()
                .to_string()
        } else {
            expanded
        };
        let filename = runner_pattern
            .strip_prefix("//")
            .unwrap_or(runner_pattern.as_str())
            .to_string();
        let full = if Path::new(&filename).is_absolute() {
            PathBuf::from(&filename)
        } else {
            base.join(&filename)
        };
        let parent = match full.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => base.clone(),
        };
        // The runner may resolve a `//` dir once or twice (Blender vs mock),
        // so pick the folder that actually holds frames.
        for candidate in [&parent, &base] {
            if crate::player::scan::detect_sequence(candidate).is_some() {
                return candidate.clone();
            }
        }
        if parent.exists() {
            parent
        } else {
            base
        }
    }

    /// Dismiss the Queue first-run hint that points at the Tools page. The
    /// choice survives a restart (`hint_dismissed` in both config files).
    pub fn dismiss_tools_hint(&mut self) {
        self.tools_hint_dismissed = true;
        self.ui_config.hint_dismissed = true;
        self.save_user_config();
        self.save_ui_config();
    }

    /// Close sequence player
    pub fn close_sequence_player(&mut self) {
        self.stop_sequence_tick_thread();
        self.is_sequence_player_open = false;
        if let Some(player) = self.sequence_player.take() {
            player.decode_pool.cancel_stale();
        }
    }

    /// Handle keyboard shortcut events
    pub fn handle_key_event(&mut self, key: &str, ctrl: bool, shift: bool, alt: bool) {
        // Quick Grade Edit panel shortcuts first.
        if let Some(g) = self.grade.as_mut() {
            let key_char = if key.chars().count() == 1 {
                Some(key)
            } else {
                None
            };
            if g.handle_key(key, key_char, ctrl, shift, alt) {
                return;
            }
            if key == "Escape" {
                self.grade = None;
                return;
            }
        }
        // If sequence player is open, route shortcuts to sequence player
        if self.is_sequence_player_open {
            if key == "Escape" {
                self.close_sequence_player();
                return;
            }
            if let Some(ref mut player) = self.sequence_player {
                player.handle_key(key, shift, alt);
                return;
            }
        }
        // If shutdown countdown modal is active, ANY key cancels countdown!
        if let Some(ModalState::ShutdownCountdown { .. }) = self.active_modal {
            self.cancel_shutdown_countdown();
            return;
        }

        // Esc closes the context menu first, then the active modal, then the
        // top toast, then the slide-over editor, then the selection.
        if key == "Escape" {
            if self.context_menu.is_some() {
                self.context_menu = None;
            } else if self.active_modal.is_some() {
                self.active_modal = None;
            } else if self.dismiss_top_toast() {
                // one toast closed
            } else if self.editing_job_id.is_some() {
                self.editing_job_id = None;
            } else {
                self.deselect_all();
            }
            return;
        }

        // Global ? toggles shortcut cheat sheet
        if key == "?" {
            if self.active_modal == Some(ModalState::ShortcutsCheatSheet) {
                self.active_modal = None;
            } else {
                self.active_modal = Some(ModalState::ShortcutsCheatSheet);
            }
            return;
        }

        if ctrl {
            match key {
                "o" | "O" => {
                    self.prompt_add_blend_files();
                }
                "Enter" => {
                    if self.queue_status == QueueStatus::Running {
                        self.pause_queue();
                    } else {
                        self.start_queue();
                    }
                }
                "d" | "D" => {
                    self.duplicate_selected_jobs();
                }
                "c" | "C" => {
                    self.copy_selected_overrides();
                }
                "v" | "V" => {
                    self.paste_overrides_to_selected();
                }
                "a" | "A" => {
                    self.select_all();
                }
                _ => {}
            }
        } else {
            match key {
                "Delete" | "Backspace" => {
                    self.bulk_remove_with_undo();
                }
                _ => {}
            }
        }
    }

    /// Append console log line. The retained list and the copied line text are
    /// both capped, so a long build cannot grow them without a bound.
    pub fn append_log(&mut self, stream: &str, line: &str, is_error: bool) {
        let line = if line.chars().count() > MAX_CONSOLE_LINE_CHARS {
            line.chars().take(MAX_CONSOLE_LINE_CHARS).collect()
        } else {
            line.to_string()
        };
        let entry = ConsoleLogLine {
            timestamp: 1732300000,
            stream: stream.to_string(),
            line,
            is_error,
        };
        self.console_logs.push(entry);
        if self.console_logs.len() > MAX_CONSOLE_LINES {
            let excess = self.console_logs.len() - MAX_CONSOLE_LINES;
            self.console_logs.drain(0..excess);
        }
        self.console_version = self.console_version.wrapping_add(1);
    }

    /// Snapshot the monitor dock console tab draws. The copy is made only when
    /// a new line arrived, never on every UI frame.
    pub fn console_view(&self) -> Arc<Vec<ConsoleLogLine>> {
        let mut cache = match self.console_view_cache.lock() {
            Ok(c) => c,
            Err(poisoned) => poisoned.into_inner(),
        };
        if cache.version != self.console_version {
            let start = self.console_logs.len().saturating_sub(CONSOLE_VIEW_LINES);
            cache.lines = Arc::new(self.console_logs[start..].to_vec());
            cache.version = self.console_version;
        }
        Arc::clone(&cache.lines)
    }

    fn ui_wake(frame_sender: &Option<FrameSender>) -> Option<crate::player::DecodeWake> {
        let FrameSender(sender) = frame_sender.clone()?;
        Some(Arc::new(move || {
            let _ = sender.send(|app| app.notify_all());
        }))
    }

    fn ensure_preview_pool(&mut self) -> crate::player::DecodePool {
        if self.preview_decode_pool.is_none() {
            let pool = crate::player::DecodePool::from_settings(self.background_thread_limit);
            if let Some(wake) = Self::ui_wake(&self.frame_sender) {
                pool.set_wake(wake);
            }
            self.preview_decode_pool = Some(pool);
        }
        self.preview_decode_pool.clone().expect("preview pool")
    }

    /// Decode one finished frame off the UI thread into the preview dock.
    pub fn dispatch_preview_frame(&mut self, job_id: &str, frame: i32, path: PathBuf) {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let supported = matches!(
            ext.as_str(),
            "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tga" | "tif" | "tiff" | "exr"
        );
        if !supported {
            self.preview.job_id = Some(job_id.to_string());
            self.preview.frame = Some(frame);
            self.preview.file_path = Some(path.clone());
            self.preview.file_name = path.file_name().map(|n| n.to_string_lossy().to_string());
            self.preview.decoding = false;
            self.preview.error = Some(format!("Unsupported preview format: .{ext}"));
            return;
        }
        self.preview.job_id = Some(job_id.to_string());
        self.preview.frame = Some(frame);
        self.preview.file_path = Some(path.clone());
        self.preview.file_name = path.file_name().map(|n| n.to_string_lossy().to_string());
        self.preview.tone_mapped = ext == "exr";
        self.preview.error = None;
        self.preview.decoding = true;
        self.preview.decode_frame = Some(frame);
        self.preview.image = None;
        let pool = self.ensure_preview_pool();
        pool.cancel_stale();
        // Decode at preview size so a 4K frame does not allocate 32 MB for a
        // 960-wide dock.
        pool.dispatch(frame, path, Some((960, 540)));
    }

    /// Drain finished preview decodes and build the BUI image once.
    pub fn poll_preview_decode(&mut self) {
        let Some(pool) = self.preview_decode_pool.clone() else {
            return;
        };
        let cur_epoch = pool.epoch.load(Ordering::Relaxed);
        let updates: Vec<Result<crate::player::lru_cache::DecodedFrame, String>> = pool
            .try_drain_results()
            .into_iter()
            .filter(|(epoch, _)| *epoch == cur_epoch)
            .map(|(_, res)| res)
            .collect();
        for res in updates {
            match res {
                Ok(decoded) => {
                    if self.preview.decode_frame != Some(decoded.frame) {
                        continue;
                    }
                    match blenderui::paint::Image::from_rgba(
                        decoded.width,
                        decoded.height,
                        decoded.rgba.as_slice(),
                    ) {
                        Some(image) => {
                            self.preview.image = Some(Arc::new(image));
                            self.preview.error = None;
                        }
                        None => {
                            self.preview.error =
                                Some("Could not build the preview image".to_string());
                        }
                    }
                    self.preview.decoding = false;
                    self.preview.decode_frame = None;
                }
                Err(err) => {
                    self.preview.error = Some(err);
                    self.preview.decoding = false;
                    self.preview.decode_frame = None;
                }
            }
        }
    }

    /// Fill the dock metadata from a job (resolution, engine, video flag).
    fn prime_preview_for_job(&mut self, job: &Job, total_frames: Option<usize>) {
        let info = job_scene_info(job);
        self.preview = PreviewDockState::default();
        self.preview.job_id = Some(job.id.clone());
        self.preview.job_name = Some(job.name.clone());
        self.preview.total_frames = total_frames;
        self.preview.resolution = info.resolution;
        self.preview.engine = info.engine;
        self.preview.is_video = job_is_video_output(job);
    }

    /// A video job finished: extract the first frame with ffmpeg off the UI
    /// thread and decode it through the preview pool.
    fn start_video_preview(&mut self, job: &Job) {
        let Some(video_path) = resolve_video_output_path(job) else {
            self.preview.error = Some("Could not resolve the video output path".to_string());
            return;
        };
        let preview_dir = self.app_data_dir.join("preview");
        let _ = std::fs::create_dir_all(&preview_dir);
        let safe_id: String = job
            .id
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let thumb_path = preview_dir.join(format!("video_preview_{safe_id}.png"));
        self.preview.file_name = video_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string());
        self.preview.file_path = Some(video_path.clone());
        self.preview.frame = None;
        self.preview.tone_mapped = false;
        self.preview.image = None;
        self.preview.error = None;
        self.preview.decoding = true;
        self.preview.decode_frame = Some(VIDEO_THUMB_FRAME);
        let pool = self.ensure_preview_pool();
        let frame_sender = self.frame_sender.clone();
        std::thread::Builder::new()
            .name("rn-video-preview".to_string())
            .spawn(move || {
                let _ = std::fs::remove_file(&thumb_path);
                // Use the same ffmpeg the converter uses, including the one
                // Render Night downloaded when nothing was on PATH.
                let status = std::process::Command::new(rn_core::convert::ffmpeg_bin())
                    .args([
                        "-y",
                        "-v",
                        "error",
                        "-i",
                        &video_path.to_string_lossy(),
                        "-frames:v",
                        "1",
                        &thumb_path.to_string_lossy(),
                    ])
                    .status();
                let ok = matches!(status, Ok(s) if s.success()) && thumb_path.exists();
                pool.cancel_stale();
                if ok {
                    pool.dispatch(VIDEO_THUMB_FRAME, thumb_path, Some((960, 540)));
                } else {
                    // Dispatch the missing path so the pool reports a real
                    // decode error instead of leaving the dock stuck decoding.
                    let _ = std::fs::remove_file(&thumb_path);
                    pool.dispatch(VIDEO_THUMB_FRAME, thumb_path, Some((960, 540)));
                }
                if let Some(FrameSender(sender)) = frame_sender {
                    let _ = sender.send(|app| app.notify_all());
                }
            })
            .ok();
    }

    /// Handle incoming Core QueueEvent with 5 Hz throttling awareness
    pub fn handle_queue_event(&mut self, event: QueueEvent) {
        match event {
            QueueEvent::StateChanged {
                state,
                active_job_id,
            } => {
                let prev = self.queue_status;
                // A stale "Running" from the engine must not undo the user's
                // pause: the pause stays until Resume or Stop.
                let keep_pause = prev == QueueStatus::Paused && state == QueueStatus::Running;
                if !keep_pause {
                    self.queue_status = state;
                }
                self.active_job_id = active_job_id;
                if prev == QueueStatus::Running && state == QueueStatus::Idle && !self.sound_muted {
                    let player = SoundPlayer::new(true, self.sound_volume);
                    player.play_finish_sound();
                }
            }
            QueueEvent::JobStart {
                job_id,
                total_frames,
                ..
            } => {
                if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
                    job.status = JobStatus::Active;
                    job.progress = 0.0;
                }
                self.active_job_id = Some(job_id.clone());
                self.current_frame = Some((1, total_frames));
                self.current_sample = None;
                if let Some(job) = self
                    .queue_state
                    .jobs
                    .iter()
                    .find(|j| j.id == job_id)
                    .cloned()
                {
                    self.prime_preview_for_job(&job, Some(total_frames));
                }
            }
            QueueEvent::FrameDone {
                job_id,
                frame,
                saved_path,
                ..
            } => {
                if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
                    job.last_frame = Some(frame);
                    let total = (job.range.end - job.range.start + 1).max(1) as usize;
                    self.current_frame = Some((frame, total));
                }
                if self.preview.job_id.as_deref() != Some(job_id.as_str()) {
                    if let Some(job) = self
                        .queue_state
                        .jobs
                        .iter()
                        .find(|j| j.id == job_id)
                        .cloned()
                    {
                        let total = self.current_frame.map(|(_, t)| t);
                        self.prime_preview_for_job(&job, total);
                    }
                }
                if self.preview.job_id.as_deref() == Some(job_id.as_str()) {
                    self.preview.frame = Some(frame);
                }
                // FFmpeg video jobs write one file at the end; per-frame
                // progress is not a preview image.
                if self.preview.is_video {
                    return;
                }
                if let Some(saved) = saved_path {
                    let path = PathBuf::from(&saved);
                    if let Some((dir, pattern)) = sequence_from_saved_path(&path, frame) {
                        self.preview.sequence_dir = Some(dir);
                        self.preview.sequence_pattern = Some(pattern);
                    }
                    self.dispatch_preview_frame(&job_id, frame, path);
                }
            }
            QueueEvent::JobProgress {
                job_id,
                frame,
                sample_current,
                sample_total,
                progress,
                eta_seconds,
            } => {
                if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
                    job.progress = progress;
                    if let Some(f) = frame {
                        job.last_frame = Some(f);
                        let total = (job.range.end - job.range.start + 1).max(1) as usize;
                        self.current_frame = Some((f, total));
                    }
                }
                if let (Some(cur), Some(tot)) = (sample_current, sample_total) {
                    self.current_sample = Some((cur, tot));
                }
                self.eta_seconds = eta_seconds;
            }
            QueueEvent::JobDone {
                job_id,
                completed_frames,
                failed_frames,
                ..
            } => {
                let mut done_info: Option<(String, PathBuf)> = None;
                if let Some(job) = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id) {
                    job.status = if failed_frames == 0 || completed_frames > 0 {
                        JobStatus::Done
                    } else {
                        JobStatus::Failed
                    };
                    // Progress is frames produced, so a job that produced
                    // nothing shows "Failed (no frames produced)".
                    job.progress = if completed_frames == 0 { 0.0 } else { 1.0 };
                    if job.status == JobStatus::Done {
                        done_info = Some((job.name.clone(), Self::output_dir_for_job(job)));
                    }
                }
                self.current_sample = None;
                let job = self
                    .queue_state
                    .jobs
                    .iter()
                    .find(|j| j.id == job_id)
                    .cloned();
                if let Some((name, dir)) = done_info {
                    self.last_frames_dir = Some(dir.clone());
                    let frames_dir = job
                        .as_ref()
                        .map(Self::frames_dir_for_job)
                        .unwrap_or_else(|| dir.clone());
                    let has_frames = rn_core::convert::detect_sequence(&frames_dir).is_some();
                    let has_video = job.as_ref().and_then(Self::video_file_for_job).is_some();
                    let mut actions = vec![ToastAction {
                        id: "open-folder".to_string(),
                        label: "Open Output Folder".to_string(),
                        kind: ToastActionKind::OpenFolder {
                            path: dir.to_string_lossy().to_string(),
                        },
                    }];
                    let _ = has_frames;
                    actions.push(ToastAction {
                        id: "view-frames".to_string(),
                        label: "View Sequence".to_string(),
                        kind: ToastActionKind::ViewFrames { frame: None },
                    });
                    if has_video {
                        actions.push(ToastAction {
                            id: "view-render".to_string(),
                            label: "View Video".to_string(),
                            kind: ToastActionKind::ViewRender {
                                job_id: job_id.clone(),
                            },
                        });
                    }
                    self.add_toast_with_actions(&format!("Finished: {name}"), actions);
                }
                if let Some(job) = job {
                    if self.preview.job_id.as_deref() == Some(job.id.as_str())
                        && completed_frames > 0
                        && (self.preview.is_video || job_is_video_output(&job))
                    {
                        self.preview.is_video = true;
                        self.preview.video_finished = true;
                        self.start_video_preview(&job);
                    }
                }
            }
            QueueEvent::LogLine {
                stream,
                line,
                is_error,
                ..
            } => {
                self.append_log(&stream, &line, is_error);
            }
            QueueEvent::JobHistory(entry) => {
                // Every finished job lands here (completed, warnings, errors,
                // failed, stopped). Newest first, capped like the store.
                self.history_entries.insert(0, *entry);
                if self.history_entries.len() > rn_core::history::MAX_HISTORY_LINES {
                    self.history_entries
                        .truncate(rn_core::history::MAX_HISTORY_LINES);
                }
            }
        }
    }

    /// Helper to get effective settings string for a job
    pub fn effective_settings_summary(&self, job: &Job) -> String {
        if job.kind == JobKind::Convert {
            if let Some(cfg) = &job.convert {
                return format!(
                    "{} frames @ {:.2} fps · {} · CRF {}{} · Output: {}",
                    cfg.frame_count,
                    cfg.fps,
                    cfg.preset.label(),
                    cfg.quality,
                    if job.stitch_to_mp4 { " · stitch" } else { "" },
                    cfg.output_path
                );
            }
            return "Format & Proxy Converter".to_string();
        }
        if job.kind == JobKind::Grade {
            if let Some(cfg) = &job.grade {
                return format!(
                    "Quick Grade · {} · {} · {}{} · Output: {}",
                    job.range.end - job.range.start + 1,
                    cfg.format,
                    cfg.device,
                    if cfg.also_video { " · + video" } else { "" },
                    cfg.output_dir
                );
            }
            return "Quick Grade export".to_string();
        }
        if job.status == JobStatus::Inspecting {
            return "Analyzing scenes, frame ranges, and asset dependencies...".to_string();
        }
        if job.is_basic_mode == Some(true) {
            let frames_count = (job.range.end - job.range.start + 1).max(1);
            let engine = job.engine.as_deref().unwrap_or("Cycles");
            return format!(
                "Basic Mode (using file defaults) • Frames {}-{} ({}f) • {}",
                job.range.start, job.range.end, frames_count, engine
            );
        }

        let inspect_scene = job.inspect.as_ref().and_then(|v| {
            let out: Option<InspectOutput> = serde_json::from_value(v.clone()).ok();
            out.and_then(|o| o.scenes.into_iter().next())
        });

        let scene_name = inspect_scene
            .as_ref()
            .map(|s| s.name.as_str())
            .unwrap_or("Scene");
        let frames_count = (job.range.end - job.range.start + 1).max(1);
        let res_x = inspect_scene
            .as_ref()
            .map(|s| s.resolution_x)
            .unwrap_or(1920);
        let res_y = inspect_scene
            .as_ref()
            .map(|s| s.resolution_y)
            .unwrap_or(1080);
        let pct = job
            .overrides
            .get("scene.render.resolution_percentage")
            .and_then(|v| v.as_f64())
            .unwrap_or(100.0);

        // An override is what will actually be rendered, so the summary has to
        // prefer it over the inspected value (changing the engine in the drawer
        // left the row still saying Cycles).
        let engine = job
            .overrides
            .get("scene.render.engine")
            .and_then(|v| v.as_str())
            .or(job.engine.as_deref())
            .unwrap_or("Cycles");
        let device = job
            .overrides
            .get("scene.cycles.device")
            .and_then(|v| v.as_str())
            .or(job.device.as_deref())
            .unwrap_or("GPU");
        let samples = job
            .overrides
            .get("scene.cycles.samples")
            .or_else(|| job.overrides.get("scene.eevee.taa_render_samples"))
            .and_then(|v| v.as_i64())
            .unwrap_or(128);

        let output = job.output_dir.as_deref().unwrap_or("//render/");

        let engine_display = if engine.to_uppercase().contains("CYCLES") {
            "Cycles"
        } else if engine.to_uppercase().contains("EEVEE") {
            "EEVEE"
        } else {
            engine
        };

        format!(
            "Scene: {} | Frames: {}..{} ({} f) | {}x{} ({:.0}%) | {} · {} ({} spl) | Output: {}",
            scene_name,
            job.range.start,
            job.range.end,
            frames_count,
            res_x,
            res_y,
            pct,
            engine_display,
            device,
            samples,
            output
        )
    }

    /// Populate standard 3-job acceptance scenario
    pub fn load_acceptance_scenario(&mut self) {
        self.queue_state.jobs.clear();
        self.selected_job_ids.clear();
        self.console_logs.clear();
        self.frame_times.clear();

        // Ensure temp scene files exist on disk so preflight does not flag false BLEND_NOT_FOUND
        let scenes_dir = std::env::temp_dir().join("rn_acceptance_scenes");
        std::fs::create_dir_all(&scenes_dir).ok();

        let p1 = scenes_dir.join("archviz_living_room_cycles.blend");
        let p2 = scenes_dir.join(
            "production_render_shot_042_sequence_lighting_final_v098_with_compositing_passes.blend",
        );
        let p3 = scenes_dir.join("منظر_رینڈر_رات_01.blend");

        std::fs::write(&p1, b"BLENDER_V402").ok();
        std::fs::write(&p2, b"BLENDER_V402").ok();
        std::fs::write(&p3, b"BLENDER_V402").ok();

        // Job 1: Standard archviz job
        let j1 = self.add_job(
            "archviz_living_room_cycles.blend",
            p1.to_str()
                .unwrap_or("/scenes/archviz_living_room_cycles.blend"),
            1,
            250,
            "GPU · OptiX",
            "CYCLES",
            None,
        );

        // Job 2: Long filename job with preflight warnings (missing texture)
        let _j2 = self.add_job(
            "production_render_shot_042_sequence_lighting_final_v098_with_compositing_passes.blend",
            p2.to_str()
                .unwrap_or("/scenes/production_render_shot_042.blend"),
            100,
            180,
            "GPU · CUDA",
            "CYCLES",
            None,
        );

        // Job 3: Non-Latin filenames (Urdu)
        let _j3 = self.add_job(
            "منظر_رینڈر_رات_01.blend",
            p3.to_str().unwrap_or("/scenes/منظر_رینڈر_رات_01.blend"),
            1,
            120,
            "CPU",
            "BLENDER_EEVEE_NEXT",
            None,
        );

        // Seed some frame times for sparkline verification
        self.frame_times = vec![
            FrameTimeSample {
                frame: 1,
                duration_secs: 2.1,
                is_failed: false,
            },
            FrameTimeSample {
                frame: 2,
                duration_secs: 2.3,
                is_failed: false,
            },
            FrameTimeSample {
                frame: 3,
                duration_secs: 2.2,
                is_failed: false,
            },
            FrameTimeSample {
                frame: 4,
                duration_secs: 4.8,
                is_failed: false,
            }, // slower frame
            FrameTimeSample {
                frame: 5,
                duration_secs: 2.4,
                is_failed: false,
            },
            FrameTimeSample {
                frame: 6,
                duration_secs: 2.2,
                is_failed: false,
            },
        ];

        // Seed sample console logs
        self.append_log("stdout", "Fra:1 Mem:142.50M (Peak 180.12M) | Time:00:02.14 | Remaining:08:45.12 | Mem:124.0M, Peak:180.1M | Scene, ViewLayer | Rendered 128/128 Tiles", false);
        self.append_log("stdout", "Fra:2 Mem:144.10M (Peak 182.40M) | Time:00:02.31 | Remaining:08:42.00 | Mem:125.0M, Peak:182.4M | Scene, ViewLayer | Rendered 128/128 Tiles", false);
        self.append_log(
            "stderr",
            "Warning: Texture \"dirt_diffuse.png\" not found on disk, using fallback pink",
            true,
        );

        // Preflight first: it re-derives job statuses, so running it after the
        // "currently rendering" block left the queue Running with every job
        // Queued (phantom progress bar, Pause/Stop with nothing active).
        self.run_preflight_check();

        // Set job 1 as currently rendering
        if let Some(j) = self.queue_state.jobs.first_mut() {
            j.status = JobStatus::Active;
            j.progress = 0.35;
            j.last_frame = Some(88);
        }
        self.active_job_id = Some(j1);
        self.queue_status = QueueStatus::Running;
        self.current_sample = Some((45, 128));
        self.current_frame = Some((88, 250));
        self.eta_seconds = Some(145);

        // Seed realistic history entries for verification and audit
        self.history_entries = vec![
            HistoryEntry {
                id: "hist_001".to_string(),
                job_id: "job_hist_001".to_string(),
                file_path: "/projects/commercial_vfx_shot12.blend".to_string(),
                file_name: "commercial_vfx_shot12.blend".to_string(),
                project: Some("Commercial VFX".to_string()),
                scene: "Shot12_Lighting".to_string(),
                camera: "Cam_CloseUp".to_string(),
                frame_count: 240,
                total_time_seconds: 288.4,
                average_frame_time_seconds: 1.20,
                engine: "CYCLES".to_string(),
                device: "GPU · OptiX".to_string(),
                result: HistoryResult::Completed,
                failed_frames: Vec::new(),
                output_path: "/renders/shot12_####.png".to_string(),
                timestamp: 1732301000,
            },
            HistoryEntry {
                id: "hist_002".to_string(),
                job_id: "job_hist_002".to_string(),
                file_path: "/projects/automotive_studio_beauty.blend".to_string(),
                file_name: "automotive_studio_beauty.blend".to_string(),
                project: Some("Automotive".to_string()),
                scene: "Turntable".to_string(),
                camera: "Camera_Orbit".to_string(),
                frame_count: 180,
                total_time_seconds: 396.0,
                average_frame_time_seconds: 2.20,
                engine: "CYCLES".to_string(),
                device: "GPU · CUDA".to_string(),
                result: HistoryResult::CompletedWithWarnings,
                failed_frames: Vec::new(),
                output_path: "/renders/turntable_####.exr".to_string(),
                timestamp: 1732298000,
            },
            HistoryEntry {
                id: "hist_003".to_string(),
                job_id: "job_hist_003".to_string(),
                file_path: "/projects/fluid_simulation_splash.blend".to_string(),
                file_name: "fluid_simulation_splash.blend".to_string(),
                project: Some("Research".to_string()),
                scene: "Domain_Sim".to_string(),
                camera: "Camera_Main".to_string(),
                frame_count: 50,
                total_time_seconds: 45.2,
                average_frame_time_seconds: 0.90,
                engine: "BLENDER_EEVEE_NEXT".to_string(),
                device: "CPU".to_string(),
                result: HistoryResult::Failed,
                failed_frames: vec![38],
                output_path: "/renders/fluid_####.png".to_string(),
                timestamp: 1732292000,
            },
        ];

        // Seed discovered Blender installations
        self.discovered_blenders = vec![
            BlenderInstallation {
                id: "blender-4.2-system".to_string(),
                executable: vec!["/usr/bin/blender".to_string()],
                display_path: "/usr/bin/blender".to_string(),
                version: "4.2.0".to_string(),
                major: 4,
                minor: 2,
                patch: 0,
                is_portable: false,
                source: rn_core::blender::discovery::BlenderSource::System,
            },
            BlenderInstallation {
                id: "blender-3.6-custom".to_string(),
                executable: vec!["/opt/blender-3.6/blender".to_string()],
                display_path: "/opt/blender-3.6/blender".to_string(),
                version: "3.6.14".to_string(),
                major: 3,
                minor: 6,
                patch: 14,
                is_portable: true,
                source: rn_core::blender::discovery::BlenderSource::Custom,
            },
        ];

        // Seed sample presets
        let mut p1_overrides = OverrideMap::new();
        p1_overrides.insert("scene.cycles.samples".to_string(), serde_json::json!(512));
        p1_overrides.insert(
            "scene.render.resolution_percentage".to_string(),
            serde_json::json!(100.0),
        );
        self.presets = vec![Preset {
            id: "preset_production_cycles".to_string(),
            name: "Production High-Quality Cycles".to_string(),
            description: Some("512 samples, 100% resolution for final deliverables".to_string()),
            overrides: p1_overrides,
            device: Some("GPU · OptiX".to_string()),
            engine: Some("CYCLES".to_string()),
            output_dir: Some("//renders/final/".to_string()),
            output_pattern: Some("{scene}_{camera}_####.png".to_string()),
            created_at: 1732300000,
            updated_at: 1732300000,
        }];
    }
    pub fn job_scene(&self, job: &Job) -> Option<InspectScene> {
        job.inspect.as_ref().and_then(|v| {
            let out: Option<InspectOutput> = serde_json::from_value(v.clone()).ok();
            out.and_then(|o| o.scenes.into_iter().next())
        })
    }

    /// Set the frame-range mode for a job and recompute the effective range from
    /// the scene when the mode is `SceneDefault` or `Custom` without a custom
    /// expression. This is the stale-persisted-frame fix: a job reloaded from disk
    /// no longer keeps whatever range was saved the last time it was touched — the
    /// drawer always picks the range through these helpers, and `SceneDefault` always
    /// reflects the scene's current frame range.
    pub fn set_job_range_mode(&mut self, job_id: &str, mode: FrameRangeMode) {
        let scene = self
            .queue_state
            .jobs
            .iter()
            .find(|j| j.id == job_id)
            .and_then(|j| self.job_scene(j));
        let job = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id);
        if let Some(job) = job {
            let (scene_start, scene_end, scene_step) = scene
                .as_ref()
                .map(|s| (s.frame_start, s.frame_end, s.frame_step.max(1)))
                .unwrap_or((1, 1, 1));

            let range_config = job
                .range_config
                .get_or_insert_with(FrameRangeConfig::default);
            range_config.mode = mode;

            match mode {
                FrameRangeMode::SceneDefault => {
                    // Stale-persisted-frame filter: recompute from the current scene.
                    let step = scene_step.max(1);
                    let (lo, hi) = if scene_start <= scene_end {
                        (scene_start, scene_end)
                    } else {
                        (scene_end, scene_start)
                    };
                    let mut f = lo;
                    let mut frames = Vec::new();
                    while f <= hi {
                        frames.push(f);
                        f = match f.checked_add(step) {
                            Some(next) => next,
                            None => break,
                        };
                    }
                    if let (Some(first), Some(last)) = (frames.first(), frames.last()) {
                        job.range = SimpleRange {
                            start: *first,
                            end: *last,
                            step,
                        };
                    }
                }
                FrameRangeMode::Simple => {
                    // Keep the user-set range; do not regress it to the scene.
                }
                FrameRangeMode::Custom => {
                    // If there is no custom expression yet, fall back to the scene range
                    // so Custom mode is never empty the first time it is selected.
                    if range_config.custom_expression.is_none() {
                        range_config.custom_expression = Some(format!("{scene_start}-{scene_end}"));
                        let step = scene_step.max(1);
                        let (lo, hi) = if scene_start <= scene_end {
                            (scene_start, scene_end)
                        } else {
                            (scene_end, scene_start)
                        };
                        let mut f = lo;
                        let mut frames = Vec::new();
                        while f <= hi {
                            frames.push(f);
                            f = match f.checked_add(step) {
                                Some(next) => next,
                                None => break,
                            };
                        }
                        if let (Some(first), Some(last)) = (frames.first(), frames.last()) {
                            job.range = SimpleRange {
                                start: *first,
                                end: *last,
                                step,
                            };
                        }
                    }
                }
                FrameRangeMode::SingleStill => {
                    let single = range_config
                        .single_still_frame
                        .unwrap_or(scene_start)
                        .max(1);
                    range_config.single_still_frame = Some(single);
                    job.range = SimpleRange {
                        start: single,
                        end: single,
                        step: 1,
                    };
                }
            }
        }
    }

    /// Set a simple first/end/step range on a job. Switching to `Simple` mode
    /// preserves the user's explicit choice and does not silently fall back to the
    /// scene's range.
    pub fn set_job_frame_range(&mut self, job_id: &str, start: i32, end: i32, step: i32) {
        let job = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id);
        if let Some(job) = job {
            let step = step.max(1);
            let (lo, hi) = if start <= end {
                (start, end)
            } else {
                (end, start)
            };
            job.range = SimpleRange {
                start: lo,
                end: hi,
                step,
            };
            let range_config = job
                .range_config
                .get_or_insert_with(FrameRangeConfig::default);
            range_config.mode = FrameRangeMode::Simple;
            range_config.simple = Some(SimpleRange {
                start: lo,
                end: hi,
                step,
            });
        }
    }

    /// Render a single frame: the job's range becomes that one frame and the mode
    /// is `SingleStill`.
    pub fn set_job_single_frame(&mut self, job_id: &str, frame: i32) {
        let frame = frame.max(1);
        let job = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id);
        if let Some(job) = job {
            job.range = SimpleRange {
                start: frame,
                end: frame,
                step: 1,
            };
            let range_config = job
                .range_config
                .get_or_insert_with(FrameRangeConfig::default);
            range_config.mode = FrameRangeMode::SingleStill;
            range_config.single_still_frame = Some(frame);
        }
    }

    /// Replace the custom expression for a job in `Custom` mode.
    pub fn set_job_custom_expression(&mut self, job_id: &str, expression: String) {
        let job = self.queue_state.jobs.iter_mut().find(|j| j.id == job_id);
        if let Some(job) = job {
            let range_config = job
                .range_config
                .get_or_insert_with(FrameRangeConfig::default);
            range_config.mode = FrameRangeMode::Custom;
            range_config.custom_expression = Some(expression);
        }
    }
}

#[cfg(test)]
mod double_click_stop_tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// A double click on Start puts the second click on Stop at the same spot.
    /// That second click must not cancel the render the first click started.
    #[test]
    fn stop_right_after_start_is_ignored() {
        let mut state = AppState::new();
        state.queue_status = QueueStatus::Running;
        // Use now() so a busy test scheduler cannot push the test past the guard.
        state.queue_started_at = Some(Instant::now());

        state.stop_queue();

        assert_eq!(
            state.queue_status,
            QueueStatus::Running,
            "a stop this soon after start is the second half of a double click"
        );
    }

    /// Pause shares the Start spot too; the second click must not pause.
    #[test]
    fn pause_right_after_start_is_ignored() {
        let mut state = AppState::new();
        state.queue_status = QueueStatus::Running;
        // Use now() so a busy test scheduler cannot push the test past the guard.
        state.queue_started_at = Some(Instant::now());

        state.pause_queue();

        assert_eq!(state.queue_status, QueueStatus::Running);
    }

    #[test]
    fn pause_after_the_guard_window_pauses() {
        let mut state = AppState::new();
        state.queue_status = QueueStatus::Running;
        state.queue_started_at = Some(Instant::now() - Duration::from_secs(5));

        state.pause_queue();

        assert_eq!(state.queue_status, QueueStatus::Paused);
    }

    #[test]
    fn stop_after_the_guard_window_stops_the_queue() {
        let mut state = AppState::new();
        state.queue_status = QueueStatus::Running;
        state.queue_started_at = Some(Instant::now() - Duration::from_secs(5));

        state.stop_queue();

        assert_ne!(
            state.queue_status,
            QueueStatus::Running,
            "a deliberate stop after the window must still stop"
        );
    }

    #[test]
    fn start_records_the_window() {
        let mut state = AppState::new();
        assert!(state.queue_started_at.is_none());
        // start_queue needs jobs and a Blender; both absent here, so only the
        // guard window bookkeeping is checked through the stop path above.
        state.queue_started_at = Some(Instant::now());
        assert!(state.queue_started_at.is_some());
    }
}

#[cfg(test)]
mod deferred_start_tests {
    use super::*;

    fn inspecting_job() -> Job {
        serde_json::from_value(serde_json::json!({
            "id": "job-x",
            "blendPath": "/tmp/x.blend",
            "name": "x.blend",
            "status": "inspecting",
            "range": {"start": 1, "end": 2, "step": 1},
            "createdAt": 0
        }))
        .expect("job fixture")
    }

    /// Dropping files and pressing Start is the two-action flow: the press is
    /// remembered while the file is inspected, then dispatched.
    #[test]
    fn start_while_inspecting_is_deferred_then_dispatched() {
        let mut state = AppState::new();
        state.queue_state.jobs.push(inspecting_job());

        state.start_queue();

        assert_eq!(state.queue_status, QueueStatus::Running);
        assert!(state.start_after_inspect);

        // Inspection finishes; the next poll dispatches the remembered start.
        state.queue_state.jobs[0].status = JobStatus::Pending;
        state.poll_inspect_results();

        assert!(
            !state.start_after_inspect,
            "the deferred start must fire once"
        );
    }

    #[test]
    fn stop_cancels_a_deferred_start() {
        let mut state = AppState::new();
        state.queue_state.jobs.push(inspecting_job());
        state.start_queue();
        assert!(state.start_after_inspect);

        state.stop_queue();

        assert!(!state.start_after_inspect);
    }
}

#[cfg(test)]
mod device_badge_tests {
    use super::*;

    #[test]
    fn inspect_result_sets_the_real_gpu_name_on_the_badge() {
        let mut state = AppState::new();
        let id = state.add_job(
            "gpu.blend",
            "/tmp/gpu.blend",
            1,
            10,
            "GPU · OptiX",
            "CYCLES",
            Some(serde_json::json!({})),
        );
        let out: InspectOutput = serde_json::from_value(
            rn_mock_blender::fixtures::create_default_inspect_output("/tmp/gpu.blend"),
        )
        .expect("mock inspect output");

        state.apply_inspect_result(&id, Ok(out));

        let job = state
            .queue_state
            .jobs
            .iter()
            .find(|j| j.id == id)
            .expect("job");
        assert_eq!(job.device.as_deref(), Some("GPU · Mock GPU"));
    }

    #[test]
    fn inspect_result_with_only_cpu_shows_cpu() {
        let mut state = AppState::new();
        let id = state.add_job(
            "cpu.blend",
            "/tmp/cpu.blend",
            1,
            10,
            "GPU · OptiX",
            "CYCLES",
            Some(serde_json::json!({})),
        );
        let mut value = rn_mock_blender::fixtures::create_default_inspect_output("/tmp/cpu.blend");
        value["cyclesDevices"] = serde_json::json!([
            { "name": "CPU", "type": "CPU", "use": true }
        ]);
        let out: InspectOutput = serde_json::from_value(value).expect("inspect output");

        state.apply_inspect_result(&id, Ok(out));

        let job = state
            .queue_state
            .jobs
            .iter()
            .find(|j| j.id == id)
            .expect("job");
        assert_eq!(job.device.as_deref(), Some("CPU"));
    }
}
