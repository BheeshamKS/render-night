//! EXR input and output for the Quick Grade engine.
//!
//! Upstream LightCraft codecs do not open EXR (G0 finding), so `rn-grade` reads
//! and writes OpenEXR directly with the `exr` crate. EXR pixels are linear RGB
//! in sRGB/Rec.709 primaries (D65, the Blender default). Input is converted to
//! the pipeline working space (linear Rec.2020 D65). Output is linear RGB in
//! sRGB primaries.

use std::io::Cursor;
use std::path::Path;

use exr::prelude::{
    read as exr_read, write_rgb_file, FlatSamples, Image, ReadChannels as _, ReadLayers as _,
    SpecificChannels, Vec2, WritableImage as _,
};
use lightcraft_raster::Rgb32f;

use crate::{GradeError, Result};

/// Linear sRGB/Rec.709 pixel to the pipeline working space (linear Rec.2020 D65).
fn srgb_linear_to_working(p: [f32; 3]) -> [f32; 3] {
    lightcraft_color::SRGB
        .to_space(&lightcraft_color::REC2020)
        .apply_f32(p)
}

/// Decode OpenEXR bytes into working-space linear Rec.2020 pixels.
///
/// Reads R/G/B channels from the first layer. A single luminance channel Y is
/// copied into RGB. Other channels (A, depth, ...) are ignored.
pub fn read_exr_bytes(bytes: &[u8]) -> Result<Rgb32f> {
    let image = exr_read()
        .no_deep_data()
        .largest_resolution_level()
        .all_channels()
        .all_layers()
        .all_attributes()
        .from_buffered(Cursor::new(bytes))
        .map_err(|e| GradeError::Exr(format!("read: {e}")))?;
    let layer = image
        .layer_data
        .first()
        .ok_or_else(|| GradeError::Exr("no image layer".into()))?;
    let w = layer.size.width();
    let h = layer.size.height();
    if w == 0 || h == 0 || w.checked_mul(h) != Some(w.saturating_mul(h)) {
        return Err(GradeError::Exr("invalid EXR dimensions".into()));
    }
    let n = w * h;
    let mut rgb_lin = vec![[0.0f32; 3]; n];
    let mut seen = [false; 3];
    let mut seen_y = false;
    for ch in &layer.channel_data.list {
        let name = ch.name.to_string();
        let idx = match name.as_str() {
            "R" | "r" => Some(0),
            "G" | "g" => Some(1),
            "B" | "b" => Some(2),
            _ => None,
        };
        if let Some(idx) = idx {
            seen[idx] = true;
            for (i, v) in ch.sample_data.values_as_f32().enumerate().take(n) {
                rgb_lin[i][idx] = v;
            }
        } else if matches!(name.as_str(), "Y" | "y") && !seen_y {
            seen_y = true;
            for (i, v) in ch.sample_data.values_as_f32().enumerate().take(n) {
                rgb_lin[i] = [v, v, v];
            }
        }
    }
    if !seen_y && !(seen[0] && seen[1] && seen[2]) {
        return Err(GradeError::Exr("layer has no R/G/B (or Y) channels".into()));
    }
    // Scene-linear Rec.709/sRGB primaries -> linear Rec.2020 D65 working space.
    let data = rgb_lin.into_iter().map(srgb_linear_to_working).collect();
    Ok(Rgb32f {
        width: w,
        height: h,
        data,
    })
}

/// Decode an OpenEXR file into working-space linear Rec.2020 pixels.
pub fn read_exr_path(path: &Path) -> Result<Rgb32f> {
    let bytes = std::fs::read(path)?;
    read_exr_bytes(&bytes)
}

/// Encode interleaved linear RGB samples (target primaries, 3 floats per pixel)
/// as an uncompressed float EXR (R/G/B channels).
pub fn write_exr_bytes(width: usize, height: usize, linear_rgb: &[f32]) -> Result<Vec<u8>> {
    if width == 0
        || height == 0
        || linear_rgb.len() != width.saturating_mul(height).saturating_mul(3)
    {
        return Err(GradeError::Exr(format!(
            "invalid EXR output: {width}x{height} with {} samples",
            linear_rgb.len()
        )));
    }
    let w = width;
    let channels = SpecificChannels::rgb(|Vec2(x, y)| {
        let i = (y * w + x) * 3;
        (linear_rgb[i], linear_rgb[i + 1], linear_rgb[i + 2])
    });
    let image = Image::from_channels((width, height), channels);
    let mut cursor = Cursor::new(Vec::new());
    image
        .write()
        .to_buffered(&mut cursor)
        .map_err(|e| GradeError::Exr(format!("write: {e}")))?;
    Ok(cursor.into_inner())
}

/// Write interleaved linear RGB samples as an uncompressed float EXR file.
pub fn write_exr_path(path: &Path, width: usize, height: usize, linear_rgb: &[f32]) -> Result<()> {
    if width == 0
        || height == 0
        || linear_rgb.len() != width.saturating_mul(height).saturating_mul(3)
    {
        return Err(GradeError::Exr(format!(
            "invalid EXR output: {width}x{height} with {} samples",
            linear_rgb.len()
        )));
    }
    let w = width;
    write_rgb_file(path, width, height, |x, y| {
        let i = (y * w + x) * 3;
        (linear_rgb[i], linear_rgb[i + 1], linear_rgb[i + 2])
    })
    .map_err(|e| GradeError::Exr(format!("write: {e}")))
}

/// True when the bytes start with the OpenEXR magic number (`76 2f 31 01`).
pub fn is_exr(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x76, 0x2f, 0x31, 0x01])
}

#[allow(dead_code)]
fn sample_type_name(s: &FlatSamples) -> &'static str {
    match s {
        FlatSamples::F16(_) => "f16",
        FlatSamples::F32(_) => "f32",
        FlatSamples::U32(_) => "u32",
    }
}
