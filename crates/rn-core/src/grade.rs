// Render Night - Quick Grade export job runner (G4)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// One runner shared by the queue engine ("Grade export" job kind) and the
// `render-night grade` CLI. It discovers the source sequence, renders each
// frame through `rn_grade::export` (the same path as the preview), skips
// output files that already exist so a killed run resumes from the first
// missing frame, refuses to write inside the source folder, and optionally
// hands the graded sequence to the existing ffmpeg converter path.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use rn_grade::export::{export_frame_bytes, output_file_name, validate_output_dir, ExportOptions};
use rn_grade::{ExportFormat, GradeSettings};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::convert::{
    detect_sequence, run_convert, CancelToken, ConvertOutcomeStatus, ConvertProgress,
};
use crate::schemas::convert::{ConvertJobConfig, ConvertPreset};

/// Saved configuration of one "Grade export" queue job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GradeJobConfig {
    pub input_dir: String,
    /// Full GradeSettings JSON (wrapper with `settings`).
    pub settings: serde_json::Value,
    pub output_dir: String,
    #[serde(default = "default_format")]
    pub format: String,
    #[serde(default = "default_jpeg_quality")]
    pub jpeg_quality: u8,
    #[serde(default = "default_device")]
    pub device: String,
    #[serde(default)]
    pub also_video: bool,
    #[serde(default)]
    pub video_preset: ConvertPreset,
    #[serde(default = "default_video_quality")]
    pub video_quality: u32,
    #[serde(default = "default_fps")]
    pub fps: f64,
}

fn default_format() -> String {
    "png".to_string()
}
fn default_jpeg_quality() -> u8 {
    92
}
fn default_device() -> String {
    "auto".to_string()
}
fn default_video_quality() -> u32 {
    18
}
fn default_fps() -> f64 {
    24.0
}

impl GradeJobConfig {
    pub fn export_format(&self) -> Result<ExportFormat, String> {
        ExportFormat::from_name(&self.format)
            .ok_or_else(|| format!("unknown export format {:?}", self.format))
    }

    pub fn device_preference(&self) -> rn_grade::DevicePreference {
        match self.device.trim().to_ascii_lowercase().as_str() {
            "gpu" => rn_grade::DevicePreference::Gpu,
            "cpu" => rn_grade::DevicePreference::Cpu,
            _ => rn_grade::DevicePreference::Auto,
        }
    }
}

#[derive(Debug, Clone)]
pub struct GradeProgress {
    pub frames_done: u32,
    pub frames_total: u32,
    pub percent: f64,
    pub eta_seconds: Option<u64>,
    pub current_frame: Option<u64>,
    pub saved_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GradeRunOutcome {
    Completed {
        frames_done: u32,
        video_path: Option<String>,
    },
    Canceled {
        frames_done: u32,
    },
}

/// Parse full grade settings JSON (the wrapper object stored in a job).
pub fn parse_grade_settings(value: &serde_json::Value) -> Result<GradeSettings, String> {
    serde_json::from_value::<GradeSettings>(value.clone())
        .map_err(|e| format!("invalid grade settings: {e}"))
}

/// Resolve `--settings <version|file.rngrade>` and optional `--preset NAME`.
pub fn load_grade_settings(
    input_dir: &Path,
    settings: &str,
    preset: Option<&str>,
) -> Result<GradeSettings, String> {
    let path = Path::new(settings);
    let mut grade = if path.is_file() {
        rn_grade::import_rngrade(path)
            .map_err(|e| format!("read settings {}: {e}", path.display()))?
    } else {
        let sidecar = rn_grade::GradeSidecar::new(input_dir);
        let file = sidecar.load(settings).map_err(|e| {
            format!(
                "load version {settings:?} from {}: {e}",
                input_dir.display()
            )
        })?;
        file.active_settings().clone()
    };
    if let Some(name) = preset {
        let wanted = name.trim().to_ascii_lowercase();
        let found = rn_grade::builtin_presets()
            .into_iter()
            .find(|p| p.id.to_ascii_lowercase() == wanted || p.name.to_ascii_lowercase() == wanted)
            .ok_or_else(|| format!("unknown preset {name:?}"))?;
        rn_grade::apply_preset_to_grade(&mut grade, &found, 1.0)
            .map_err(|e| format!("apply preset {name:?}: {e}"))?;
    }
    Ok(grade)
}

/// Run a grade export for a folder. Existing output files are skipped, so a
/// rerun after a crash starts at the first missing frame. Returns the output
/// folder and the optional video path.
#[allow(clippy::too_many_arguments)]
pub fn run_grade_folder(
    input_dir: &Path,
    grade: &GradeSettings,
    output_dir: &Path,
    format: ExportFormat,
    opts: &GradeRunConfig,
    cancel: &CancelToken,
    paused: Option<&AtomicBool>,
    mut progress: impl FnMut(GradeProgress),
) -> Result<GradeRunOutcome, String> {
    let seq = rn_grade::discover_sequence(input_dir)
        .map_err(|e| format!("discover sequence in {}: {e}", input_dir.display()))?;
    if seq.frames.is_empty() {
        return Err(format!("no image frames found in {}", input_dir.display()));
    }
    let out_dir = validate_output_dir(input_dir, output_dir).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&out_dir)
        .map_err(|e| format!("create output folder {}: {e}", out_dir.display()))?;

