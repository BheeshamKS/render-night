// Render Night - Quick Grade export (formats, dither, naming, output safety)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// One frame in, one encoded file out. The queue "Grade export" job kind, the
// `render-night grade` CLI and the tests all use this single path so exported
// pixels match the preview pipeline.
//
// Device notes (see docs/grade-perf.md):
// - Image formats rendered on the GPU/CPU display path (PNG 8-bit) use the
//   same `render_bytes_grade` call as the preview (identity pass-through for
//   untouched defaults).
// - Formats that need the linear float working output (PNG/TIFF 16-bit,
//   TIFF/JPEG 8-bit with triangular dither, EXR) use upstream's linear F32
//   render, which is CPU only (the GPU path does not return float output).

use std::path::{Path, PathBuf};

use lightcraft_codecs::{
    encode_jpeg, encode_png as codecs_encode_png, encode_tiff, ChromaSubsampling, EncodeImage,
    EncodeMeta, Samples, TiffCompression,
};
use serde::{Deserialize, Serialize};

use crate::{
    encode_png, render_bytes_grade, render_linear_bytes_grade, DevicePreference, DeviceUsed,
    GradeError, GradeSettings, RenderOptions, Result,
};

/// Output format for a graded frame sequence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    /// PNG 8-bit sRGB (default image sequence format).
    #[default]
    Png,
    /// PNG 16-bit sRGB (linear float render, triangular dither).
    Png16,
    /// JPEG 8-bit (quality 1-100, linear float render with triangular dither).
    Jpeg,
    /// TIFF 8-bit (linear float render with triangular dither).
    Tiff,
    /// TIFF 16-bit (linear float render, triangular dither).
    Tiff16,
    /// OpenEXR linear float (scene-linear output, CPU).
    Exr,
}

impl ExportFormat {
    pub const ALL: [ExportFormat; 6] = [
        ExportFormat::Png,
        ExportFormat::Png16,
        ExportFormat::Jpeg,
        ExportFormat::Tiff,
        ExportFormat::Tiff16,
        ExportFormat::Exr,
    ];

    /// CLI / settings name.
    pub fn as_str(self) -> &'static str {
        match self {
            ExportFormat::Png => "png",
            ExportFormat::Png16 => "png16",
            ExportFormat::Jpeg => "jpeg",
            ExportFormat::Tiff => "tiff",
            ExportFormat::Tiff16 => "tiff16",
            ExportFormat::Exr => "exr",
        }
    }

    /// Human label for the UI.
    pub fn label(self) -> &'static str {
        match self {
            ExportFormat::Png => "PNG 8-bit",
            ExportFormat::Png16 => "PNG 16-bit",
            ExportFormat::Jpeg => "JPEG",
            ExportFormat::Tiff => "TIFF 8-bit",
            ExportFormat::Tiff16 => "TIFF 16-bit",
            ExportFormat::Exr => "EXR (linear float)",
        }
    }

    /// File extension without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Png | ExportFormat::Png16 => "png",
            ExportFormat::Jpeg => "jpg",
            ExportFormat::Tiff | ExportFormat::Tiff16 => "tif",
            ExportFormat::Exr => "exr",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "png" | "png8" => Some(ExportFormat::Png),
            "png16" => Some(ExportFormat::Png16),
            "jpeg" | "jpg" => Some(ExportFormat::Jpeg),
            "tiff" | "tif" => Some(ExportFormat::Tiff),
            "tiff16" | "tif16" => Some(ExportFormat::Tiff16),
            "exr" => Some(ExportFormat::Exr),
            _ => None,
        }
    }

    /// True for formats that keep only 8 bits per channel (banding risk on
    /// heavy grades).
    pub fn is_8bit(self) -> bool {
        matches!(
            self,
            ExportFormat::Png | ExportFormat::Jpeg | ExportFormat::Tiff
        )
    }

    /// True for formats rendered from the linear float working output.
    pub fn needs_linear(self) -> bool {
        !matches!(self, ExportFormat::Png)
    }
}

