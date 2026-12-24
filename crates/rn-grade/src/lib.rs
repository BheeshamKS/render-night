//! `rn-grade`: the Quick Grade engine adapter over vendored LightCraft 0.23.0.
//!
//! Thin adapter: the grading maths lives in `third_party/lightcraft/` (upstream
//! commit `6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025`, MIT OR Apache-2.0). This
//! crate adds:
//! - an 8-bit identity pass-through (default settings reproduce an untouched
//!   8-bit PNG/TIFF/JPEG decode bit-for-bit),
//! - EXR input and output with the `exr` crate (upstream codecs does not open EXR),
//! - CPU/GPU device selection with a reported CPU fallback (and `set_gpu_enabled(false)`),
//!   plus Auto benchmark and per-resolution cache,
//! - the sequence-stable plan hook (`SequenceStablePlan`, patch 1 stubbed with TODO),
//! - versioned `GradeSettings` with migrations, named-version sidecars (A/B),
//!   sequence discovery, per-frame grain seed, and `.rngrade`/`.lcpreset` files.

pub mod builtin;
pub mod device;
pub mod discover;
pub mod export;
pub mod exr;
pub mod presets;
pub mod sequence;
pub mod settings;
pub mod sidecar;
pub mod staged;

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use lightcraft_pipeline::output::{DeepSamples, OutputDepth};
use lightcraft_pipeline::{RenderRequest, SourceInfo};
use lightcraft_raster::Rgb32f;
use serde::{Deserialize, Serialize};

pub use builtin::{builtin_presets, builtin_profiles, ProfileInfo};
pub use device::{clear_device_cache, device_decision, device_decisions, DeviceDecision};
pub use discover::{discover_sequence, DiscoveredSequence, FrameEntry};
pub use export::{export_frame_bytes, ExportFormat, ExportFrame, ExportOptions};
/// Upstream control list (id, label, section, range, default, step, decimals,
/// track) and its exact formatting/position helpers. The Edit panel is drawn
/// directly from these specs; no range or default is typed in `rn-app`.
pub use lightcraft_develop::controls;
pub use lightcraft_develop::{ControlSpec, DevelopSettings, KelvinScale, Preset, Section, Track};
pub use lightcraft_raster::Rgba8;
pub use presets::{
    apply_preset, apply_preset_to_grade, export_lcpreset, export_rngrade, import_lcpreset,
    import_rngrade, parse_lcpreset, parse_rngrade, preset_from_settings, to_lcpreset, to_rngrade,
};
pub use sequence::SequenceStablePlan;
pub use settings::{GradeSettings, GRADE_SCHEMA_VERSION};
pub use sidecar::{AbSlot, GradeSidecar, GradeVersionFile};
pub use staged::{stage_diff, StageDirty, StagedRenderer};

/// Vendored LightCraft version and commit.
pub const UPSTREAM_VERSION: &str = "0.23.0";
pub const UPSTREAM_COMMIT: &str = "6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025";

/// Errors from the grade engine.
#[derive(Debug, thiserror::Error)]
pub enum GradeError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("image decode failed: {0}")]
    Decode(String),
    #[error("image encode failed: {0}")]
    Encode(String),
    #[error("EXR error: {0}")]
    Exr(String),
    #[error("render failed: {0}")]
    Render(String),
    #[error("settings error: {0}")]
    Settings(String),
    #[error("sidecar error: {0}")]
    Sidecar(String),
    #[error("preset error: {0}")]
    Preset(String),
    #[error("sequence error: {0}")]
    Sequence(String),
}

pub type Result<T> = std::result::Result<T, GradeError>;

/// Which device the caller prefers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DevicePreference {
    /// Benchmark CPU and GPU once per pixel size, cache the faster device,
    /// and fall back to the CPU when the GPU is unavailable or fails.
    #[default]
    Auto,
    /// Prefer the GPU, still fall back to the CPU on any wgpu error.
    Gpu,
    /// CPU only; never touch the GPU.
    Cpu,
}