    let total = seq.frames.len() as u32;
    let export_opts = ExportOptions {
        format,
        jpeg_quality: opts.jpeg_quality,
        dither: true,
        device: opts.device,
        sequence_stable: true,
        plan: None,
    };
    let started = std::time::Instant::now();
    let mut done = 0u32;
    let mut last_frame: Option<u64> = None;

    for (i, frame) in seq.frames.iter().enumerate() {
        if cancel.is_cancelled() {
            return Ok(GradeRunOutcome::Canceled { frames_done: done });
        }
        if let Some(flag) = paused {
            while flag.load(Ordering::SeqCst) && !cancel.is_cancelled() {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            if cancel.is_cancelled() {
                return Ok(GradeRunOutcome::Canceled { frames_done: done });
            }
        }
        let source_name = frame
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("frame");
        let dest = out_dir.join(output_file_name(source_name, format));
        if dest.is_file() {
            done += 1;
            last_frame = frame.frame_number;
            let saved = dest.to_string_lossy().to_string();
            let percent = 100.0 * done as f64 / total as f64;
            progress(GradeProgress {
                frames_done: done,
                frames_total: total,
                percent,
                eta_seconds: eta_estimate(done, total, started.elapsed().as_secs_f64()),
                current_frame: last_frame,
                saved_path: Some(saved),
            });
            continue;
        }
        let input = std::fs::read(&frame.path)
            .map_err(|e| format!("read frame {}: {e}", frame.path.display()))?;
        let frame_no = frame.frame_number.unwrap_or(i as u64 + 1);
        let exported = export_frame_bytes(&input, grade, frame_no, &export_opts)
            .map_err(|e| format!("grade frame {}: {e}", frame.path.display()))?;
        // Write to a temp file in the same folder then rename, so a crash
        // never leaves a partial frame that a resume would skip.
        let tmp = dest.with_extension(format!("{}.part", format.extension()));
        std::fs::write(&tmp, &exported.bytes)
            .map_err(|e| format!("write {}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &dest).map_err(|e| format!("finalize {}: {e}", dest.display()))?;
        done += 1;
        last_frame = Some(frame_no);
        let saved = dest.to_string_lossy().to_string();
        let percent = 100.0 * done as f64 / total as f64;
        progress(GradeProgress {
            frames_done: done,
            frames_total: total,
            percent,
            eta_seconds: eta_estimate(done, total, started.elapsed().as_secs_f64()),
            current_frame: last_frame,
            saved_path: Some(saved),
        });
    }

    let mut video_path = None;
    if opts.also_video {
        if cancel.is_cancelled() {
            return Ok(GradeRunOutcome::Canceled { frames_done: done });
        }
        let detected = detect_sequence(&out_dir).ok_or_else(|| {
            format!(
                "no graded image sequence found in {} for video export",
                out_dir.display()
            )
        })?;
        let stem = input_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("graded");
        let video_out = out_dir.join(format!("{stem}.{}", opts.video_preset.extension()));
        let cfg = ConvertJobConfig {
            input_dir: out_dir.to_string_lossy().to_string(),
            input_pattern: detected.pattern,
            start_number: detected.start_number,
            frame_count: detected.frame_count,
            fps: opts.fps,
            preset: opts.video_preset,
            quality: opts.video_quality,
            output_path: video_out.to_string_lossy().to_string(),
        };
        let vid = video_out.clone();
        let outcome = run_convert(&cfg, cancel, |p: ConvertProgress| {
            progress(GradeProgress {
                frames_done: done,
                frames_total: total,
                percent: 100.0,
                eta_seconds: p.eta_seconds,
                current_frame: last_frame,
                saved_path: Some(vid.to_string_lossy().to_string()),
            });
        })
        .map_err(|e| format!("video export: {e}"))?;
        if outcome.status != ConvertOutcomeStatus::Completed {
            return Ok(GradeRunOutcome::Canceled { frames_done: done });
        }
        video_path = Some(video_out.to_string_lossy().to_string());
    }
    Ok(GradeRunOutcome::Completed {
        frames_done: done,
        video_path,
    })
}

#[derive(Debug, Clone)]
pub struct GradeRunConfig {
    pub jpeg_quality: u8,
    pub device: rn_grade::DevicePreference,
    pub also_video: bool,
    pub video_preset: ConvertPreset,
    pub video_quality: u32,
    pub fps: f64,
}

impl Default for GradeRunConfig {
    fn default() -> Self {
        Self {
            jpeg_quality: 92,
            device: rn_grade::DevicePreference::Auto,
            also_video: false,
            video_preset: ConvertPreset::Mp4H264,
            video_quality: 18,
            fps: 24.0,
        }
    }
}

impl From<&GradeJobConfig> for GradeRunConfig {
    fn from(c: &GradeJobConfig) -> Self {
        Self {
            jpeg_quality: c.jpeg_quality,
            device: c.device_preference(),
            also_video: c.also_video,
            video_preset: c.video_preset,
            video_quality: c.video_quality,
            fps: c.fps,
        }
    }
}

fn eta_estimate(done: u32, total: u32, elapsed: f64) -> Option<u64> {
    if done == 0 || done >= total || elapsed <= 0.0 {
        return None;
    }
    let per = elapsed / done as f64;
    Some(((total - done) as f64 * per).round().max(0.0) as u64)
}

/// Output path helper used by the GUI and tests.
pub fn default_grade_output_dir(input_dir: &Path) -> PathBuf {
    rn_grade::export::default_output_dir(input_dir)
}
