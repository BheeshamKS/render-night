// Render Night - Quick Grade Edit panel state
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod preview;
pub mod timeline;

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use blenderui::window::UiSender;
use rn_grade::{
    controls, AbSlot, DevicePreference, DiscoveredSequence, FrameEntry, GradeSettings,
    GradeSidecar, Preset, ProfileInfo,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::file_dialog::FileDialogService;
use preview::{
    CachedImage, Histogram, PreviewHandle, PreviewRequest, PreviewResultData, SourceCache,
    APPLYING_THRESHOLD_MS, PROXY_MAX,
};
use rn_core::media::cache::split_ram_budget;
use rn_core::media::ViewerProxy;
use rn_grade::StagedRenderer;
use timeline::{
    filmstrip_layout, timecode, CacheJob, ThumbJob, TimelineState, CACHE_BUDGET_BYTES, DEFAULT_FPS,
};

/// Debounce after a scrub / slider release / pause before the settled
/// higher-resolution preview is requested.
pub const SETTLE_DEBOUNCE_MS: u64 = 180;
/// Debounce before graded thumbnails re-render after a grade change.
pub const THUMB_DEBOUNCE_MS: u64 = 250;
/// Wait / lookahead frames around the playhead for filmstrip thumbnails.
pub const FILMSTRIP_LOOKAHEAD: usize = 4;

pub use rn_grade::controls::ControlSpec;

/// Convert a bare DevelopSettings JSON value into a versioned GradeSettings.
pub fn grade_from_value(v: &Value) -> Result<GradeSettings, String> {
    let ds: rn_grade::DevelopSettings =
        serde_json::from_value(v.clone()).map_err(|e| format!("invalid develop settings: {e}"))?;
    Ok(GradeSettings::from_develop(ds))
}

/// JSON path in DevelopSettings for an upstream control id.
pub fn control_path(id: &str) -> String {
    match id {
        "curve.splitShadows" => "curve.split_shadows".to_string(),
        "curve.splitMid" => "curve.split_mid".to_string(),
        "curve.splitHighlights" => "curve.split_highlights".to_string(),
        "curve.refineSaturation" => "curve.refine_saturation".to_string(),
        "detail.sharpenAmount" => "detail.sharpen_amount".to_string(),
        "detail.sharpenRadius" => "detail.sharpen_radius".to_string(),
        "detail.sharpenDetail" => "detail.sharpen_detail".to_string(),
        "detail.sharpenMasking" => "detail.sharpen_masking".to_string(),
        "detail.nrLuminance" => "detail.nr_luminance".to_string(),
        "detail.nrDetail" => "detail.nr_detail".to_string(),
        "detail.nrContrast" => "detail.nr_contrast".to_string(),
        "detail.nrColor" => "detail.nr_color".to_string(),
        "detail.nrColorDetail" => "detail.nr_color_detail".to_string(),
        "detail.nrColorSmoothness" => "detail.nr_color_smoothness".to_string(),
        s if s.starts_with("bw.") => format!("bw_mix.{}", &s[3..]),
        s => s.to_string(),
    }
}

/// Upstream spec for a PORT-V1 control id (generated from upstream controls).
pub fn spec(id: &str) -> &'static ControlSpec {
    controls::find(id).unwrap_or_else(|| panic!("missing upstream control {id}"))
}

/// Lightroom relative temperature for rendered files: 6500 K is 0, -100..100.
pub fn k_to_rel(k: f64) -> f64 {
    ((1e6 / 6500.0 - 1e6 / k) / 0.8).clamp(-100.0, 100.0)
}

pub fn rel_to_k(r: f64) -> f64 {
    1e6 / (1e6 / 6500.0 - r * 0.8)
}

/// The control spec shown in the panel. Rendered files use upstream's
/// relative white balance (REL_TEMP / REL_TINT): Temp -100..100 (mired shift
/// from 6500 K), Tint -100..100. All other specs are the upstream list as is.
pub fn display_spec(id: &str) -> ControlSpec {
    let s = *spec(id);
    match id {
        "wb.temp" => ControlSpec {
            id: "wb.temp",
            min: k_to_rel(s.min),
            max: k_to_rel(s.max),
            default: k_to_rel(s.default),
            // Upstream's 50 K step is on the Kelvin scale; on the relative
            // mired-like display scale it is about 1 unit near 6500 K.
            step: 1.0,
            ..s
        },
        "wb.tint" => ControlSpec {
            id: "wb.tint",
            min: -100.0,
            max: 100.0,
            default: 0.0,
            ..s
        },
        _ => s,
    }
}

pub fn snap_value(spec: &ControlSpec, v: f64) -> f64 {
    if !v.is_finite() {
        return spec.default;
    }
    let v = v.clamp(spec.min, spec.max);
    if spec.step > 0.0 {
        let steps = ((v - spec.min) / spec.step).round();
        (spec.min + steps * spec.step).clamp(spec.min, spec.max)
    } else {
        v
    }
}

fn get_path<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    let mut cur = v;
    for part in path.split('.') {
        cur = cur.get(part)?;
    }
    Some(cur)
}