/// Which device actually rendered the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceUsed {
    Cpu,
    Gpu,
}

impl DeviceUsed {
    pub fn as_str(self) -> &'static str {
        match self {
            DeviceUsed::Cpu => "cpu",
            DeviceUsed::Gpu => "gpu",
        }
    }
}

/// Options for one render.
#[derive(Clone, Debug)]
pub struct RenderOptions {
    /// Auto / GPU / CPU preference (see [`DevicePreference`]).
    pub device: DevicePreference,
    /// Sequence-stable mode. On by default (G1); it only acts when a
    /// [`SequenceStablePlan`] is supplied. Without a plan it is a no-op.
    pub sequence_stable: bool,
    /// Frozen analysis from the sequence's reference frame.
    pub plan: Option<SequenceStablePlan>,
    /// Frame number for deterministic per-frame film grain (`grain.seed`).
    /// `None` keeps the seed stored in the settings (default 0).
    pub frame_number: Option<u64>,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            device: DevicePreference::Auto,
            sequence_stable: true,
            plan: None,
            frame_number: None,
        }
    }
}

impl RenderOptions {
    pub fn cpu() -> Self {
        Self {
            device: DevicePreference::Cpu,
            ..Self::default()
        }
    }
}

/// Result of rendering one frame to 8-bit display sRGB.
#[derive(Clone, Debug)]
pub struct RenderOutcome {
    /// 8-bit sRGB pixels (alpha 255).
    pub image: Rgba8,
    /// Device that produced the pixels.
    pub device_used: DeviceUsed,
    /// Why the CPU rendered instead of the GPU (`None` when the GPU was not
    /// requested, was used, or the CPU was chosen explicitly).
    pub fallback_reason: Option<String>,
    /// True when default settings used the identity pass-through (untouched
    /// 8-bit source pixels copied directly).
    pub identity_pass_through: bool,
}

/// What an input byte stream is, for the grade engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    /// Any format upstream `lightcraft-codecs` decodes (PNG, JPEG, TIFF, ...).
    Standard,
    /// OpenEXR, read by the `exr` crate (upstream codecs cannot open it).
    Exr,
}

impl InputKind {
    pub fn sniff(bytes: &[u8]) -> Self {
        if exr::is_exr(bytes) {
            InputKind::Exr
        } else {
            InputKind::Standard
        }
    }
}

pub(crate) fn resolved_settings<'a>(
    info: &SourceInfo,
    settings: &'a DevelopSettings,
    options: &'a RenderOptions,
) -> std::borrow::Cow<'a, DevelopSettings> {
    let mut resolved = match (&options.plan, options.sequence_stable) {
        (Some(plan), true) => std::borrow::Cow::Owned(plan.apply(settings, info)),
        _ => std::borrow::Cow::Borrowed(settings),
    };
    if let Some(frame) = options.frame_number {
        let seed = u32::try_from(frame).unwrap_or(u32::MAX);
        resolved.to_mut().grain.seed = seed;
    }
    resolved
}

pub(crate) fn gpu_failure_reason(fallback: &lightcraft_gpu::Fallback) -> String {
    match fallback.reason() {
        Some(text) => text.to_string(),
        None => lightcraft_gpu::unavailable_reason()
            .unwrap_or_else(|| "GPU not tried for this request".to_string()),
    }
}

fn render_cpu_image(
    arc: &Arc<Rgb32f>,
    info: &SourceInfo,
    settings: &DevelopSettings,
    req: &RenderRequest,
) -> Rgba8 {
    lightcraft_pipeline::render(arc, info, settings, req).image
}

pub(crate) fn render_request(width: usize, height: usize) -> RenderRequest {
    RenderRequest::exact(width, height)
}

