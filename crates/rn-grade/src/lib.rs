//! `rn-grade`: the Quick Grade engine adapter over vendored LightCraft 0.23.0.
//!
//! Thin adapter: the grading maths lives in `third_party/lightcraft/` (upstream
//! commit `6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025`, MIT OR Apache-2.0). This
//! crate adds:
//! - an 8-bit identity pass-through (default settings reproduce an untouched
//!   8-bit PNG/TIFF/JPEG decode bit-for-bit),
//! - EXR input and output with the `exr` crate (upstream codecs does not open EXR),
//! - CPU/GPU device selection with a reported CPU fallback (and `set_gpu_enabled(false)`),
//! - the sequence-stable plan hook (`SequenceStablePlan`, patch 1 stubbed with TODO).
//!
//! The skeleton renders a single frame/sequence. Settings versioning, sidecars,
//! migrations and the full test matrix are later G1 work.

pub mod exr;
pub mod sequence;

use std::path::Path;
use std::sync::Arc;

use lightcraft_develop::DevelopSettings;
use lightcraft_pipeline::output::{DeepSamples, OutputDepth};
use lightcraft_pipeline::{RenderRequest, SourceInfo};
use lightcraft_raster::{Rgb32f, Rgba8};
use serde::{Deserialize, Serialize};

pub use sequence::SequenceStablePlan;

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
}

pub type Result<T> = std::result::Result<T, GradeError>;

/// Which device the caller prefers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DevicePreference {
    /// Try the GPU, fall back to the CPU, and report which one ran.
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
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            device: DevicePreference::Auto,
            sequence_stable: true,
            plan: None,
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

fn resolved_settings<'a>(
    info: &SourceInfo,
    settings: &'a DevelopSettings,
    options: &'a RenderOptions,
) -> std::borrow::Cow<'a, DevelopSettings> {
    match (&options.plan, options.sequence_stable) {
        (Some(plan), true) => std::borrow::Cow::Owned(plan.apply(settings, info)),
        _ => std::borrow::Cow::Borrowed(settings),
    }
}

fn render_request(width: usize, height: usize) -> RenderRequest {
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
    let mut fallback_reason = None;
    if options.device != DevicePreference::Cpu {
        match lightcraft_gpu::try_render(&arc, info, settings, req, None) {
            Ok(r) => {
                return RenderOutcome {
                    image: r.image,
                    device_used: DeviceUsed::Gpu,
                    fallback_reason: None,
                    identity_pass_through: false,
                };
            }
            Err(fallback) => {
                let reason = match fallback.reason() {
                    Some(text) => text.to_string(),
                    None => lightcraft_gpu::unavailable_reason()
                        .unwrap_or_else(|| "GPU not tried for this request".to_string()),
                };
                fallback_reason = Some(reason);
            }
        }
    }
    let rendered = lightcraft_pipeline::render(&arc, info, settings, req);
    RenderOutcome {
        image: rendered.image,
        device_used: DeviceUsed::Cpu,
        fallback_reason,
        identity_pass_through: false,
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
fn decode_input(bytes: &[u8]) -> Result<(Rgb32f, Option<Rgba8>, SourceInfo)> {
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
    let (working, _, info) = decode_input(input)?;
    let resolved = resolved_settings(&info, settings, options);
    let mut req = render_request(working.width, working.height);
    req.depth = OutputDepth::F32Linear;
    let rendered = lightcraft_pipeline::render(&working, &info, &resolved, &req);
    let deep = rendered
        .deep
        .ok_or_else(|| GradeError::Render("upstream returned no linear float output".into()))?;
    let samples = match &deep.samples {
        DeepSamples::F32(v) => v,
        DeepSamples::U16(_) => {
            return Err(GradeError::Render(
                "upstream returned 16-bit output for a float request".into(),
            ));
        }
    };
    exr::write_exr_bytes(deep.width, deep.height, samples)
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
pub fn set_gpu_enabled(enabled: bool) {
    lightcraft_gpu::set_enabled(enabled);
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
/// Returns true when GPU work is idle within the timeout.
pub fn shutdown_gpu() -> bool {
    lightcraft_gpu::begin_shutdown();
    lightcraft_gpu::wait_idle(std::time::Duration::from_secs(10))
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
