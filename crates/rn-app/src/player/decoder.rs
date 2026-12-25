// Render Night - Off-Thread Image Decoder Engine
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::result::Result as StdResult;
use std::time::Instant;

use exr::prelude::read_first_rgba_layer_from_file;
use image::GenericImageView;

use rn_core::media::{resolve_proxy_max_edge, ViewerProxy};

use super::lru_cache::DecodedFrame;

pub struct FrameDecoder;

impl FrameDecoder {
    /// Proxy-first decode: decode the file, then downscale to the proxy target
    /// chosen by `mode` / viewport / interactive state. EXR/PNG/JPEG sources
    /// that are larger than the target never stay in RAM at full size in the
    /// cache.
    pub fn decode_file_proxy(
        path: &Path,
        frame_number: i32,
        mode: ViewerProxy,
        viewport_edge: u32,
        interactive: bool,
    ) -> StdResult<DecodedFrame, String> {
        let t0 = Instant::now();
        // The proxy edge is derived from the source's long edge. The source
        // size is read from the header only (no pixels) so the decoder can
        // work at the drawn size (BUI: JPEG DCT scaling, PNG box filter in C).
        let src_long = Self::probe_long_edge(path).unwrap_or(3840);
        match resolve_proxy_max_edge(mode, src_long, viewport_edge, interactive) {
            Some(edge) => {
                let img = crate::decode::decode_file_scaled(path, Some(edge))?;
                let duration_ms = (Instant::now() - t0).as_secs_f64() * 1000.0;
                Ok(DecodedFrame::new(
                    frame_number,
                    img.width,
                    img.height,
                    img.rgba,
                    true,
                    duration_ms,
                ))
            }
            None => {
                let img = crate::decode::decode_file_scaled(path, None)?;
                let duration_ms = (Instant::now() - t0).as_secs_f64() * 1000.0;
                Ok(DecodedFrame::new(
                    frame_number,
                    img.width,
                    img.height,
                    img.rgba,
                    false,
                    duration_ms,
                ))
            }
        }
    }