fn render_working_inner(
    source: &Rgb32f,
    info: &SourceInfo,
    settings: &DevelopSettings,
    options: &RenderOptions,
    req: &RenderRequest,
) -> RenderOutcome {
    let arc = Arc::new(source.clone());
    match options.device {
        DevicePreference::Cpu => RenderOutcome {
            image: render_cpu_image(&arc, info, settings, req),
            device_used: DeviceUsed::Cpu,
            fallback_reason: None,
            identity_pass_through: false,
        },
        DevicePreference::Gpu => {
            match lightcraft_gpu::try_render(&arc, info, settings, req, None) {
                Ok(r) => RenderOutcome {
                    image: r.image,
                    device_used: DeviceUsed::Gpu,
                    fallback_reason: None,
                    identity_pass_through: false,
                },
                Err(fallback) => RenderOutcome {
                    image: render_cpu_image(&arc, info, settings, req),
                    device_used: DeviceUsed::Cpu,
                    fallback_reason: Some(gpu_failure_reason(&fallback)),
                    identity_pass_through: false,
                },
            }
        }
        DevicePreference::Auto => render_auto(&arc, info, settings, req),
    }
}

/// Auto: use the cached per-resolution decision, or benchmark once.
fn render_auto(
    arc: &Arc<Rgb32f>,
    info: &SourceInfo,
    settings: &DevelopSettings,
    req: &RenderRequest,
) -> RenderOutcome {
    let key = (arc.width, arc.height);
    let mut decision = device::lookup(key.0, key.1);
    if decision.is_none() {
        let _guard = device::bench_lock();
        decision = device::lookup(key.0, key.1);
        if decision.is_none() {
            return benchmark_auto(arc, info, settings, req, key);
        }
    }
    let decision = decision.expect("decision checked above");
    match decision.device {
        DeviceUsed::Cpu => RenderOutcome {
            image: render_cpu_image(arc, info, settings, req),
            device_used: DeviceUsed::Cpu,
            fallback_reason: decision.reason,
            identity_pass_through: false,
        },
        DeviceUsed::Gpu => match lightcraft_gpu::try_render(arc, info, settings, req, None) {
            Ok(r) => RenderOutcome {
                image: r.image,
                device_used: DeviceUsed::Gpu,
                fallback_reason: None,
                identity_pass_through: false,
            },
            Err(fallback) => {
                let reason = gpu_failure_reason(&fallback);
                let cpu_ms = decision.cpu_ms;
                device::store(
                    key.0,
                    key.1,
                    DeviceDecision {
                        device: DeviceUsed::Cpu,
                        cpu_ms,
                        gpu_ms: decision.gpu_ms,
                        reason: Some(reason.clone()),
                    },
                );
                RenderOutcome {
                    image: render_cpu_image(arc, info, settings, req),
                    device_used: DeviceUsed::Cpu,
                    fallback_reason: Some(reason),
                    identity_pass_through: false,
                }
            }
        },
    }
}