/// Options for one exported frame.
#[derive(Clone, Debug)]
pub struct ExportOptions {
    pub format: ExportFormat,
    /// JPEG quality 1-100 (ignored for other formats).
    pub jpeg_quality: u8,
    /// Triangular dither when quantizing linear float to 8/16-bit. On by
    /// default for 8/16-bit integer output; off keeps deterministic round-to-
    /// nearest (tests use both).
    pub dither: bool,
    pub device: DevicePreference,
    /// Sequence-stable mode (G1).
    pub sequence_stable: bool,
    pub plan: Option<crate::SequenceStablePlan>,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            format: ExportFormat::Png,
            jpeg_quality: 92,
            dither: true,
            device: DevicePreference::Auto,
            sequence_stable: true,
            plan: None,
        }
    }
}

/// One encoded output frame plus which device rendered it.
#[derive(Clone, Debug)]
pub struct ExportFrame {
    pub bytes: Vec<u8>,
    pub device_used: DeviceUsed,
    pub fallback_reason: Option<String>,
}

/// Deterministic 53-bit hash to [0, 1).
fn hash01(mut x: u64) -> f32 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    ((x >> 11) as f64 / (1u64 << 53) as f64) as f32
}

/// Triangular noise in [-0.5, 0.5] LSB for sample `index` of `seed`.
fn tpdf(seed: u64, index: u64) -> f32 {
    let a = hash01(seed ^ index.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let b = hash01(
        seed.wrapping_add(0x517C_C1B7_2722_0A95) ^ index.wrapping_mul(0x2545_F491_4F6C_DD1D),
    );
    a - b
}

/// Linear light to display sRGB transfer (IEC 61966-2-1), clamped to 0..1.
pub fn linear_to_srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// Quantize linear-light RGB floats to 8-bit display sRGB with optional
/// triangular dither. `seed` is the frame number so grain and dither stay
/// deterministic per frame.
pub fn quantize_linear_to_u8(linear: &[f32], seed: u64, dither: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(linear.len());
    for (i, &v) in linear.iter().enumerate() {
        let mut x = linear_to_srgb(v) * 255.0;
        if dither {
            x += tpdf(seed, i as u64);
        }
        out.push(x.round().clamp(0.0, 255.0) as u8);
    }
    out
}

/// Quantize linear-light RGB floats to 16-bit display sRGB (0..65535) with
/// optional triangular dither.
pub fn quantize_linear_to_u16(linear: &[f32], seed: u64, dither: bool) -> Vec<u16> {
    let mut out = Vec::with_capacity(linear.len());
    for (i, &v) in linear.iter().enumerate() {
        let mut x = linear_to_srgb(v) * 65535.0;
        if dither {
            x += tpdf(seed, i as u64);
        }
        out.push(x.round().clamp(0.0, 65535.0) as u16);
    }
    out
}

/// Render one encoded input frame and encode it in the requested format.
pub fn export_frame_bytes(
    input: &[u8],
    grade: &GradeSettings,
    frame_number: u64,
    opts: &ExportOptions,
) -> Result<ExportFrame> {
    let render_opts = RenderOptions {
        device: opts.device,
        sequence_stable: opts.sequence_stable,
        plan: opts.plan.clone(),
        frame_number: Some(frame_number),
    };
    match opts.format {
        ExportFormat::Png => {
            let out = render_bytes_grade(input, grade, &render_opts)?;
            let bytes = encode_png(&out.image)?;
            Ok(ExportFrame {
                bytes,
                device_used: out.device_used,
                fallback_reason: out.fallback_reason,
            })
        }
        ExportFormat::Png16 => {
            let linear = render_linear_bytes_grade(input, grade, &render_opts)?;
            let samples = quantize_linear_to_u16(&linear.samples, frame_number, opts.dither);
            let img = EncodeImage::new(
                linear.width as u32,
                linear.height as u32,
                3,
                Samples::U16(&samples),
            );
            let bytes = codecs_encode_png(&img, &EncodeMeta::default())
                .map_err(|e| GradeError::Encode(e.to_string()))?;
            Ok(ExportFrame {
                bytes,
                device_used: DeviceUsed::Cpu,
                fallback_reason: None,
            })
        }
        ExportFormat::Jpeg => {
            let linear = render_linear_bytes_grade(input, grade, &render_opts)?;
            let samples = quantize_linear_to_u8(&linear.samples, frame_number, opts.dither);
            let img = EncodeImage::new(
                linear.width as u32,
                linear.height as u32,
                3,
                Samples::U8(&samples),
            );
            let bytes = encode_jpeg(
                &img,
                opts.jpeg_quality.clamp(1, 100),
                ChromaSubsampling::S444,
                &EncodeMeta::default(),
            )
            .map_err(|e| GradeError::Encode(e.to_string()))?;
            Ok(ExportFrame {
                bytes,
                device_used: DeviceUsed::Cpu,
                fallback_reason: None,
            })
        }
        ExportFormat::Tiff => {
            let linear = render_linear_bytes_grade(input, grade, &render_opts)?;
            let samples = quantize_linear_to_u8(&linear.samples, frame_number, opts.dither);
            let img = EncodeImage::new(
                linear.width as u32,
                linear.height as u32,
                3,
                Samples::U8(&samples),
            );
            let bytes = encode_tiff(&img, TiffCompression::Deflate, &EncodeMeta::default())
                .map_err(|e| GradeError::Encode(e.to_string()))?;
            Ok(ExportFrame {
                bytes,
                device_used: DeviceUsed::Cpu,
                fallback_reason: None,
            })
        }
        ExportFormat::Tiff16 => {
            let linear = render_linear_bytes_grade(input, grade, &render_opts)?;
            let samples = quantize_linear_to_u16(&linear.samples, frame_number, opts.dither);
            let img = EncodeImage::new(
                linear.width as u32,
                linear.height as u32,
                3,
                Samples::U16(&samples),
            );
            let bytes = encode_tiff(&img, TiffCompression::Deflate, &EncodeMeta::default())
                .map_err(|e| GradeError::Encode(e.to_string()))?;
            Ok(ExportFrame {
                bytes,
                device_used: DeviceUsed::Cpu,
                fallback_reason: None,
            })
        }
        ExportFormat::Exr => {
            let linear = render_linear_bytes_grade(input, grade, &render_opts)?;
            let bytes = crate::exr::write_exr_bytes(linear.width, linear.height, &linear.samples)?;
            Ok(ExportFrame {
                bytes,
                device_used: DeviceUsed::Cpu,
                fallback_reason: None,
            })
        }
    }
}

/// Output filename for a source frame: same stem, format extension.
pub fn output_file_name(source_file_name: &str, format: ExportFormat) -> String {
    let stem = Path::new(source_file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(source_file_name);
    format!("{stem}.{}", format.extension())
}

/// Default output folder: a sibling named `<source>_graded`.
pub fn default_output_dir(source: &Path) -> PathBuf {
    let name = source
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("sequence");
    let mut sibling = format!("{name}_graded");
    if source
        .parent()
        .map(|p| p.join(&sibling).exists())
        .unwrap_or(false)
    {
        sibling = format!("{name}_graded");
    }
    match source.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(sibling),
        _ => PathBuf::from(sibling),
    }
}

/// Refuse to write into the source folder (or any folder inside it).
///
/// Returns the normalized output path on success.
pub fn validate_output_dir(source: &Path, out: &Path) -> Result<PathBuf> {
    let src = std::fs::canonicalize(source)
        .map_err(|e| GradeError::Sequence(format!("source folder: {e}")))?;
    // The output folder may not exist yet: canonicalize the deepest existing
    // ancestor and append the rest.
    let mut tail = Vec::new();
    let mut probe = out.to_path_buf();
    while !probe.exists() {
        match (probe.file_name(), probe.parent()) {
            (Some(name), Some(parent)) => {
                tail.push(name.to_os_string());
                probe = parent.to_path_buf();
            }
            _ => break,
        }
    }
    let mut resolved = std::fs::canonicalize(&probe).unwrap_or(probe);
    for part in tail.into_iter().rev() {
        resolved.push(part);
    }
    if resolved == src || resolved.starts_with(&src) {
        return Err(GradeError::Sequence(format!(
            "refusing to write into the source folder {}; choose a different output folder",
            src.display()
        )));
    }
    if resolved.starts_with(out) {
        // nothing
    }
    Ok(resolved)
}

/// Warning shown when an 8-bit export is likely to band on a heavy grade.
/// Never blocks (never-block philosophy).
pub fn banding_warning(
    grade: &GradeSettings,
    format: ExportFormat,
    source_is_8bit: bool,
) -> Option<String> {
    if !format.is_8bit() || !source_is_8bit {
        return None;
    }
    let s = &grade.settings;
    let heavy = s.effects.clarity.abs() + s.effects.dehaze.abs() + s.effects.texture.abs() > 45.0
        || s.light.exposure.abs() > 1.0
        || s.light.contrast.abs() > 40.0
        || s.light.shadows.abs() > 70.0
        || s.grain.amount > 0.0;
    if heavy {
        Some(format!(
            "Heavy grade on an 8-bit source: {} output can show banding. Use PNG 16-bit, TIFF 16-bit or EXR to keep more precision.",
            format.label()
        ))
    } else {
        None
    }
}

/// Stable hash of the grade settings for cache keys (settings hash + frame
/// number; preview/thumbnail caches also include file mtime and size).
pub fn settings_hash(grade: &GradeSettings) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    match serde_json::to_vec(grade) {
        Ok(bytes) => bytes.hash(&mut h),
        Err(_) => 0u8.hash(&mut h),
    }
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_names_and_extensions_round_trip() {
        for f in ExportFormat::ALL {
            assert_eq!(ExportFormat::from_name(f.as_str()), Some(f));
            assert!(!f.extension().is_empty());
        }
        assert_eq!(ExportFormat::from_name("jpg"), Some(ExportFormat::Jpeg));
        assert_eq!(ExportFormat::from_name("nope"), None);
    }

    #[test]
    fn output_names_keep_stem_and_numbering() {
        assert_eq!(
            output_file_name("frame_0042.png", ExportFormat::Jpeg),
            "frame_0042.jpg"
        );
        assert_eq!(
            output_file_name("shot.0001.exr", ExportFormat::Png16),
            "shot.0001.png"
        );
    }

    #[test]
    fn default_output_is_a_sibling_folder() {
        assert_eq!(
            default_output_dir(Path::new("/renders/shot_010/frames")),
            PathBuf::from("/renders/shot_010/frames_graded")
        );
    }

    #[test]
    fn output_in_source_folder_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("frames");
        std::fs::create_dir_all(&src).unwrap();
        assert!(validate_output_dir(&src, &src).is_err());
        assert!(validate_output_dir(&src, &src.join("out")).is_err());
        assert!(validate_output_dir(&src, &tmp.path().join("frames_graded")).is_ok());
    }

    #[test]
    fn triangular_dither_is_deterministic_and_bounded() {
        let linear = vec![0.5f32; 256 * 3];
        let expected8 = (linear_to_srgb(0.5) * 255.0).round() as u8;
        let a = quantize_linear_to_u8(&linear, 7, true);
        let b = quantize_linear_to_u8(&linear, 7, true);
        assert_eq!(a, b);
        assert!(a.iter().all(|&v| (v as i32 - expected8 as i32).abs() <= 1));
        // A different frame seed gives different dither noise.
        let c = quantize_linear_to_u8(&linear, 8, true);
        assert_ne!(a, c);
        // Without dither it is plain round-to-nearest.
        let plain = quantize_linear_to_u8(&linear, 7, false);
        assert!(plain.iter().all(|&v| v == expected8));
        let expected16 = (linear_to_srgb(0.5) * 65535.0).round() as u16;
        let u16s = quantize_linear_to_u16(&linear, 7, true);
        assert!(u16s
            .iter()
            .all(|&v| (v as i32 - expected16 as i32).abs() <= 1));
    }
}