    /// Source long edge from the file header, or `None` when the format has no
    /// header probe (EXR).
    fn probe_long_edge(path: &Path) -> Option<u32> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "exr" {
            return None;
        }
        let reader = image::ImageReader::open(path).ok()?;
        let reader = reader.with_guessed_format().ok()?;
        let (w, h) = reader.into_dimensions().ok()?;
        Some(w.max(h))
    }

    /// Decodes an image file into contiguous RGBA bytes.
    /// If target_width / target_height are provided and smaller than source, downsamples during decode.
    pub fn decode_file(
        path: &Path,
        frame_number: i32,
        target_dimensions: Option<(u32, u32)>,
    ) -> StdResult<DecodedFrame, String> {
        let t0 = Instant::now();

        if !path.exists() {
            return Err(format!("File does not exist: {}", path.display()));
        }

        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        let (width, height, rgba) = if ext == "exr" {
            Self::decode_exr(path)?
        } else if ext == "jpg" || ext == "jpeg" {
            Self::decode_jpeg(path)?
        } else {
            Self::decode_generic(path)?
        };

        // Downsample if target dimension is requested and source > display
        if let Some((target_w, target_h)) = target_dimensions {
            if target_w > 0 && target_h > 0 && (width > target_w || height > target_h) {
                let (new_w, new_h, downscaled) =
                    Self::downscale_rgba(width, height, &rgba, target_w, target_h);
                let duration_ms = (Instant::now() - t0).as_secs_f64() * 1000.0;
                return Ok(DecodedFrame::new(
                    frame_number,
                    new_w,
                    new_h,
                    downscaled,
                    false,
                    duration_ms,
                ));
            }
        }

        let duration_ms = (Instant::now() - t0).as_secs_f64() * 1000.0;
        Ok(DecodedFrame::new(
            frame_number,
            width,
            height,
            rgba,
            false,
            duration_ms,
        ))
    }

    fn decode_jpeg(path: &Path) -> StdResult<(u32, u32, Vec<u8>), String> {
        let mut file = File::open(path).map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf).map_err(|e| e.to_string())?;

        let mut decoder = zune_jpeg::JpegDecoder::new(&buf);
        match decoder.decode() {
            Ok(pixels) => {
                let info = decoder.info().ok_or("Failed to get JPEG info")?;
                let width = info.width as u32;
                let height = info.height as u32;
                let expected_rgb_len = (width * height * 3) as usize;
                let expected_gray_len = (width * height) as usize;

                let mut rgba = Vec::with_capacity((width * height * 4) as usize);
                if pixels.len() == expected_rgb_len {
                    #[allow(clippy::chunks_exact_to_as_chunks)]
                    for chunk in pixels.chunks_exact(3) {
                        rgba.push(chunk[0]);
                        rgba.push(chunk[1]);
                        rgba.push(chunk[2]);
                        rgba.push(255);
                    }
                    Ok((width, height, rgba))
                } else if pixels.len() == expected_gray_len {
                    for &gray in &pixels {
                        rgba.push(gray);
                        rgba.push(gray);
                        rgba.push(gray);
                        rgba.push(255);
                    }
                    Ok((width, height, rgba))
                } else {
                    Self::decode_generic(path)
                }
            }
            Err(_) => Self::decode_generic(path),
        }
    }

    fn decode_exr(path: &Path) -> StdResult<(u32, u32, Vec<u8>), String> {
        decode_exr_file(path)
    }

    fn decode_generic(path: &Path) -> StdResult<(u32, u32, Vec<u8>), String> {
        let img = image::open(path).map_err(|e| format!("Image decode error: {}", e))?;
        let (width, height) = img.dimensions();
        let rgba = img.to_rgba8().into_raw();
        Ok((width, height, rgba))
    }

    /// Fast box/bilinear downscaling when source dimensions exceed display viewport
    pub fn downscale_rgba(
        src_w: u32,
        src_h: u32,
        src_rgba: &[u8],
        target_w: u32,
        target_h: u32,
    ) -> (u32, u32, Vec<u8>) {
        let scale_x = src_w as f32 / target_w as f32;
        let scale_y = src_h as f32 / target_h as f32;
        let scale = scale_x.max(scale_y);

        let out_w = ((src_w as f32) / scale).round().max(1.0) as u32;
        let out_h = ((src_h as f32) / scale).round().max(1.0) as u32;

        // Nearest-neighbour downscale with precomputed x offsets and a
        // pre-allocated buffer (fast path for 4K -> proxy on 4 cores).
        let mut out_rgba = vec![0u8; (out_w as usize) * (out_h as usize) * 4];
        let x_off: Vec<usize> = (0..out_w as usize)
            .map(|x| {
                let sx = ((x as u64 * src_w as u64) / out_w as u64).min(src_w as u64 - 1) as usize;
                sx * 4
            })
            .collect();
        let row_bytes = src_w as usize * 4;
        for y in 0..out_h as usize {
            let sy = ((y as u64 * src_h as u64) / out_h as u64).min(src_h as u64 - 1) as usize;
            let src_row = sy * row_bytes;
            let dst_row = y * out_w as usize * 4;
            for (x, &off) in x_off.iter().enumerate() {
                let idx = src_row + off;
                let dst = dst_row + x * 4;
                if idx + 3 < src_rgba.len() {
                    out_rgba[dst..dst + 4].copy_from_slice(&src_rgba[idx..idx + 4]);
                } else {
                    out_rgba[dst..dst + 4].copy_from_slice(&[0, 0, 0, 255]);
                }
            }
        }

        (out_w, out_h, out_rgba)
    }
}

/// Decode an EXR file to sRGB 8-bit RGBA (the `exr` crate; BUI 0.5.1 has no
/// EXR decoder). Shared by the preview decode module.
pub(crate) fn decode_exr_file(path: &Path) -> StdResult<(u32, u32, Vec<u8>), String> {
    let image = read_first_rgba_layer_from_file(
        path,
        |resolution, _| {
            let w = resolution.width();
            let h = resolution.height();
            vec![[0.0f32; 4]; w * h]
        },
        |pixel_vector, position, (r, g, b, a): (f32, f32, f32, f32)| {
            pixel_vector[position.y() * position.width() + position.x()] = [r, g, b, a];
        },
    )
    .map_err(|e| format!("EXR decode error: {}", e))?;

    let width = image.layer_data.size.width() as u32;
    let height = image.layer_data.size.height() as u32;

    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for pixel in image.layer_data.channel_data.pixels {
        // sRGB tone map & clamp HDR float values into 8-bit RGBA (NaN-safe)
        let r = if pixel[0].is_nan() {
            0
        } else {
            (pixel[0].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8
        };
        let g = if pixel[1].is_nan() {
            0
        } else {
            (pixel[1].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8
        };
        let b = if pixel[2].is_nan() {
            0
        } else {
            (pixel[2].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8
        };
        let a = if pixel[3].is_nan() {
            255
        } else {
            (pixel[3].clamp(0.0, 1.0) * 255.0) as u8
        };
        rgba.push(r);
        rgba.push(g);
        rgba.push(b);
        rgba.push(a);
    }

    Ok((width, height, rgba))
}