/// Benchmark both devices once for a new pixel size and cache the faster one.
/// The GPU gets one untimed warm-up render first (shader/module upload) so the
/// timed comparison reflects steady-state grading of a sequence.
fn benchmark_auto(
    arc: &Arc<Rgb32f>,
    info: &SourceInfo,
    settings: &DevelopSettings,
    req: &RenderRequest,
    key: (usize, usize),
) -> RenderOutcome {
    let warm = lightcraft_gpu::try_render(arc, info, settings, req, None);
    match warm {
        Ok(_) => {
            let cpu_start = Instant::now();
            let cpu_image = render_cpu_image(arc, info, settings, req);
            let cpu_ms = cpu_start.elapsed().as_secs_f64() * 1e3;

            let gpu_start = Instant::now();
            let timed_gpu = lightcraft_gpu::try_render(arc, info, settings, req, None);
            let gpu_ms = gpu_start.elapsed().as_secs_f64() * 1e3;
            match timed_gpu {
                Ok(gpu) => {
                    let use_gpu = gpu_ms < cpu_ms;
                    let decision = DeviceDecision {
                        device: if use_gpu {
                            DeviceUsed::Gpu
                        } else {
                            DeviceUsed::Cpu
                        },
                        cpu_ms,
                        gpu_ms: Some(gpu_ms),
                        reason: None,
                    };
                    device::store(key.0, key.1, decision);
                    RenderOutcome {
                        image: if use_gpu { gpu.image } else { cpu_image },
                        device_used: if use_gpu {
                            DeviceUsed::Gpu
                        } else {
                            DeviceUsed::Cpu
                        },
                        fallback_reason: None,
                        identity_pass_through: false,
                    }
                }
                Err(fallback) => {
                    let reason = gpu_failure_reason(&fallback);
                    device::store(
                        key.0,
                        key.1,
                        DeviceDecision {
                            device: DeviceUsed::Cpu,
                            cpu_ms,
                            gpu_ms: None,
                            reason: Some(reason.clone()),
                        },
                    );
                    RenderOutcome {
                        image: cpu_image,
                        device_used: DeviceUsed::Cpu,
                        fallback_reason: Some(reason),
                        identity_pass_through: false,
                    }
                }
            }
        }
        Err(fallback) => {
            let reason = gpu_failure_reason(&fallback);
            let cpu_start = Instant::now();
            let cpu_image = render_cpu_image(arc, info, settings, req);
            let cpu_ms = cpu_start.elapsed().as_secs_f64() * 1e3;
            device::store(
                key.0,
                key.1,
                DeviceDecision {
                    device: DeviceUsed::Cpu,
                    cpu_ms,
                    gpu_ms: None,
                    reason: Some(reason.clone()),
                },
            );
            RenderOutcome {
                image: cpu_image,
                device_used: DeviceUsed::Cpu,
                fallback_reason: Some(reason),
                identity_pass_through: false,
            }
        }
    }
}

/// Render a working-space frame (linear Rec.2020 D65) to 8-bit sRGB.
///
/// Uses the GPU when allowed and working; any GPU failure or unavailability
/// falls back to the CPU and reports why. Never panics on a GPU error.
pub fn render_working(
    source: &Rgb32f,
    info: &SourceInfo,
    settings: &DevelopSettings,
    options: &RenderOptions,
) -> Result<RenderOutcome> {
    let resolved = resolved_settings(info, settings, options);
    let req = render_request(source.width, source.height);
    Ok(render_working_inner(source, info, &resolved, options, &req))
}

/// Decode input bytes, using the EXR reader when sniffed as EXR.
///
/// Returns working-space pixels plus, for standard formats and untouched
/// 8-bit default output, the exact decoded sRGB pixels for identity pass-through.
pub(crate) fn decode_input(bytes: &[u8]) -> Result<(Rgb32f, Option<Rgba8>, SourceInfo)> {
    match InputKind::sniff(bytes) {
        InputKind::Exr => {
            let working = exr::read_exr_bytes(bytes)?;
            Ok((working, None, SourceInfo::default()))
        }
        InputKind::Standard => {
            let decoded =
                lightcraft_codecs::decode(bytes, lightcraft_codecs::DecodeOptions::default())
                    .map_err(|e| GradeError::Decode(e.to_string()))?;
            let baseline = decoded.to_srgb8();
            let working = decoded.to_working();
            Ok((working, Some(baseline), SourceInfo::default()))
        }
    }
}