fn set_path(v: &mut Value, path: &str, new_value: Value) {
    let parts: Vec<&str> = path.split('.').collect();
    let mut cur = v;
    for (i, part) in parts.iter().enumerate() {
        if i + 1 == parts.len() {
            if let Some(obj) = cur.as_object_mut() {
                obj.insert((*part).to_string(), new_value);
            }
            return;
        }
        if !cur.is_object() {
            *cur = Value::Object(Map::new());
        }
        let obj = cur.as_object_mut().expect("object");
        cur = obj
            .entry((*part).to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !cur.is_object() {
            *cur = Value::Object(Map::new());
        }
    }
}

/// Read a control value in the display scale shown in the panel.
pub fn read_control(settings: &Value, id: &str) -> f64 {
    let raw = get_path(settings, &control_path(id))
        .and_then(|v| v.as_f64())
        .unwrap_or_else(|| spec(id).default);
    match id {
        "wb.temp" => k_to_rel(raw),
        "wb.tint" => raw.clamp(-100.0, 100.0),
        _ => raw,
    }
}

/// Write a display-scale value into DevelopSettings JSON.
pub fn write_control(settings: &mut Value, id: &str, display_value: f64) -> bool {
    let sp = display_spec(id);
    let v = snap_value(&sp, display_value);
    let stored = match id {
        "wb.temp" => rel_to_k(v),
        _ => v,
    };
    let path = control_path(id);
    let old = get_path(settings, &path).and_then(|x| x.as_f64());
    if let Some(old) = old {
        if (old - stored).abs() < 1e-9 {
            return false;
        }
    }
    set_path(settings, &path, serde_json::json!(stored));
    if id.starts_with("wb.") {
        set_path(settings, "wb.mode", serde_json::json!("custom"));
    }
    true
}

pub fn is_control_modified(settings: &Value, id: &str) -> bool {
    (read_control(settings, id) - display_spec(id).default).abs() > 1e-6
}

/// One control in the PORT-V1 panel (derived from upstream CONTROLS).
#[derive(Clone, Copy, Debug)]
pub struct PanelControl {
    pub id: &'static str,
}

macro_rules! control_list {
    ($($id:literal),* $(,)?) => {
        &[$(PanelControl { id: $id }),*]
    };
}

/// PORT-V1 groups in the panel, selected by upstream id. Ranges, defaults,
/// steps, decimals, labels and tracks all come from `spec(id)`.
pub const LIGHT_CONTROLS: &[PanelControl] = control_list![
    "light.exposure",
    "light.contrast",
    "light.highlights",
    "light.shadows",
    "light.whites",
    "light.blacks",
];
pub const COLOR_CONTROLS: &[PanelControl] =
    control_list!["wb.temp", "wb.tint", "color.vibrance", "color.saturation",];
pub const CURVE_PARAM_CONTROLS: &[PanelControl] = control_list![
    "curve.highlights",
    "curve.lights",
    "curve.darks",
    "curve.shadows",
    "curve.splitShadows",
    "curve.splitMid",
    "curve.splitHighlights",
    "curve.refineSaturation",
];
pub const EFFECTS_CONTROLS: &[PanelControl] =
    control_list!["effects.texture", "effects.clarity", "effects.dehaze",];
pub const VIGNETTE_CONTROLS: &[PanelControl] = control_list![
    "vignette.amount",
    "vignette.midpoint",
    "vignette.roundness",
    "vignette.feather",
    "vignette.highlights",
];
pub const GRAIN_CONTROLS: &[PanelControl] =
    control_list!["grain.amount", "grain.size", "grain.roughness"];
pub const DETAIL_SHARPEN_CONTROLS: &[PanelControl] = control_list![
    "detail.sharpenAmount",
    "detail.sharpenRadius",
    "detail.sharpenDetail",
    "detail.sharpenMasking",
];
pub const DETAIL_NR_CONTROLS: &[PanelControl] = control_list![
    "detail.nrLuminance",
    "detail.nrDetail",
    "detail.nrContrast",
    "detail.nrColor",
    "detail.nrColorDetail",
    "detail.nrColorSmoothness",
];
pub const MIXER_BANDS: [&str; 8] = [
    "Red", "Orange", "Yellow", "Green", "Aqua", "Blue", "Purple", "Magenta",
];
pub const MIXER_BAND_KEYS: [&str; 8] = [
    "red", "orange", "yellow", "green", "aqua", "blue", "purple", "magenta",
];
pub const GRADING_WHEELS: [(&str, &str); 3] = [
    ("Shadows", "grading.shadows"),
    ("Midtones", "grading.midtones"),
    ("Highlights", "grading.highlights"),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GradeGroup {
    Light,
    Color,
    Effects,
    ToneCurve,
    Detail,
    BlackWhite,
}

impl GradeGroup {
    pub const ALL: [GradeGroup; 6] = [
        GradeGroup::Light,
        GradeGroup::Color,
        GradeGroup::Effects,
        GradeGroup::ToneCurve,
        GradeGroup::Detail,
        GradeGroup::BlackWhite,
    ];
    pub fn key(self) -> &'static str {
        match self {
            GradeGroup::Light => "light",
            GradeGroup::Color => "color",
            GradeGroup::Effects => "effects",
            GradeGroup::ToneCurve => "tone_curve",
            GradeGroup::Detail => "detail",
            GradeGroup::BlackWhite => "bw",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            GradeGroup::Light => "Light",
            GradeGroup::Color => "Color",
            GradeGroup::Effects => "Effects",
            GradeGroup::ToneCurve => "Tone Curve",
            GradeGroup::Detail => "Detail",
            GradeGroup::BlackWhite => "B&W",
        }
    }
    pub fn paths(self) -> &'static [&'static str] {
        match self {
            GradeGroup::Light => &["light"],
            GradeGroup::Color => &["wb", "color", "mixer", "grading"],
            GradeGroup::Effects => &["effects", "vignette", "grain"],
            GradeGroup::ToneCurve => &["curve"],
            GradeGroup::Detail => &["detail"],
            GradeGroup::BlackWhite => &["treatment", "bw_mix"],
        }
    }
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.key() == key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareMode {
    Off,
    SideBySide,
    Split,
}

#[derive(Clone, Debug)]
pub enum DragKind {
    Slider(String),
    Wheel(usize),
    CurvePoint {
        channel: usize,
        point: usize,
    },
    Pan {
        start_x: f32,
        start_y: f32,
        origin_x: f32,
        origin_y: f32,
    },
    PresetAmount,
}

#[derive(Clone, Debug)]
pub struct Interaction {
    pub kind: DragKind,
    pub before: Value,
    pub changed: bool,
    pub last_x: f32,
    pub last_y: f32,
    pub track_width: f32,
}

impl Interaction {
    pub fn new(kind: DragKind, before: Value) -> Self {
        Self {
            kind,
            before,
            changed: false,
            last_x: 0.0,
            last_y: 0.0,
            track_width: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GroupPopup {
    pub paste: bool,
    pub selected: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct UserPresetsFile {
    #[serde(default)]
    presets: Vec<Preset>,
    #[serde(default)]
    favorites: Vec<String>,
}

struct UiSenderHolder(Option<UiSender>);
impl UiSenderHolder {
    fn ui_sender(&self) -> Option<UiSender> {
        self.0.clone()
    }
}

/// One open Quick Grade edit session: sequence, sidecar versions, undo/redo,
/// presets, preview worker and UI-only state.
/// Viewer presentation mode. Every opened sequence starts in Player mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewerMode {
    /// Clean VLC-style player: full viewport, transport bar, no grade panels.
    Player,
    /// Color Grade workspace toggled from the viewer header.
    Grade,
}

/// One open Quick Grade edit session: sequence, sidecar versions, undo/redo,
/// presets, preview worker and UI-only state.
/// Cached result of `preview_settings_and_hash`: the grade JSON work (clone,
/// wheel-eye overrides, serialize and hash) runs only when the grade, the
/// wheel eyes or the device change, never per playback frame.
#[derive(Clone, Debug)]
struct PreviewCacheEntry {
    settings: Value,
    wheel_eye: [bool; 3],
    device: DevicePreference,
    preview: Value,
    hash: u64,
}

#[derive(Clone, Debug)]
pub struct GradeSession {
    pub sequence_dir: PathBuf,
    pub frames: Vec<FrameEntry>,
    pub gaps: Vec<(u64, u64)>,
    pub frame_index: usize,
    pub settings: Value,
    pub sidecar: GradeSidecar,
    pub version_name: String,
    pub versions: Vec<String>,
    pub slot: AbSlot,
    pub undo: Vec<Value>,
    pub redo: Vec<Value>,
    pub interaction: Option<Interaction>,
    pub open_sections: HashSet<String>,
    pub active_curve: usize,
    pub selected_curve_point: Option<usize>,
    pub wheel_eye: [bool; 3],
    pub compare: CompareMode,
    pub show_original: bool,
    pub show_clipping: bool,
    pub show_histogram: bool,
    pub eyedropper: bool,
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub fit: bool,
    /// Player (default) or Color Grade workspace.
    pub viewer_mode: ViewerMode,
    /// Filmstrip drawer open/closed.
    pub filmstrip_open: bool,
    pub device_pref: DevicePreference,
    pub presets: Vec<Preset>,
    pub favorites: HashSet<String>,
    pub preset_amount: f64,
    pub last_preset: Option<(usize, Value)>,
    pub group_popup: Option<GroupPopup>,
    pub clipboard: Option<(Value, Vec<GradeGroup>)>,
    pub preview_handle: PreviewHandle,
    pub preview_id: u64,
    pub preview_started: Option<std::time::Instant>,
    pub preview_pending: bool,
    pub graded: Option<CachedImage>,
    pub original: Option<CachedImage>,
    pub overlay: Option<CachedImage>,
    pub histogram: Option<Histogram>,
    pub preview_elapsed_ms: f64,
    pub preview_device: String,
    pub preview_fallback: Option<String>,
    pub preview_error: Option<String>,
    pub status_message: Option<String>,
    pub app_data_dir: PathBuf,
    pub file_dialog: Arc<dyn FileDialogService>,
    pub profile: ProfileInfo,
    /// Widget bounds recorded by canvas paint (always current for the layout
    /// on screen; window.bounds_of is unavailable while a listener runs).
    pub bounds:
        Arc<std::sync::Mutex<std::collections::HashMap<String, blenderui::geometry::Bounds<f32>>>>,
    /// Timeline, graded thumbnails, playback clock and preview cache (G3).
    pub timeline: TimelineState,
    /// Source proxy cache: decoded/downscaled frame bytes, never touched by
    /// grade edits. Bounded by the RAM cache budget.
    pub source_cache: Arc<SourceCache>,
    /// Staged LightCraft pipeline (source decode + stage buffers).
    pub staged: Arc<StagedRenderer>,
    /// Viewer proxy mode (`Auto`/`Full`/`Half`/`Quarter`). Agent 2's
    /// viewer/proxy adapter writes this field directly.
    pub proxy: ViewerProxy,
    /// Viewport long edge in px used for `Auto` fitting.
    pub viewport_edge: u32,
    /// Visible filmstrip window set by the UI (start index, count).
    pub filmstrip_start: usize,
    pub filmstrip_visible: usize,
    /// True when the last submitted preview was interactive (proxy buffer).
    last_preview_interactive: bool,
    /// When to request the settled preview (debounce).
    preview_settle_at: Option<std::time::Instant>,
    /// When to refresh visible graded thumbnails (debounce).
    thumb_debounce_at: Option<std::time::Instant>,
    /// Overlay/histogram toggles used by the last submitted request.
    last_want_clipping: bool,
    last_want_histogram: bool,
    /// Preview settings + hash cache (see [`PreviewCacheEntry`]).
    preview_cache: Option<PreviewCacheEntry>,
}

impl GradeSession {
    pub fn open(
        sequence_dir: &Path,
        app_data_dir: &Path,
        file_dialog: Arc<dyn FileDialogService>,
        ui_sender: Option<UiSender>,
    ) -> Result<Self, String> {
        // Disk frame cache lives under the app data folder; first opener wins.
        crate::frame_disk::init_cache_root(app_data_dir);
        let seq: DiscoveredSequence =
            rn_grade::discover_sequence(sequence_dir).map_err(|e| e.to_string())?;
        if seq.frames.is_empty() {
            return Err(format!(
                "No PNG/JPEG/TIFF/EXR frames found in {}",
                sequence_dir.display()
            ));
        }
        let sidecar = GradeSidecar::new(sequence_dir);
        let mut versions = sidecar.list_versions().unwrap_or_default();
        let (version_name, active, settings_value) = if let Some(last) = versions.last() {
            match sidecar.load(last) {
                Ok(file) => (
                    file.name.clone(),
                    file.active,
                    serde_json::to_value(&file.active_settings().settings)
                        .map_err(|e| e.to_string())?,
                ),
                Err(e) => return Err(format!("read sidecar {last}: {e}")),
            }
        } else {
            let grade = GradeSettings::default();
            sidecar
                .save_settings("v1", AbSlot::A, grade.clone())
                .map_err(|e| format!("write sidecar: {e}"))?;
            versions = sidecar.list_versions().unwrap_or_default();
            let value =
                serde_json::to_value(&grade.settings).map_err(|e| format!("settings: {e}"))?;
            ("v1".to_string(), AbSlot::A, value)
        };

        let presets_path = app_data_dir.join("grade_presets.json");
        let user_file: UserPresetsFile = std::fs::read(&presets_path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        // G6 preset review (docs/grade-preset-review.md): hide presets that add
        // heavy clipping on the test chart (evidence in
        // docs/evidence/grade-g6/preset-review.json). User presets are never
        // filtered.
        const HIDDEN_GRADE_PRESETS: &[&str] = &[
            "lc.teal-orange",
            "lc.blue-hour",
            "lc.moody",
            "lc.cinematic",
            "lc.bw-high-contrast",
        ];
        let mut presets = rn_grade::builtin_presets();
        presets.retain(|p| !HIDDEN_GRADE_PRESETS.contains(&p.id.as_str()));
        presets.extend(user_file.presets.into_iter().map(|mut p| {
            p.builtin = false;
            p
        }));
        let favorites: HashSet<String> = user_file.favorites.into_iter().collect();
        // Only Light is open by default; every heavy sub-section starts
        // collapsed so the Edit panel is readable at 1000x640 and 1280x800.
        let open_sections: HashSet<String> = ["light"].into_iter().map(String::from).collect();
        let profile = rn_grade::builtin_profiles()
            .first()
            .cloned()
            .unwrap_or(ProfileInfo {
                id: "lc.color".into(),
                name: "Color".into(),
                group: "Basic".into(),
            });
        let session_ui_sender = UiSenderHolder(ui_sender.clone());
        let mut session = Self {
            sequence_dir: sequence_dir.to_path_buf(),
            frames: seq.frames,
            gaps: seq.gaps,
            frame_index: 0,
            settings: settings_value,
            sidecar,
            version_name,
            versions,
            slot: active,
            undo: Vec::new(),
            redo: Vec::new(),
            interaction: None,
            open_sections,
            active_curve: 0,
            selected_curve_point: None,
            wheel_eye: [true; 3],
            compare: CompareMode::Off,
            show_original: false,
            show_clipping: false,
            show_histogram: true,
            eyedropper: false,
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            fit: true,
            viewer_mode: ViewerMode::Player,
            filmstrip_open: false,
            device_pref: DevicePreference::Auto,
            presets,
            favorites,
            preset_amount: 100.0,
            last_preset: None,
            group_popup: None,
            clipboard: None,
            preview_handle: PreviewHandle::new(ui_sender),
            preview_id: 0,
            preview_started: None,
            preview_pending: false,
            graded: None,
            original: None,
            overlay: None,
            histogram: None,
            preview_elapsed_ms: 0.0,
            preview_device: String::new(),
            preview_fallback: None,
            preview_error: None,
            status_message: None,
            app_data_dir: app_data_dir.to_path_buf(),
            file_dialog,
            profile,
            bounds: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            timeline: TimelineState::new(session_ui_sender.ui_sender()),
            source_cache: Arc::new(SourceCache::new(split_ram_budget(CACHE_BUDGET_BYTES).0)),
            staged: Arc::new(StagedRenderer::new()),
            proxy: ViewerProxy::Auto,
            viewport_edge: 960,
            filmstrip_start: 0,
            filmstrip_visible: 24,
            last_preview_interactive: false,
            preview_settle_at: None,
            thumb_debounce_at: None,
            last_want_clipping: false,
            last_want_histogram: true,
            preview_cache: None,
        };
        let budget = split_ram_budget(CACHE_BUDGET_BYTES);
        if let Ok(mut c) = session.timeline.cache.lock() {
            c.budget_bytes = budget.1;
        }
        session.request_preview();
        // Virtualized filmstrip: only the visible window gets thumbnails.
        session.request_visible_thumbnails();
        Ok(session)
    }

    /// Rescan the sequence folder and append frames that appeared since the
    /// session opened. Used while a video proxy is still being extracted:
    /// the viewer opens on the first frames and grows with the clip. Returns
    /// true when the frame list changed.
    pub fn refresh_sequence(&mut self) -> bool {
        let Ok(seq) = rn_grade::discover_sequence(&self.sequence_dir) else {
            return false;
        };
        if seq.frames.len() == self.frames.len() {
            return false;
        }
        self.frames = seq.frames;
        self.gaps = seq.gaps;
        if self.frames.is_empty() {
            return false;
        }
        self.frame_index = self.frame_index.min(self.frames.len() - 1);
        // The old entries stay valid (they are keyed by frame index), and the
        // new tail gets decoded on demand.
        self.request_preview();
        self.request_visible_thumbnails();
        true
    }

    /// Apply the Settings `RAM Frame Cache Budget (GB)` to every cache of this
    /// session: source proxy cache, graded preview cache and thumbnails.
    pub fn set_ram_budget_bytes(&mut self, total_bytes: usize) {
        let (source, graded, _thumbs) = split_ram_budget(total_bytes);
        self.source_cache.set_budget_bytes(source);
        if let Ok(mut c) = self.timeline.cache.lock() {
            c.budget_bytes = graded;
            c.enforce_budget(self.frame_index);
        }
    }

    /// Set the viewer proxy mode from `Proxy: Auto/Full/Half/Quarter`.
    pub fn set_proxy_mode(&mut self, mode: ViewerProxy) {
        if self.proxy != mode {
            self.proxy = mode;
            self.request_preview();
            self.schedule_thumb_refresh();
        }
    }

    pub fn set_viewport_edge(&mut self, edge: u32) {
        let edge = edge.clamp(320, 2560);
        if edge != self.viewport_edge {
            self.viewport_edge = edge;
            self.preview_settle_at = Some(
                std::time::Instant::now() + std::time::Duration::from_millis(SETTLE_DEBOUNCE_MS),
            );
        }
    }

    /// Tell the session which filmstrip slots are visible (called by the
    /// filmstrip UI on scroll / zoom / resize). Requests thumbnails only for
    /// those slots + a small lookahead.
    pub fn set_filmstrip_viewport(&mut self, start: usize, visible: usize) {
        let start = start.min(self.frames.len().saturating_sub(1));
        let visible = visible.max(1);
        if start != self.filmstrip_start || visible != self.filmstrip_visible {
            self.filmstrip_start = start;
            self.filmstrip_visible = visible;
            self.request_visible_thumbnails();
        }
    }

    /// Indices of the visible filmstrip slots + ±FILMSTRIP_LOOKAHEAD.
    pub fn visible_thumb_indices(&self) -> Vec<usize> {
        let n = self.frames.len();
        if n == 0 {
            return Vec::new();
        }
        const MAX_WINDOW: usize = 64;
        let (start, visible) = if self.filmstrip_start == 0 && self.filmstrip_visible <= 24 {
            // UI has not set an explicit viewport yet: follow the playhead
            // with a small window (never the whole sequence).
            let start = self
                .frame_index
                .saturating_sub(self.filmstrip_visible / 2)
                .min(n - 1);
            (start, self.filmstrip_visible)
        } else if self.filmstrip_visible > 0 {
            (self.filmstrip_start.min(n - 1), self.filmstrip_visible)
        } else {
            let (_, s, v) = filmstrip_layout(
                n,
                self.viewport_edge as f32,
                self.timeline.zoom,
                self.frame_index,
            );
            (s, v)
        };
        if visible > MAX_WINDOW {
            // Fit-to-width strips pack many slots into the strip; they are
            // smaller than a thumbnail, so only thumbnails near the playhead
            // are requested.
            let lo = self.frame_index.saturating_sub(MAX_WINDOW / 2);
            let hi = (lo + MAX_WINDOW).min(n);
            return (lo..hi).collect();
        }
        let lo = start.saturating_sub(FILMSTRIP_LOOKAHEAD);
        let hi = (start + visible + FILMSTRIP_LOOKAHEAD).min(n);
        (lo..hi).collect()
    }

    /// Request thumbnails for the visible window only (low lane, latest wins).
    pub fn request_visible_thumbnails(&mut self) {
        let indices = self.visible_thumb_indices();
        if indices.is_empty() {
            return;
        }
        let (preview_settings, hash) = self.preview_settings_and_hash();
        if self.timeline.settings_hash != hash {
            self.timeline.settings_hash = hash;
        }
        let gen = self.timeline.thumbnail_worker.bump();
        self.timeline.thumbnail_worker.request(ThumbJob {
            generation: gen,
            frames: self.frames.clone(),
            indices,
            center: self.frame_index,
            settings: preview_settings,
            device: self.device_pref,
            settings_hash: hash,
            source_cache: Some(Arc::clone(&self.source_cache)),
            staged: Some(Arc::clone(&self.staged)),
        });
        self.thumb_debounce_at = None;
    }

    /// Debounce graded thumbnails: they re-render 250 ms after the last grade
    /// change, and only for the visible slots.
    fn schedule_thumb_refresh(&mut self) {
        self.thumb_debounce_at =
            Some(std::time::Instant::now() + std::time::Duration::from_millis(THUMB_DEBOUNCE_MS));
    }

    /// Called every UI frame; fires the debounced thumbnail refresh once due.
    pub fn poll_debounces(&mut self, now: std::time::Instant) {
        if (self.show_clipping != self.last_want_clipping
            || self.show_histogram != self.last_want_histogram)
            && !self.preview_pending
        {
            self.request_preview();
        }
        if let Some(due) = self.thumb_debounce_at {
            if now >= due {
                self.thumb_debounce_at = None;
                self.request_visible_thumbnails();
            }
        }
        if let Some(due) = self.preview_settle_at {
            if now >= due {
                self.preview_settle_at = None;
                if !self.timeline.playing
                    && !self.timeline.scrubbing
                    && self.interaction.is_none()
                    && !self.preview_pending
                {
                    // Settled: fetch the higher-resolution preview in the
                    // background and swap it in when ready.
                    self.request_preview_with_mode(false);
                } else {
                    // Still interacting: retry after another debounce.
                    self.preview_settle_at =
                        Some(now + std::time::Duration::from_millis(SETTLE_DEBOUNCE_MS));
                }
            }
        }
    }

    /// Bounds of a cached grade widget id from the last render.
    pub fn cached_bounds(&self, id: &str) -> Option<blenderui::geometry::Bounds<f32>> {
        self.bounds.lock().ok().and_then(|m| m.get(id).copied())
    }

    pub fn open_all_sections(&mut self) {
        for s in ["light", "color", "effects", "curve", "detail", "bw"] {
            self.open_sections.insert(s.to_string());
        }
    }

    pub fn current_frame(&self) -> &FrameEntry {
        &self.frames[self.frame_index.min(self.frames.len() - 1)]
    }

    pub fn current_grade(&self) -> Result<GradeSettings, String> {
        grade_from_value(&self.settings)
    }

    // ---- preview --------------------------------------------------------
    /// Settings actually rendered (hidden grading wheels do not affect the
    /// preview) plus their cache hash. The result is cached and rebuilt only
    /// when the grade JSON, the wheel eyes or the device change, so a playback
    /// frame does no clone/serialize/hash work.
    fn preview_settings_and_hash(&mut self) -> (Value, u64) {
        let hash = self.ensure_preview_cache();
        let preview = self
            .preview_cache
            .as_ref()
            .map(|c| c.preview.clone())
            .unwrap_or_default();
        (preview, hash)
    }

    /// Hash of the cached preview settings, rebuilt only when the grade, the
    /// wheel eyes or the device change. Never clones the settings tree when the
    /// cache is warm.
    fn ensure_preview_cache(&mut self) -> u64 {
        if let Some(c) = self.preview_cache.as_ref() {
            if c.device == self.device_pref
                && c.wheel_eye == self.wheel_eye
                && c.settings == self.settings
            {
                return c.hash;
            }
        }
        let mut preview_settings = self.settings.clone();
        for (i, (_, prefix)) in GRADING_WHEELS.iter().enumerate() {
            if !self.wheel_eye[i] {
                set_path(
                    &mut preview_settings,
                    &format!("{prefix}.hue"),
                    serde_json::json!(0.0),
                );
                set_path(
                    &mut preview_settings,
                    &format!("{prefix}.sat"),
                    serde_json::json!(0.0),
                );
                set_path(
                    &mut preview_settings,
                    &format!("{prefix}.lum"),
                    serde_json::json!(0.0),
                );
            }
        }
        let hash = settings_value_hash(&preview_settings, self.device_pref);
        self.preview_cache = Some(PreviewCacheEntry {
            settings: self.settings.clone(),
            wheel_eye: self.wheel_eye,
            device: self.device_pref,
            preview: preview_settings,
            hash,
        });
        hash
    }

    /// Hash of the settings the preview renders. Cached: repeated calls with an
    /// unchanged grade do no JSON serialize/hash work and no settings clone.
    /// Used by the preview request and the perf harness.
    pub fn preview_hash(&mut self) -> u64 {
        self.ensure_preview_cache()
    }

    /// Append the proxy frames the extraction worker already counted, without
    /// rescanning the folder. Proxy frames are written as `frame_000001.jpg`
    /// upwards, so the next entries are known by name. Valid only while a
    /// video proxy builds; `refresh_sequence()` stays the authority and runs
    /// once when the proxy is complete.
    pub fn append_proxy_frames(&mut self, count: u64) -> bool {
        let have = self.frames.len() as u64;
        if count <= have {
            return false;
        }
        let dir = self.sequence_dir.clone();
        for n in (have + 1)..=count {
            let file_name = format!("frame_{n:06}.jpg");
            self.frames.push(FrameEntry {
                path: dir.join(&file_name),
                file_name,
                frame_number: Some(n),
            });
        }
        true
    }

    fn sync_timeline_settings(&mut self, _preview_settings: &Value, hash: u64) {
        if self.timeline.settings_hash == hash {
            return;
        }
        self.timeline.settings_hash = hash;
        self.timeline.generation += 1;
        let gen = self.timeline.generation;
        // Graded preview cache entries are invalid for the new grade: cancel
        // the full-sequence cache build. The source proxy cache is untouched.
        self.timeline.cache_worker.cancel();
        if let Ok(mut c) = self.timeline.cache.lock() {
            c.clear();
            c.building = false;
            c.settings_hash = hash;
            c.generation = gen;
        }
        // Cancel in-flight thumbnails (generation bump) and re-render only the
        // visible slots after the 250 ms settle debounce. Do NOT clear the
        // whole map here: the LRU keeps old entries bounded and the UI hides
        // entries whose hash differs.
        self.timeline.thumbnail_worker.bump();
        self.schedule_thumb_refresh();
    }

    /// Apply a frame from the bounded graded cache when available, so graded
    /// playback does not re-render cached frames.
    fn try_cached_preview(&mut self, hash: u64) -> bool {
        let hit = self.timeline.cache.lock().ok().and_then(|c| {
            if c.settings_hash == hash && c.generation == self.timeline.generation {
                c.entries.get(&self.frame_index).cloned()
            } else {
                None
            }
        });
        if let Some(mut data) = hit {
            data.id = self.preview_id;
            data.elapsed_ms = 0.0;
            self.apply_preview_result(data);
            true
        } else {
            false
        }
    }

    /// True while the user is actively interacting (playing, scrubbing, or
    /// dragging a slider / wheel / curve point). Interactive requests grade
    /// only the small proxy buffer.
    pub fn is_interacting(&self) -> bool {
        self.timeline.playing || self.timeline.scrubbing || self.interaction.is_some()
    }

    pub fn request_preview(&mut self) {
        let interactive = self.is_interacting();
        self.request_preview_with_mode(interactive);
    }

    fn request_preview_with_mode(&mut self, interactive: bool) {
        // During playback keep at most one preview in flight: the worker is
        // slower than the 24 fps playhead, and submitting every step would
        // make every result stale (dropped by the id check in
        // apply_preview_result) so nothing would ever be presented. Checked
        // before any settings work, so a skipped playback frame costs nothing.
        if self.timeline.playing && self.preview_pending {
            return;
        }
        let frame = self.current_frame().clone();
        let (preview_settings, hash) = self.preview_settings_and_hash();
        self.sync_timeline_settings(&preview_settings, hash);
        if self.try_cached_preview(hash) {
            return;
        }
        // Viewport edge from the last painted viewer bounds when available.
        let viewport_edge = self
            .cached_bounds("grade-viewer")
            .map(|b| b.size.width.max(b.size.height) as u32)
            .unwrap_or(self.viewport_edge);
        let proxy_max = if interactive {
            PROXY_MAX
        } else {
            viewport_edge.clamp(640, 1280)
        };
        let req = PreviewRequest {
            id: 0,
            frame: frame.path,
            frame_number: frame.frame_number,
            frame_index: self.frame_index as i32,
            settings: preview_settings,
            device: self.device_pref,
            proxy_max,
            proxy_mode: self.proxy,
            interactive,
            want_histogram: self.show_histogram,
            want_clipping: self.show_clipping,
            source_cache: Some(Arc::clone(&self.source_cache)),
            staged: Some(Arc::clone(&self.staged)),
        };
        self.last_preview_interactive = interactive;
        self.last_want_clipping = self.show_clipping;
        self.last_want_histogram = self.show_histogram;
        self.preview_id = self.preview_handle.submit(req);
        self.preview_started = Some(std::time::Instant::now());
        self.preview_pending = true;
        self.preview_error = None;
        if interactive {
            // Schedule the settled higher-resolution preview (debounced).
            self.preview_settle_at = Some(
                std::time::Instant::now() + std::time::Duration::from_millis(SETTLE_DEBOUNCE_MS),
            );
        } else {
            self.preview_settle_at = None;
        }
    }

    pub fn poll_preview(&mut self) {
        while let Some(result) = self.preview_handle.try_recv() {
            match result {
                Ok(data) => self.apply_preview_result(data),
                Err((id, e)) => {
                    if id >= self.preview_id || self.preview_id == 0 {
                        self.preview_pending = false;
                        self.preview_error = Some(e);
                    }
                }
            }
        }
        self.poll_debounces(std::time::Instant::now());
    }

    // ---- timeline and graded playback (G3) -------------------------------
    /// Frame index range for stepping and playback (respects in/out markers).
    pub fn frame_range(&self) -> (usize, usize) {
        let last = self.frames.len().saturating_sub(1);
        let lo = self.timeline.in_index.unwrap_or(0).min(last);
        let hi = self
            .timeline
            .out_index
            .map(|v| v.min(last).max(lo))
            .unwrap_or(last);
        (lo, hi)
    }

    pub fn set_frame_index(&mut self, index: usize) {
        let last = self.frames.len().saturating_sub(1);
        let idx = index.min(last);
        if idx != self.frame_index {
            self.frame_index = idx;
            self.request_preview();
            // Filmstrip follows the playhead after the settle debounce; only
            // the visible window is ever requested.
            if self.thumb_debounce_at.is_none() {
                self.schedule_thumb_refresh();
            }
        }
    }

    pub fn step_frame(&mut self, delta: i64) {
        let (lo, hi) = self.frame_range();
        let cur = self.frame_index as i64;
        let next = (cur + delta).clamp(lo as i64, hi as i64);
        if next as usize != self.frame_index {
            self.frame_index = next as usize;
            self.request_preview();
        }
    }

    /// Map a click at `px_x` inside the filmstrip `bounds` to a frame index.
    pub fn set_frame_from_timeline_x(
        &mut self,
        px_x: f32,
        bounds: blenderui::geometry::Bounds<f32>,
    ) {
        let n = self.frames.len();
        if n == 0 {
            return;
        }
        let (cell_w, start, visible) =
            filmstrip_layout(n, bounds.size.width, self.timeline.zoom, self.frame_index);
        let rel = (px_x - bounds.origin.x).max(0.0);
        let local = (rel / cell_w.max(0.5)).floor() as usize;
        let idx = (start + local.min(visible.saturating_sub(1))).min(n - 1);
        self.set_frame_index(idx);
    }

    pub fn toggle_play(&mut self) {
        if self.timeline.playing {
            self.stop_playback();
        } else {
            self.start_playback(1.0);
        }
    }

    pub fn start_playback(&mut self, speed: f32) {
        let speed = if speed < 0.0 {
            -speed.abs().clamp(1.0, 4.0)
        } else {
            speed.abs().clamp(1.0, 4.0)
        };
        self.timeline.playing = true;
        self.timeline.speed = speed;
        self.timeline.next_due = std::time::Instant::now();
        self.timeline.measured_fps = 0.0;
        self.timeline.presentation_times.clear();
        self.request_preview();
    }

    pub fn stop_playback(&mut self) {
        self.timeline.playing = false;
        self.timeline.speed = 1.0;
        self.timeline.measured_fps = 0.0;
        self.timeline.presentation_times.clear();
    }

    /// J / K / L shuttle: K stops; L starts or speeds up forward playback;
    /// J starts or speeds up reverse playback.
    pub fn shuttle(&mut self, key: &str) {
        match key {
            "k" => self.stop_playback(),
            "l" => {
                if self.timeline.playing && self.timeline.speed > 0.0 {
                    let next = match self.timeline.speed {
                        s if s < 1.5 => 2.0,
                        s if s < 3.0 => 4.0,
                        _ => 1.0,
                    };
                    self.start_playback(next);
                } else {
                    self.start_playback(1.0);
                }
            }
            "j" => {
                if self.timeline.playing && self.timeline.speed < 0.0 {
                    let next = match self.timeline.speed {
                        s if s > -1.5 => -2.0,
                        s if s > -3.0 => -4.0,
                        _ => -1.0,
                    };
                    self.start_playback(next);
                } else {
                    self.start_playback(-1.0);
                }
            }
            _ => {}
        }
    }

    /// Advance the playback clock (called every UI frame while the editor is
    /// open). Frames are skipped when the UI cannot keep up and counted as
    /// dropped; presented frames drive the measured fps readout.
    pub fn tick_playback(&mut self, now: std::time::Instant) {
        if !self.timeline.playing || self.frames.is_empty() {
            return;
        }
        let interval = self.timeline.frame_interval();
        let (lo, hi) = self.frame_range();
        let mut advanced = 0u64;
        let mut skips = 0u64;
        while now >= self.timeline.next_due {
            let forward = self.timeline.speed >= 0.0;
            let cur = self.frame_index as i64;
            let next = if forward {
                if cur >= hi as i64 {
                    lo as i64
                } else {
                    cur + 1
                }
            } else if cur <= lo as i64 {
                hi as i64
            } else {
                cur - 1
            };
            self.frame_index = next as usize;
            advanced += 1;
            self.timeline.next_due += interval;
            if now.duration_since(self.timeline.next_due) > interval * 2 {
                skips += 1;
            }
            if advanced > 240 {
                self.timeline.next_due = now + interval;
                break;
            }
        }
        if advanced > 0 {
            if advanced > 1 {
                self.timeline.dropped += (advanced - 1) + skips;
            } else {
                self.timeline.dropped += skips;
            }
            self.request_preview();
        }
    }

    pub fn set_in_marker(&mut self) {
        self.timeline.in_index = Some(self.frame_index);
        if let Some(out) = self.timeline.out_index {
            if out < self.frame_index {
                self.timeline.out_index = Some(self.frame_index);
            }
        }
    }

    pub fn set_out_marker(&mut self) {
        self.timeline.out_index = Some(self.frame_index);
        if let Some(inp) = self.timeline.in_index {
            if inp > self.frame_index {
                self.timeline.in_index = Some(self.frame_index);
            }
        }
    }

    pub fn clear_markers(&mut self) {
        self.timeline.in_index = None;
        self.timeline.out_index = None;
        self.status_message = Some("Cleared in/out markers".into());
    }

    /// Start (or cancel) the "Cache graded preview" worker for the whole
    /// sequence, bounded by the RAM budget.
    pub fn toggle_cache_graded_preview(&mut self) {
        let building = self
            .timeline
            .cache
            .lock()
            .map(|c| c.building)
            .unwrap_or(false);
        if building {
            self.timeline.cache_worker.cancel();
            self.status_message = Some("Stopped caching graded preview".into());
            return;
        }
        let (preview_settings, hash) = self.preview_settings_and_hash();
        self.sync_timeline_settings(&preview_settings, hash);
        let gen = self.timeline.generation;
        self.timeline.cache_worker.request(CacheJob {
            generation: gen,
            settings_hash: hash,
            frames: self.frames.clone(),
            settings: preview_settings,
            device: self.device_pref,
            start_index: self.frame_index,
            source_cache: Some(Arc::clone(&self.source_cache)),
            staged: Some(Arc::clone(&self.staged)),
        });
        self.status_message = Some("Caching graded preview…".into());
    }

    pub fn frame_timecode(&self) -> String {
        let frame_no = self
            .current_frame()
            .frame_number
            .unwrap_or(self.frame_index as u64 + 1);
        timecode(frame_no as i64, DEFAULT_FPS)
    }

    pub fn frame_fps(&self) -> f64 {
        DEFAULT_FPS
    }

    fn apply_preview_result(&mut self, data: PreviewResultData) {
        if data.id != 0 && data.id < self.preview_id {
            return;
        }
        self.graded = Some(data.graded);
        self.original = Some(data.original);
        self.overlay = Some(data.overlay);
        self.histogram = Some(data.histogram);
        self.preview_elapsed_ms = data.elapsed_ms;
        self.preview_device = data.device_used;
        self.preview_fallback = data.fallback_reason;
        self.preview_pending = false;
        self.preview_error = None;
        self.timeline.record_presented(std::time::Instant::now());
    }

    /// Render the proxy synchronously (headless screenshots and tests).
    pub fn render_sync(&mut self) -> Result<(), String> {
        let frame = self.current_frame().clone();
        let (preview_settings, _) = self.preview_settings_and_hash();
        let data = preview::render_preview(&PreviewRequest {
            id: 0,
            frame: frame.path,
            frame_number: frame.frame_number,
            frame_index: self.frame_index as i32,
            settings: preview_settings,
            device: self.device_pref,
            proxy_max: PROXY_MAX,
            proxy_mode: self.proxy,
            interactive: false,
            want_histogram: self.show_histogram,
            want_clipping: self.show_clipping,
            source_cache: Some(Arc::clone(&self.source_cache)),
            staged: Some(Arc::clone(&self.staged)),
        })
        .map_err(|(_, e)| e)?;
        self.last_want_clipping = self.show_clipping;
        self.last_want_histogram = self.show_histogram;
        self.apply_preview_result(data);
        Ok(())
    }

    pub fn applying_visible(&self) -> bool {
        self.preview_pending
            && self
                .preview_started
                .map(|t| t.elapsed().as_millis() as u64 >= APPLYING_THRESHOLD_MS)
                .unwrap_or(false)
    }

    // ---- sidecar and persistence ---------------------------------------
    pub fn persist(&mut self) {
        let grade = match self.current_grade() {
            Ok(g) => g,
            Err(e) => {
                self.status_message = Some(e);
                return;
            }
        };
        if let Err(e) = self
            .sidecar
            .save_settings(&self.version_name, self.slot, grade)
        {
            self.status_message = Some(format!("Save failed: {e}"));
            return;
        }
        self.versions = self.sidecar.list_versions().unwrap_or_default();
    }

    pub fn switch_version(&mut self, name: &str) {
        match self.sidecar.load(name) {
            Ok(file) => match serde_json::to_value(&file.active_settings().settings) {
                Ok(v) => {
                    self.version_name = file.name;
                    self.slot = file.active;
                    self.settings = v;
                    self.undo.clear();
                    self.redo.clear();
                    self.interaction = None;
                    self.last_preset = None;
                    self.selected_curve_point = None;
                    self.versions = self.sidecar.list_versions().unwrap_or_default();
                    self.status_message = Some(format!("Version {}", self.version_name));
                    self.request_preview();
                }
                Err(e) => self.status_message = Some(format!("Version read failed: {e}")),
            },
            Err(e) => self.status_message = Some(format!("Version read failed: {e}")),
        }
    }

    pub fn new_version(&mut self) {
        let grade = match self.current_grade() {
            Ok(g) => g,
            Err(e) => {
                self.status_message = Some(e);
                return;
            }
        };
        match self.sidecar.create_version(&grade) {
            Ok(file) => {
                self.versions = self.sidecar.list_versions().unwrap_or_default();
                self.version_name = file.name.clone();
                self.slot = AbSlot::A;
                self.undo.clear();
                self.redo.clear();
                self.last_preset = None;
                self.status_message = Some(format!("Created version {}", file.name));
                self.switch_version(&file.name);
            }
            Err(e) => self.status_message = Some(format!("Could not create version: {e}")),
        }
    }

    pub fn switch_slot(&mut self, slot: AbSlot) {
        let grade = match self.current_grade() {
            Ok(g) => g,
            Err(e) => {
                self.status_message = Some(e);
                return;
            }
        };
        if slot == AbSlot::B {
            let needs_b = self
                .sidecar
                .try_load(&self.version_name)
                .ok()
                .flatten()
                .map(|f| f.b.is_none())
                .unwrap_or(true);
            if needs_b {
                if let Err(e) =
                    self.sidecar
                        .save_settings(&self.version_name, AbSlot::B, grade.clone())
                {
                    self.status_message = Some(format!("Could not create slot B: {e}"));
                    return;
                }
            }
        }
        if let Err(e) = self.sidecar.set_active(&self.version_name, slot) {
            self.status_message = Some(format!("Slot switch failed: {e}"));
            return;
        }
        match self.sidecar.load(&self.version_name) {
            Ok(file) => match serde_json::to_value(&file.active_settings().settings) {
                Ok(v) => {
                    self.slot = file.active;
                    self.settings = v;
                    self.undo.clear();
                    self.redo.clear();
                    self.interaction = None;
                    self.last_preset = None;
                    self.status_message = Some(format!(
                        "Version {} slot {}",
                        self.version_name,
                        if self.slot == AbSlot::A { "A" } else { "B" }
                    ));
                    self.request_preview();
                }
                Err(e) => self.status_message = Some(format!("Slot read failed: {e}")),
            },
            Err(e) => self.status_message = Some(format!("Slot read failed: {e}")),
        }
    }

    // ---- history ---------------------------------------------------------
    fn commit_before(&mut self, before: Value) -> bool {
        if before == self.settings {
            return false;
        }
        self.undo.push(before);
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.last_preset = None;
        self.persist();
        self.request_preview();
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.settings, prev);
        self.redo.push(current);
        self.last_preset = None;
        self.selected_curve_point = None;
        self.persist();
        self.request_preview();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.settings, next);
        self.undo.push(current);
        self.last_preset = None;
        self.persist();
        self.request_preview();
        true
    }

    pub fn reset_all(&mut self) {
        let before = self.settings.clone();
        self.settings = serde_json::to_value(rn_grade::DevelopSettings::default())
            .unwrap_or_else(|_| Value::Object(Map::new()));
        self.wheel_eye = [true; 3];
        self.selected_curve_point = None;
        self.commit_before(before);
    }

    // ---- control edits ---------------------------------------------------
    pub fn set_control(&mut self, id: &str, display_value: f64) -> bool {
        let before = self.settings.clone();
        if write_control(&mut self.settings, id, display_value) {
            self.commit_before(before)
        } else {
            false
        }
    }

    pub fn reset_control(&mut self, id: &str) -> bool {
        self.set_control(id, display_spec(id).default)
    }

    pub fn begin_slider(&mut self, id: &str) {
        if self.interaction.is_none() {
            self.interaction = Some(Interaction::new(
                DragKind::Slider(id.to_string()),
                self.settings.clone(),
            ));
        }
    }

    pub fn live_control(&mut self, id: &str, display_value: f64) -> bool {
        if write_control(&mut self.settings, id, display_value) {
            if let Some(i) = self.interaction.as_mut() {
                i.changed = true;
            }
            self.last_preset = None;
            self.request_preview();
            true
        } else {
            false
        }
    }

    pub fn begin_wheel(&mut self, which: usize) {
        if self.interaction.is_none() {
            self.interaction = Some(Interaction::new(
                DragKind::Wheel(which),
                self.settings.clone(),
            ));
        }
    }

    pub fn live_wheel(&mut self, which: usize, hue: f64, sat: f64) -> bool {
        let prefix = GRADING_WHEELS[which.min(2)].1;
        let hue = if hue.is_finite() {
            hue.rem_euclid(360.0)
        } else {
            0.0
        };
        let sat = sat.clamp(0.0, 100.0);
        let old_hue = get_path(&self.settings, &format!("{prefix}.hue"))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let old_sat = get_path(&self.settings, &format!("{prefix}.sat"))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        if (old_hue - hue).abs() < 1e-6 && (old_sat - sat).abs() < 1e-6 {
            return false;
        }
        set_path(
            &mut self.settings,
            &format!("{prefix}.hue"),
            serde_json::json!(hue),
        );
        set_path(
            &mut self.settings,
            &format!("{prefix}.sat"),
            serde_json::json!(sat),
        );
        if let Some(i) = self.interaction.as_mut() {
            i.changed = true;
        }
        self.last_preset = None;
        self.request_preview();
        true
    }

    pub fn reset_wheel(&mut self, which: usize) -> bool {
        let before = self.settings.clone();
        let prefix = GRADING_WHEELS[which.min(2)].1;
        set_path(
            &mut self.settings,
            &format!("{prefix}.hue"),
            serde_json::json!(0.0),
        );
        set_path(
            &mut self.settings,
            &format!("{prefix}.sat"),
            serde_json::json!(0.0),
        );
        set_path(
            &mut self.settings,
            &format!("{prefix}.lum"),
            serde_json::json!(0.0),
        );
        self.commit_before(before)
    }

    pub fn double_click_control(&mut self, id: &str) {
        if id.starts_with("grading.") && id.ends_with(".lum") {
            let wheel = GRADING_WHEELS
                .iter()
                .position(|(_, p)| id.starts_with(&format!("{p}.")));
            if let Some(w) = wheel {
                self.reset_wheel(w);
                return;
            }
        }
        self.reset_control(id);
    }

    pub fn end_interaction(&mut self) {
        let Some(mut i) = self.interaction.take() else {
            return;
        };
        if !i.changed {
            return;
        }
        if let DragKind::CurvePoint { .. } = i.kind {
            // Curve points were sorted during the drag; commit as one step.
        }
        i.changed = true;
        self.commit_before(i.before);
    }

    pub fn cancel_interaction(&mut self) {
        if let Some(i) = self.interaction.take() {
            if i.changed {
                self.settings = i.before;
                self.last_preset = None;
                self.request_preview();
            }
        }
    }

    pub fn section_enabled(&self, section: &str) -> bool {
        // Upstream section eye toggles are stored in disabled_sections.
        let disabled = get_path(&self.settings, "disabled_sections")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().any(|x| x.as_str() == Some(section)))
            .unwrap_or(false);
        !disabled
    }

    pub fn toggle_section_enabled(&mut self, section: &str) {
        let before = self.settings.clone();
        let mut disabled: Vec<String> = get_path(&self.settings, "disabled_sections")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        if let Some(pos) = disabled.iter().position(|s| s == section) {
            disabled.remove(pos);
        } else {
            disabled.push(section.to_string());
        }
        set_path(
            &mut self.settings,
            "disabled_sections",
            serde_json::json!(disabled),
        );
        self.commit_before(before);
    }

    pub fn section_reset(&mut self, ids: &[&str]) {
        let before = self.settings.clone();
        for id in ids {
            let sp = display_spec(id);
            let stored = match *id {
                "wb.temp" => rel_to_k(sp.default),
                _ => sp.default,
            };
            set_path(
                &mut self.settings,
                &control_path(id),
                serde_json::json!(stored),
            );
        }
        self.last_preset = None;
        self.commit_before(before);
    }

    // ---- tone curve ------------------------------------------------------
    pub fn curve_channel_key(channel: usize) -> &'static str {
        match channel {
            1 => "red",
            2 => "green",
            3 => "blue",
            _ => "master",
        }
    }

    pub fn curve_points(&self, channel: usize) -> Vec<(f64, f64)> {
        let key = Self::curve_channel_key(channel);
        let arr = get_path(&self.settings, &format!("curve.{key}"))
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if arr.is_empty() {
            return vec![(0.0, 0.0), (1.0, 1.0)];
        }
        arr.iter()
            .filter_map(|p| {
                let x = p.get("x").and_then(|v| v.as_f64())?;
                let y = p.get("y").and_then(|v| v.as_f64())?;
                Some((x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)))
            })
            .collect()
    }

    pub fn write_curve_points(&mut self, channel: usize, points: &[(f64, f64)]) {
        let key = Self::curve_channel_key(channel);
        let arr: Vec<Value> = points
            .iter()
            .map(|(x, y)| serde_json::json!({"x": x, "y": y}))
            .collect();
        set_path(
            &mut self.settings,
            &format!("curve.{key}"),
            Value::Array(arr),
        );
    }

    pub fn reset_curve_channel(&mut self, channel: usize) -> bool {
        let before = self.settings.clone();
        let key = Self::curve_channel_key(channel);
        set_path(
            &mut self.settings,
            &format!("curve.{key}"),
            serde_json::json!([]),
        );
        self.selected_curve_point = None;
        self.commit_before(before)
    }

    pub fn reset_all_curves(&mut self) -> bool {
        let before = self.settings.clone();
        for channel in 0..4 {
            let key = Self::curve_channel_key(channel);
            set_path(
                &mut self.settings,
                &format!("curve.{key}"),
                serde_json::json!([]),
            );
        }
        self.selected_curve_point = None;
        self.commit_before(before)
    }

    pub fn add_curve_point(&mut self, channel: usize, x: f64, y: f64) -> usize {
        let before = self.settings.clone();
        let mut pts = self.curve_points(channel);
        if pts.len() == 2 && pts[0] == (0.0, 0.0) && pts[1] == (1.0, 1.0) {
            // Keep the endpoints as real points once a point is added.
        }
        let x = x.clamp(0.0, 1.0);
        let y = y.clamp(0.0, 1.0);
        let insert_at = pts
            .iter()
            .position(|(px, _)| *px > x)
            .unwrap_or(pts.len())
            .clamp(1, pts.len().saturating_sub(1).max(1));
        pts.insert(insert_at, (x, y));
        self.write_curve_points(channel, &pts);
        self.selected_curve_point = Some(insert_at);
        let mut i = Interaction::new(
            DragKind::CurvePoint {
                channel,
                point: insert_at,
            },
            before,
        );
        i.changed = true;
        self.interaction = Some(i);
        self.request_preview();
        insert_at
    }

    pub fn drag_curve_point(&mut self, channel: usize, index: usize, x: f64, y: f64) -> bool {
        let mut pts = self.curve_points(channel);
        if index >= pts.len() {
            return false;
        }
        let lo = if index == 0 {
            0.0
        } else {
            pts[index - 1].0 + 0.005
        };
        let hi = if index + 1 == pts.len() {
            1.0
        } else {
            pts[index + 1].0 - 0.005
        };
        let nx = x.clamp(lo.min(hi), hi.max(lo)).clamp(0.0, 1.0);
        let ny = y.clamp(0.0, 1.0);
        if (pts[index].0 - nx).abs() < 1e-6 && (pts[index].1 - ny).abs() < 1e-6 {
            return false;
        }
        // Endpoints keep their x so the curve always spans 0..1.
        let nx = if index == 0 {
            0.0
        } else if index + 1 == pts.len() {
            1.0
        } else {
            nx
        };
        pts[index] = (nx, ny);
        self.write_curve_points(channel, &pts);
        if let Some(i) = self.interaction.as_mut() {
            i.changed = true;
        }
        self.last_preset = None;
        self.request_preview();
        true
    }

    pub fn delete_curve_point(&mut self, channel: usize, index: usize) -> bool {
        let pts = self.curve_points(channel);
        if index >= pts.len() || index == 0 || index + 1 == pts.len() {
            return false;
        }
        let before = self.settings.clone();
        let mut pts = pts;
        pts.remove(index);
        if pts.len() <= 2 {
            let key = Self::curve_channel_key(channel);
            set_path(
                &mut self.settings,
                &format!("curve.{key}"),
                serde_json::json!([]),
            );
        } else {
            self.write_curve_points(channel, &pts);
        }
        self.selected_curve_point = None;
        self.commit_before(before)
    }

    pub fn active_curve_points(&self) -> Vec<(f64, f64)> {
        self.curve_points(self.active_curve)
    }

    // ---- auto, white balance and tone helpers ---------------------------
    fn source_pixels(&self) -> Option<&CachedImage> {
        self.original.as_ref().or(self.graded.as_ref())
    }

    fn sample_pixel(&self, rel_x: f32, rel_y: f32) -> Option<[u8; 3]> {
        let img = self.source_pixels()?;
        let x = (rel_x.clamp(0.0, 1.0) * (img.width.saturating_sub(1)) as f32).round() as u32;
        let y = (rel_y.clamp(0.0, 1.0) * (img.height.saturating_sub(1)) as f32).round() as u32;
        let idx = ((y * img.width + x) * 4) as usize;
        let rgba = img.rgba.get(idx..idx + 3)?;
        Some([rgba[0], rgba[1], rgba[2]])
    }

    /// White-balance neutralisation from a sampled pixel (eyedropper).
    pub fn apply_wb_eyedropper(&mut self, rel_x: f32, rel_y: f32) -> bool {
        let Some(rgb) = self.sample_pixel(rel_x, rel_y) else {
            self.status_message = Some("Preview is not ready for the eyedropper.".into());
            return false;
        };
        let (temp_rel, tint) = wb_for_neutral(rgb);
        let before = self.settings.clone();
        set_path(
            &mut self.settings,
            "wb.temp",
            serde_json::json!(rel_to_k(temp_rel)),
        );
        set_path(
            &mut self.settings,
            "wb.tint",
            serde_json::json!(tint.clamp(-100.0, 100.0)),
        );
        set_path(&mut self.settings, "wb.mode", serde_json::json!("custom"));
        self.eyedropper = false;
        self.status_message = Some("White balance neutralised from the picked pixel".into());
        self.commit_before(before)
    }

    /// Auto light and colour cast (Shift+A / Auto button), from the proxy.
    pub fn apply_auto(&mut self) -> bool {
        let Some(img) = self.source_pixels() else {
            self.status_message = Some("Preview is not ready for Auto.".into());
            return false;
        };
        let rgba = Arc::clone(&img.rgba);
        let mut sum = [0.0f64; 3];
        let mut sum_luma = 0.0f64;
        let mut n = 0.0f64;
        for px in rgba.as_chunks::<4>().0.iter().step_by(4) {
            let r = srgb_to_linear(px[0]);
            let g = srgb_to_linear(px[1]);
            let b = srgb_to_linear(px[2]);
            sum[0] += r;
            sum[1] += g;
            sum[2] += b;
            sum_luma += 0.2126 * r + 0.7152 * g + 0.0722 * b;
            n += 1.0;
        }
        if n <= 0.0 {
            return false;
        }
        let avg = [sum[0] / n, sum[1] / n, sum[2] / n];
        let mean_luma = sum_luma / n;
        let target = 0.18;
        let exp_delta = (target / mean_luma.max(1e-4)).log2() * 0.45;
        let before = self.settings.clone();
        let cur_exp = read_control(&self.settings, "light.exposure");
        let new_exp = snap_value(&display_spec("light.exposure"), cur_exp + exp_delta);
        set_path(
            &mut self.settings,
            "light.exposure",
            serde_json::json!(new_exp),
        );
        let (temp_rel, tint) = wb_for_linear(avg);
        set_path(
            &mut self.settings,
            "wb.temp",
            serde_json::json!(rel_to_k(temp_rel)),
        );
        set_path(
            &mut self.settings,
            "wb.tint",
            serde_json::json!(tint.clamp(-100.0, 100.0)),
        );
        set_path(&mut self.settings, "wb.mode", serde_json::json!("custom"));
        self.status_message = Some("Auto light and colour applied".into());
        self.commit_before(before)
    }

    /// White Balance preset dropdown (actions, not live preview like upstream).
    pub fn set_wb_mode(&mut self, mode: &str) {
        let before = self.settings.clone();
        let (temp_k, tint) = match mode {
            "daylight" => (Some(5500.0), 10.0),
            "cloudy" => (Some(6500.0), 10.0),
            "shade" => (Some(7500.0), 10.0),
            "tungsten" => (Some(2850.0), 0.0),
            "fluorescent" => (Some(3800.0), 21.0),
            "flash" => (Some(5500.0), 0.0),
            "asShot" => (Some(6500.0), 0.0),
            _ => (None, 0.0),
        };
        if mode == "auto" {
            self.eyedropper = false;
            if !self.apply_auto_wb_only() {
                return;
            }
            if let Some(obj) = self.settings.as_object_mut() {
                obj.entry("wb".to_string())
                    .or_insert_with(|| Value::Object(Map::new()))
                    .as_object_mut()
                    .map(|w| w.insert("mode".to_string(), serde_json::json!("auto")));
            }
            let before2 = before.clone();
            if self.settings != before {
                self.undo.push(before2);
                self.redo.clear();
                self.last_preset = None;
                self.persist();
                self.request_preview();
            }
            return;
        }
        set_path(&mut self.settings, "wb.mode", serde_json::json!(mode));
        if let Some(k) = temp_k {
            let rel = k_to_rel(k);
            set_path(
                &mut self.settings,
                "wb.temp",
                serde_json::json!(rel_to_k(rel)),
            );
            set_path(&mut self.settings, "wb.tint", serde_json::json!(tint));
        }
        self.status_message = Some(format!("White balance: {mode}"));
        self.commit_before(before);
    }

    /// Auto WB only (used by the Auto WB preset).
    pub fn apply_auto_wb_only(&mut self) -> bool {
        let Some(img) = self.source_pixels() else {
            self.status_message = Some("Preview is not ready for Auto.".into());
            return false;
        };
        let rgba = Arc::clone(&img.rgba);
        let mut sum = [0.0f64; 3];
        let mut n = 0.0f64;
        for px in rgba.as_chunks::<4>().0.iter().step_by(4) {
            sum[0] += srgb_to_linear(px[0]);
            sum[1] += srgb_to_linear(px[1]);
            sum[2] += srgb_to_linear(px[2]);
            n += 1.0;
        }
        if n <= 0.0 {
            return false;
        }
        let (temp_rel, tint) = wb_for_linear([sum[0] / n, sum[1] / n, sum[2] / n]);
        set_path(
            &mut self.settings,
            "wb.temp",
            serde_json::json!(rel_to_k(temp_rel)),
        );
        set_path(
            &mut self.settings,
            "wb.tint",
            serde_json::json!(tint.clamp(-100.0, 100.0)),
        );
        set_path(&mut self.settings, "wb.mode", serde_json::json!("auto"));
        self.status_message = Some("Auto white balance applied".into());
        true
    }

    pub fn set_preset_amount(&mut self, percent: f64) {
        let pct = percent.clamp(0.0, 200.0);
        self.preset_amount = pct;
        let Some((idx, base)) = self.last_preset.clone() else {
            return;
        };
        let Some(preset) = self.presets.get(idx).cloned() else {
            return;
        };
        let Ok(base_ds) = serde_json::from_value::<rn_grade::DevelopSettings>(base) else {
            return;
        };
        let out = rn_grade::apply_preset(&base_ds, &preset, pct / 100.0);
        if let Ok(v) = serde_json::to_value(out) {
            if v != self.settings {
                self.settings = v;
                self.persist();
                self.request_preview();
            }
        }
    }

    // ---- presets ---------------------------------------------------------
    pub fn apply_preset_at(&mut self, idx: usize, percent: f64) {
        let Some(preset) = self.presets.get(idx).cloned() else {
            return;
        };
        let before = self.settings.clone();
        let Ok(base_ds) = serde_json::from_value::<rn_grade::DevelopSettings>(before.clone())
        else {
            return;
        };
        let out = rn_grade::apply_preset(&base_ds, &preset, percent / 100.0);
        let Ok(v) = serde_json::to_value(out) else {
            return;
        };
        if v == self.settings {
            self.last_preset = Some((idx, before));
            self.preset_amount = percent;
            self.request_preview();
            return;
        }
        self.settings = v;
        self.undo.push(before.clone());
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.last_preset = Some((idx, before));
        self.preset_amount = percent;
        self.status_message = Some(format!("Preset: {}", preset.name));
        self.persist();
        self.request_preview();
    }

    pub fn toggle_favorite(&mut self, id: &str) {
        if !self.favorites.remove(id) {
            self.favorites.insert(id.to_string());
        }
        self.save_user_presets();
    }

    fn save_user_presets(&mut self) {
        let file = UserPresetsFile {
            presets: self
                .presets
                .iter()
                .filter(|p| !p.builtin)
                .cloned()
                .collect(),
            favorites: self.favorites.iter().cloned().collect(),
        };
        let _ = std::fs::create_dir_all(&self.app_data_dir);
        if let Ok(json) = serde_json::to_string_pretty(&file) {
            let _ = std::fs::write(self.app_data_dir.join("grade_presets.json"), json);
        }
    }

    pub fn save_current_as_preset(&mut self) -> String {
        let base = "user.my-preset";
        let mut n = 1;
        let mut id = format!("{base}-{n}");
        while self.presets.iter().any(|p| p.id == id) {
            n += 1;
            id = format!("{base}-{n}");
        }
        let name = format!("My Preset {n}");
        let preset = Preset {
            id: id.clone(),
            name: name.clone(),
            group: "User Presets".to_string(),
            settings: self.settings.clone(),
            favorite: false,
            builtin: false,
        };
        self.presets.push(preset);
        self.save_user_presets();
        self.status_message = Some(format!("Saved preset: {name}"));
        id
    }

    pub fn delete_user_preset(&mut self, id: &str) -> bool {
        let Some(pos) = self.presets.iter().position(|p| p.id == id && !p.builtin) else {
            return false;
        };
        let removed = self.presets.remove(pos);
        self.favorites.remove(id);
        if let Some((idx, _)) = self.last_preset.take() {
            if idx >= self.presets.len() {
                // Last preset was removed; cleared above.
            } else {
                self.last_preset = Some((idx, self.settings.clone()));
            }
        }
        self.save_user_presets();
        self.status_message = Some(format!("Deleted preset: {}", removed.name));
        true
    }

    pub fn import_presets_dialog(&mut self) -> bool {
        let Some(path) = self.file_dialog.pick_preset_file() else {
            return false;
        };
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                self.status_message = Some(format!("Import failed: {e}"));
                return false;
            }
        };
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("preset");
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let imported: Vec<Preset> = if ext == "rngrade" {
            match rn_grade::parse_rngrade(&bytes) {
                Ok(grade) => match serde_json::to_value(&grade.settings) {
                    Ok(settings) => vec![Preset {
                        id: format!("user.import-{}", self.presets.len() + 1),
                        name: path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Imported")
                            .to_string(),
                        group: "Imported".to_string(),
                        settings,
                        favorite: false,
                        builtin: false,
                    }],
                    Err(e) => {
                        self.status_message = Some(format!("Import failed: {e}"));
                        return false;
                    }
                },
                Err(e) => {
                    self.status_message = Some(format!("Import failed: {e}"));
                    return false;
                }
            }
        } else {
            match rn_grade::parse_lcpreset(name, &bytes) {
                Ok(list) => list,
                Err(e) => {
                    self.status_message = Some(format!("Import failed: {e}"));
                    return false;
                }
            }
        };
        let mut count = 0;
        for mut p in imported {
            p.builtin = false;
            p.favorite = false;
            if self.presets.iter().any(|q| q.id == p.id) {
                p.id = format!("user.import-{}-{}", self.presets.len() + 1, count + 1);
            }
            self.presets.push(p);
            count += 1;
        }
        self.save_user_presets();
        self.status_message = Some(format!(
            "Imported {count} preset(s) from {}",
            path.file_name().and_then(|s| s.to_str()).unwrap_or(name)
        ));
        count > 0
    }

    pub fn export_current_preset_dialog(&mut self) -> bool {
        let Some(path) = self.file_dialog.save_preset_file("render-night-grade") else {
            return false;
        };
        let preset = Preset {
            id: "export.current".to_string(),
            name: "Current Grade".to_string(),
            group: "Render Night".to_string(),
            settings: self.settings.clone(),
            favorite: false,
            builtin: false,
        };
        match rn_grade::to_lcpreset(&[preset]) {
            Ok(json) => {
                if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                    let _ = std::fs::create_dir_all(parent);
                }
                match std::fs::write(&path, json) {
                    Ok(()) => {
                        self.status_message = Some(format!(
                            "Exported preset to {}",
                            path.file_name().and_then(|s| s.to_str()).unwrap_or("file")
                        ));
                        true
                    }
                    Err(e) => {
                        self.status_message = Some(format!("Export failed: {e}"));
                        false
                    }
                }
            }
            Err(e) => {
                self.status_message = Some(format!("Export failed: {e}"));
                false
            }
        }
    }

    // ---- copy/paste by group --------------------------------------------
    pub fn open_group_popup(&mut self, paste: bool) {
        let selected: BTreeSet<String> = if paste {
            self.clipboard
                .as_ref()
                .map(|(_, groups)| groups.iter().map(|g| g.key().to_string()).collect())
                .unwrap_or_else(|| {
                    GradeGroup::ALL
                        .iter()
                        .map(|g| g.key().to_string())
                        .collect()
                })
        } else {
            GradeGroup::ALL
                .iter()
                .map(|g| g.key().to_string())
                .collect()
        };
        self.group_popup = Some(GroupPopup { paste, selected });
    }

    pub fn toggle_group_selection(&mut self, key: &str) {
        if let Some(p) = self.group_popup.as_mut() {
            if !p.selected.remove(key) {
                p.selected.insert(key.to_string());
            }
        }
    }

    pub fn confirm_group_popup(&mut self) {
        let Some(popup) = self.group_popup.take() else {
            return;
        };
        let selected: Vec<GradeGroup> = popup
            .selected
            .iter()
            .filter_map(|k| GradeGroup::from_key(k))
            .collect();
        if popup.paste {
            self.paste_groups(&selected);
        } else {
            self.copy_groups(&selected);
        }
    }

    pub fn copy_groups(&mut self, groups: &[GradeGroup]) -> bool {
        if groups.is_empty() {
            self.status_message = Some("Select at least one group to copy.".into());
            return false;
        }
        let mut root = Map::new();
        for g in groups {
            let mut sub = Map::new();
            for path in g.paths() {
                if let Some(v) = get_path(&self.settings, path) {
                    sub.insert((*path).to_string(), v.clone());
                }
            }
            root.insert(g.key().to_string(), Value::Object(sub));
        }
        self.clipboard = Some((Value::Object(root), groups.to_vec()));
        self.status_message = Some(format!("Copied {} group(s)", groups.len()));
        true
    }

    pub fn paste_groups(&mut self, groups: &[GradeGroup]) -> bool {
        let Some((data, _copied)) = self.clipboard.clone() else {
            self.status_message = Some("Nothing copied yet.".into());
            return false;
        };
        let before = self.settings.clone();
        let mut applied = 0;
        for g in groups {
            let Some(sub) = data.get(g.key()).and_then(|v| v.as_object()) else {
                continue;
            };
            for (path, value) in sub {
                set_path(&mut self.settings, path, value.clone());
                applied += 1;
            }
        }
        if applied == 0 {
            self.status_message = Some("No copied groups selected to paste.".into());
            return false;
        }
        let changed = self.commit_before(before);
        if changed {
            self.status_message = Some(format!("Pasted {} group(s)", groups.len()));
        }
        changed
    }

    // ---- keyboard shortcuts ---------------------------------------------
    pub fn handle_key(
        &mut self,
        key: &str,
        key_char: Option<&str>,
        ctrl: bool,
        shift: bool,
        alt: bool,
    ) -> bool {
        let k = if key.len() > 1 {
            key.to_ascii_lowercase()
        } else {
            key.to_string()
        };
        let ch = key_char.or(if key.len() == 1 { Some(key) } else { None });
        if self.group_popup.is_some() && k == "escape" {
            self.group_popup = None;
            return true;
        }
        if ctrl {
            match (k.as_str(), shift, alt) {
                ("z", false, false) => {
                    self.undo();
                    true
                }
                ("z", true, false) | ("y", false, false) => {
                    self.redo();
                    true
                }
                ("c", true, false) => {
                    self.open_group_popup(false);
                    true
                }
                ("v", true, false) => {
                    self.open_group_popup(true);
                    true
                }
                ("r", true, false) => {
                    self.reset_all();
                    true
                }
                ("0", false, false) | ("0", true, false) => {
                    self.fit = true;
                    self.zoom = 1.0;
                    self.pan_x = 0.0;
                    self.pan_y = 0.0;
                    true
                }
                ("0", false, true) => {
                    self.fit = false;
                    self.zoom = 1.0;
                    self.pan_x = 0.0;
                    self.pan_y = 0.0;
                    true
                }
                _ => false,
            }
        } else if alt {
            false
        } else {
            // Timeline transport shortcuts (G3). K stops, L starts/cycles
            // forward and J starts/cycles reverse playback; while stopped the
            // upstream J clipping toggle stays on plain J (Shift+J shuttles
            // reverse from a stop).
            match k.as_str() {
                "left" | "arrowleft" | "ArrowLeft" => {
                    self.step_frame(-1);
                    return true;
                }
                "right" | "arrowright" | "ArrowRight" => {
                    self.step_frame(1);
                    return true;
                }
                "home" | "Home" => {
                    let (lo, _) = self.frame_range();
                    self.set_frame_index(lo);
                    return true;
                }
                "end" | "End" => {
                    let (_, hi) = self.frame_range();
                    self.set_frame_index(hi);
                    return true;
                }
                "space" | "Space" => {
                    self.toggle_play();
                    return true;
                }
                "k" => {
                    self.shuttle("k");
                    return true;
                }
                "l" => {
                    self.shuttle("l");
                    return true;
                }
                "i" => {
                    self.set_in_marker();
                    return true;
                }
                "o" => {
                    self.set_out_marker();
                    return true;
                }
                "x" => {
                    self.clear_markers();
                    return true;
                }
                _ => {}
            }
            if matches!(ch, Some("i")) || matches!(ch, Some("I")) {
                self.set_in_marker();
                return true;
            }
            if matches!(ch, Some("o")) || matches!(ch, Some("O")) {
                self.set_out_marker();
                return true;
            }
            if matches!(ch, Some("k")) || matches!(ch, Some("K")) {
                self.shuttle("k");
                return true;
            }
            if matches!(ch, Some("l")) || matches!(ch, Some("L")) {
                self.shuttle("l");
                return true;
            }
            if (matches!(ch, Some("j")) || matches!(ch, Some("J")))
                && (shift || self.timeline.playing)
            {
                self.shuttle("j");
                return true;
            }
            match (ch, k.as_str(), shift) {
                (Some("\\"), _, false) | (_, "backslash", false) => {
                    self.show_original = !self.show_original;
                    true
                }
                (Some("Y"), _, _) | (_, "Y", _) | (Some("y"), _, true) | (_, "y", true) => {
                    self.compare = if self.compare == CompareMode::Split {
                        CompareMode::Off
                    } else {
                        CompareMode::Split
                    };
                    true
                }
                (Some("y"), _, false) | (_, "y", false) => {
                    self.show_original = false;
                    self.compare = if self.compare == CompareMode::SideBySide {
                        CompareMode::Off
                    } else {
                        CompareMode::SideBySide
                    };
                    true
                }
                (Some("j"), _, false) | (Some("J"), _, false) | (_, "j", false) => {
                    self.show_clipping = !self.show_clipping;
                    true
                }
                (Some("v"), _, false) | (Some("V"), _, false) | (_, "v", false) => {
                    self.toggle_treatment();
                    true
                }
                (Some("w"), _, false) | (Some("W"), _, false) | (_, "w", false) => {
                    self.eyedropper = !self.eyedropper;
                    true
                }
                (Some("A"), _, true) | (_, "a", true) => {
                    self.apply_auto();
                    true
                }
                (Some("z"), _, false) | (Some("Z"), _, false) | (_, "z", false) => {
                    self.fit = !self.fit;
                    if self.fit {
                        self.zoom = 1.0;
                        self.pan_x = 0.0;
                        self.pan_y = 0.0;
                    } else {
                        self.zoom = 1.0;
                    }
                    true
                }
                _ => false,
            }
        }
    }

    pub fn is_bw(&self) -> bool {
        get_path(&self.settings, "treatment")
            .and_then(|v| v.as_str())
            .map(|s| s.eq_ignore_ascii_case("bw"))
            .unwrap_or(false)
    }

    pub fn toggle_treatment(&mut self) {
        let before = self.settings.clone();
        let bw = self.is_bw();
        set_path(
            &mut self.settings,
            "treatment",
            serde_json::json!(if bw { "color" } else { "bw" }),
        );
        self.commit_before(before);
    }

    pub fn current_frame_label(&self) -> String {
        let f = self.current_frame();
        format!(
            "{} ({}/{})",
            f.file_name,
            self.frame_index + 1,
            self.frames.len()
        )
    }
}