/// Render encoded image bytes (PNG/JPEG/TIFF/EXR) to 8-bit sRGB.
///
/// Identity pass-through: when `settings` equals `DevelopSettings::default()`,
/// the input is a standard 8-bit image and no sequence plan overrides it, the
/// decoded sRGB pixels are returned unchanged (bit-exact round trip).
pub fn render_bytes(
    bytes: &[u8],
    settings: &DevelopSettings,
    options: &RenderOptions,
) -> Result<RenderOutcome> {
    let (working, baseline, info) = decode_input(bytes)?;
    let resolved = resolved_settings(&info, settings, options);
    let identity_requested = *settings == DevelopSettings::default()
        && (options.plan.is_none() || !options.sequence_stable);
    if identity_requested {
        if let Some(image) = baseline {
            return Ok(RenderOutcome {
                image,
                device_used: DeviceUsed::Cpu,
                fallback_reason: None,
                identity_pass_through: true,
            });
        }
    }
    let req = render_request(working.width, working.height);
    Ok(render_working_inner(
        &working, &info, &resolved, options, &req,
    ))
}

/// Read an image file and render it to 8-bit sRGB.
pub fn render_file(
    path: &Path,
    settings: &DevelopSettings,
    options: &RenderOptions,
) -> Result<RenderOutcome> {
    let bytes = std::fs::read(path)?;
    render_bytes(&bytes, settings, options)
}

/// Encode 8-bit sRGB pixels as PNG.
pub fn encode_png(image: &Rgba8) -> Result<Vec<u8>> {
    let meta = lightcraft_codecs::EncodeMeta::default();
    lightcraft_codecs::encode_png(&lightcraft_codecs::EncodeImage::rgba8(image), &meta)
        .map_err(|e| GradeError::Encode(e.to_string()))
}

/// Linear float working output of one rendered frame (RGB interleaved).
#[derive(Clone, Debug)]
pub struct LinearFrame {
    pub width: usize,
    pub height: usize,
    pub samples: Vec<f32>,
}

/// Render an input to upstream's linear float output (`OutputDepth::F32Linear`).
///
/// Output is linear RGB in sRGB/Rec.709 primaries (D65), 32-bit float, target
/// primaries 0..1, gamut mapped. Upstream renders this depth on the CPU only;
/// the GPU path does not handle linear float output.
pub fn render_linear_bytes(
    input: &[u8],
    settings: &DevelopSettings,
    options: &RenderOptions,
) -> Result<LinearFrame> {
    let (working, _, info) = decode_input(input)?;
    let resolved = resolved_settings(&info, settings, options);
    let mut req = render_request(working.width, working.height);
    req.depth = OutputDepth::F32Linear;
    let rendered = lightcraft_pipeline::render(&working, &info, &resolved, &req);
    let deep = rendered
        .deep
        .ok_or_else(|| GradeError::Render("upstream returned no linear float output".into()))?;
    let samples = match &deep.samples {
        DeepSamples::F32(v) => v.clone(),
        DeepSamples::U16(_) => {
            return Err(GradeError::Render(
                "upstream returned 16-bit output for a float request".into(),
            ));
        }
    };
    Ok(LinearFrame {
        width: deep.width,
        height: deep.height,
        samples,
    })
}

/// Render a working-space frame to linear float output with versioned settings.
pub fn render_linear_grade(
    input: &[u8],
    grade: &GradeSettings,
    options: &RenderOptions,
) -> Result<LinearFrame> {
    render_linear_bytes(input, &grade.settings, options)
}

/// Render an encoded input frame to linear float output with versioned settings.
pub fn render_linear_bytes_grade(
    input: &[u8],
    grade: &GradeSettings,
    options: &RenderOptions,
) -> Result<LinearFrame> {
    render_linear_grade(input, grade, options)
}

/// Render an EXR input (or any standard input) to a linear float EXR.
///
/// Output is linear RGB in sRGB/Rec.709 primaries (D65), 32-bit float, from
/// upstream's `OutputDepth::F32Linear` render (target primaries, 0..1, gamut
/// mapped). Upstream renders this depth on the CPU only; the GPU path does not
/// handle linear float output. No 8-bit display encoding is applied.
pub fn render_exr_bytes(
    input: &[u8],
    settings: &DevelopSettings,
    options: &RenderOptions,
) -> Result<Vec<u8>> {
    let linear = render_linear_bytes(input, settings, options)?;
    exr::write_exr_bytes(linear.width, linear.height, &linear.samples)
}

/// Render an image file to a linear float EXR file.
pub fn render_file_to_exr(
    input: &Path,
    output: &Path,
    settings: &DevelopSettings,
    options: &RenderOptions,
) -> Result<()> {
    let bytes = std::fs::read(input)?;
    let exr = render_exr_bytes(&bytes, settings, options)?;
    std::fs::write(output, exr)?;
    Ok(())
}

/// Allow or forbid GPU rendering in this process (the app's GPU preference).
/// `false` forces the CPU path; `try_render` returns `NotTried` and renders fall
/// back with a reason. `true` allows the GPU again when it is otherwise usable.
/// Clears the Auto benchmark cache because device availability changed.
pub fn set_gpu_enabled(enabled: bool) {
    lightcraft_gpu::set_enabled(enabled);
    device::clear_device_cache();
}

/// Whether the GPU path is currently available.
pub fn gpu_available() -> bool {
    lightcraft_gpu::available()
}

/// The GPU adapter name, when one is available.
pub fn gpu_adapter_name() -> Option<String> {
    lightcraft_gpu::adapter_name()
}

/// Why the GPU is unavailable (preference off, no adapter, earlier failure).
pub fn gpu_unavailable_reason() -> Option<String> {
    lightcraft_gpu::unavailable_reason()
}

/// Stop GPU worker threads and wait for GPU work to finish (call at exit).
/// Returns true when GPU work is idle within the timeout. Clears the Auto cache.
pub fn shutdown_gpu() -> bool {
    lightcraft_gpu::begin_shutdown();
    let idle = lightcraft_gpu::wait_idle(std::time::Duration::from_secs(10));
    clear_device_cache();
    idle
}

/// Render a working-space frame with a versioned [`GradeSettings`].
pub fn render_working_grade(
    source: &Rgb32f,
    info: &SourceInfo,
    grade: &GradeSettings,
    options: &RenderOptions,
) -> Result<RenderOutcome> {
    render_working(source, info, &grade.settings, options)
}

/// Render encoded image bytes with a versioned [`GradeSettings`].
pub fn render_bytes_grade(
    bytes: &[u8],
    grade: &GradeSettings,
    options: &RenderOptions,
) -> Result<RenderOutcome> {
    render_bytes(bytes, &grade.settings, options)
}

/// Read an image file and render it with a versioned [`GradeSettings`].
pub fn render_file_grade(
    path: &Path,
    grade: &GradeSettings,
    options: &RenderOptions,
) -> Result<RenderOutcome> {
    render_file(path, &grade.settings, options)
}

/// Render to linear float EXR bytes with a versioned [`GradeSettings`].
pub fn render_exr_bytes_grade(
    input: &[u8],
    grade: &GradeSettings,
    options: &RenderOptions,
) -> Result<Vec<u8>> {
    render_exr_bytes(input, &grade.settings, options)
}

/// Render an image file to a linear float EXR file with a versioned [`GradeSettings`].
pub fn render_file_to_exr_grade(
    input: &Path,
    output: &Path,
    grade: &GradeSettings,
    options: &RenderOptions,
) -> Result<()> {
    render_file_to_exr(input, output, &grade.settings, options)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_pin_is_recorded() {
        assert_eq!(UPSTREAM_VERSION, "0.23.0");
        assert_eq!(UPSTREAM_COMMIT.len(), 40);
    }

    #[test]
    fn input_kind_sniffs_exr_magic() {
        assert_eq!(InputKind::sniff(&[0x76, 0x2f, 0x31, 0x01]), InputKind::Exr);
        assert_eq!(
            InputKind::sniff(&[0x89, b'P', b'N', b'G']),
            InputKind::Standard
        );
        assert_eq!(InputKind::sniff(b"not an image"), InputKind::Standard);
    }
}