fn settings_value_hash(v: &Value, device: DevicePreference) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    match serde_json::to_vec(v) {
        Ok(bytes) => bytes.hash(&mut h),
        Err(_) => 0u8.hash(&mut h),
    }
    let dev = match device {
        DevicePreference::Auto => 0u8,
        DevicePreference::Gpu => 1,
        DevicePreference::Cpu => 2,
    };
    dev.hash(&mut h);
    h.finish()
}

fn srgb_to_linear(c: u8) -> f64 {
    let x = c as f64 / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

fn wb_for_linear(avg: [f64; 3]) -> (f64, f64) {
    let [r, g, b] = avg;
    let rb = r + b;
    let warm = if rb > 1e-9 {
        ((r - b) / rb).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let temp_rel = (-warm * 70.0).clamp(-100.0, 100.0);
    let mid = (r + b) * 0.5;
    let gb = g + mid;
    let green = if gb > 1e-9 {
        ((g - mid) / gb).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let tint = (green * 80.0).clamp(-100.0, 100.0);
    (temp_rel, tint)
}

fn wb_for_neutral(rgb: [u8; 3]) -> (f64, f64) {
    wb_for_linear([
        srgb_to_linear(rgb[0]),
        srgb_to_linear(rgb[1]),
        srgb_to_linear(rgb[2]),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_come_from_upstream_with_expected_port_v1_counts() {
        assert_eq!(LIGHT_CONTROLS.len(), 6);
        assert_eq!(COLOR_CONTROLS.len(), 4);
        assert_eq!(CURVE_PARAM_CONTROLS.len(), 8);
        assert_eq!(EFFECTS_CONTROLS.len(), 3);
        assert_eq!(VIGNETTE_CONTROLS.len(), 5);
        assert_eq!(GRAIN_CONTROLS.len(), 3);
        assert_eq!(DETAIL_SHARPEN_CONTROLS.len(), 4);
        assert_eq!(DETAIL_NR_CONTROLS.len(), 6);
        assert_eq!(spec("light.exposure").min, -5.0);
        assert_eq!(spec("light.exposure").max, 5.0);
        assert_eq!(spec("light.exposure").default, 0.0);
        let rel = display_spec("wb.temp");
        assert_eq!((rel.min, rel.max, rel.default), (-100.0, 100.0, 0.0));
    }

    #[test]
    fn settings_paths_round_trip() {
        let mut v = serde_json::to_value(rn_grade::DevelopSettings::default()).unwrap();
        assert!(write_control(&mut v, "light.exposure", 0.5));
        assert_eq!(read_control(&v, "light.exposure"), 0.5);
        assert!(write_control(&mut v, "wb.temp", 25.0));
        assert!((read_control(&v, "wb.temp") - 25.0).abs() < 0.01);
        assert!(write_control(&mut v, "detail.sharpenAmount", 30.0));
        assert_eq!(read_control(&v, "detail.sharpenAmount"), 30.0);
        assert!(write_control(&mut v, "bw.red", 15.0));
        assert_eq!(read_control(&v, "bw.red"), 15.0);
        assert!(write_control(&mut v, "mixer.red.hue", -20.0));
        assert_eq!(read_control(&v, "mixer.red.hue"), -20.0);
        assert!(write_control(&mut v, "curve.splitMid", 55.0));
        assert_eq!(read_control(&v, "curve.splitMid"), 55.0);
        assert_eq!(
            get_path(&v, "bw_mix.red").and_then(|x| x.as_f64()),
            Some(15.0)
        );
    }
}
