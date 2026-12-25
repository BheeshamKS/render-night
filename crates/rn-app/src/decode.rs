// Render Night - preview frame decode (BUI decoders first, then fallbacks)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// BUI 0.5.1 (`blenderui-sys` 0.5.1) links Blender's in-memory image decoders
// ("BKImBuf"): Wuffs for PNG/GIF/BMP/TGA/QOI, libjpeg-turbo (with DCT scaling
// at decode time) for JPEG, libwebp, nanosvg, Radiance HDR and PNM. It has NO
// EXR decoder. `Image::decode(bytes, max_w, max_h)` in the Rust wrapper calls
// `BK_imbuf_decode`, which fits the result inside max_w x max_h: JPEG decodes
// directly at a DCT-scaled size, PNG decodes full through Wuffs then box
// filters down in C (`imb_scale`).
//
// This module uses the C entry points directly (the same ones the wrapper
// calls) so pixels go from the decoder into our RGBA buffer once:
//   - `decode_file_scaled(path, Some(edge))`: disk frame cache first (small
//     JPEG keyed by path + mtime + size + edge), then BUI decode at `edge`.
//     On a miss the downscaled frame is written to the disk cache.
//   - `decode_file_scaled(path, None)`: full resolution, no disk cache.
//   - EXR: falls back to the `exr` crate (BUI cannot read EXR at this version).

use std::path::Path;
use std::time::Instant;

use blenderui_sys as sys;

use crate::frame_disk;

/// Output of one preview decode.
#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// Which decoder produced the pixels (for the harness and logs).
    pub decoder: &'static str,
    /// True when the pixels came from the disk frame cache.
    pub disk_hit: bool,
    pub ms: f64,
}

/// Formats routed to BUI's C decoders. PNG stays on the `image` crate:
/// measured 1080p decode is ~24 ms there vs ~60 ms through BUI's Wuffs build
/// (0.5.1), and ~101 ms vs ~207 ms at 4K. BUI is used for JPEG (DCT scaling at
/// decode time) and for formats `image` is not built with here (WebP, GIF,
/// BMP, TGA, QOI, HDR, PNM).
fn bui_supports(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "jpg"
            | "jpeg"
            | "jfif"
            | "webp"
            | "gif"
            | "bmp"
            | "tga"
            | "qoi"
            | "hdr"
            | "pnm"
            | "ppm"
            | "pgm"
    )
}

/// Decode encoded image bytes at (at most) `max_edge` on the long side using
/// BUI's C decoders. `max_edge == 0` means full size. Returns RGBA.
fn decode_bui(bytes: &[u8], max_edge: u32) -> Option<DecodedImage> {
    if bytes.is_empty() {
        return None;
    }
    let mut info = sys::BKImageInfo::default();
    // SAFETY: `bytes` is a valid slice; BUI only reads `len` bytes.
    let ok = unsafe { sys::BK_image_probe(bytes.as_ptr().cast(), bytes.len(), &raw mut info) };
    if ok == 0 || info.format == 0 || info.format == 9 || info.format == 10 {
        return None;
    }
    let (mw, mh) = if max_edge == 0 {
        (0, 0)
    } else {
        (max_edge as i32, max_edge as i32)
    };
    // SAFETY: BUI reads `bytes.len()` bytes and keeps nothing.
    let ib = unsafe { sys::BK_imbuf_decode(bytes.as_ptr().cast(), bytes.len(), mw, mh) };
    if ib.is_null() {
        return None;
    }
    let mut w: i32 = 0;
    let mut h: i32 = 0;
    // SAFETY: `ib` is a live image owned here.
    unsafe { sys::BK_imbuf_size(ib, &raw mut w, &raw mut h) };
    let (wu, hu) = (w.max(0) as u32, h.max(0) as u32);
    // Guard absurd sizes from a corrupt header (16k x 16k RGBA = 1 GiB).
    let sane = wu > 0 && hu > 0 && (wu as u64) * (hu as u64) <= 64 * 1024 * 1024;
    let mut out = if sane {
        vec![0u8; (wu as usize) * (hu as usize) * 4]
    } else {
        Vec::new()
    };
    let rgba_ok = sane && unsafe { sys::BK_imbuf_rgba(ib, 0, out.as_mut_ptr()) } != 0;
    // SAFETY: nothing else uses `ib` after this.
    unsafe { sys::BK_imbuf_free(ib) };
    if !rgba_ok {
        return None;
    }
    Some(DecodedImage {
        width: wu,
        height: hu,
        rgba: out,
        decoder: "bui",
        disk_hit: false,
        ms: 0.0,
    })
}

/// Encode RGBA pixels as a JPEG for the disk frame cache.
pub fn encode_jpeg(w: u32, h: u32, rgba: &[u8], quality: u8) -> Option<Vec<u8>> {
    if rgba.len() < (w as usize) * (h as usize) * 4 {
        return None;
    }
    // JPEG has no alpha: build RGB8 once, then encode.
    let mut rgb = Vec::with_capacity((w as usize) * (h as usize) * 3);
    for px in rgba.as_chunks::<4>().0.iter() {
        rgb.push(px[0]);
        rgb.push(px[1]);
        rgb.push(px[2]);
    }
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    enc.encode(&rgb, w, h, image::ExtendedColorType::Rgb8)
        .ok()?;
    Some(out)
}

/// Decode a source frame, downscaled to `max_edge` on the long side when set.
///
/// With `Some(edge)`: uses the disk frame cache when a root is set (warm
/// scrubs and repeat opens skip the source decode), then BUI at `edge`,
/// falling back to the `image` crate / `exr` crate. A cold non-EXR miss is
/// stored in the disk cache as a small JPEG.
/// With `None`: full source resolution (EXR goes through the `exr` crate).
pub fn decode_file_scaled(path: &Path, max_edge: Option<u32>) -> Result<DecodedImage, String> {
    if !path.exists() {
        return Err(format!("File does not exist: {}", path.display()));
    }
    let t0 = Instant::now();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "exr" {
        let (width, height, rgba) = crate::player::decoder::decode_exr_file(path)?;
        let mut img = DecodedImage {
            width,
            height,
            rgba,
            decoder: "exr",
            disk_hit: false,
            ms: 0.0,
        };
        if let Some(edge) = max_edge {
            if width.max(height) > edge {
                let (w, h, small) = downscale_rgba(width, height, &img.rgba, edge, edge);
                img.width = w;
                img.height = h;
                img.rgba = small;
            }
        }
        img.ms = t0.elapsed().as_secs_f64() * 1000.0;
        return Ok(img);
    }

    let edge = max_edge.unwrap_or(0);
    // Warm path: disk frame cache (JPEG), decoded at the requested edge with
    // the `image` crate (zune-jpeg; measured faster than BUI's libjpeg build
    // when no DCT scaling is needed).
    if edge > 0 {
        if let Some(jpeg) = frame_disk::get_jpeg(path, edge) {
            if let Some((w, h, rgba)) = decode_image(&jpeg, Some(edge)) {
                return Ok(DecodedImage {
                    width: w,
                    height: h,
                    rgba,
                    decoder: "disk-jpeg",
                    disk_hit: true,
                    ms: t0.elapsed().as_secs_f64() * 1000.0,
                });
            }
        }
    }

    let bytes = std::fs::read(path).map_err(|e| format!("read frame: {e}"))?;
    // JPEG source: BUI (libjpeg-turbo) decodes straight to the DCT-scaled size
    // (1/8 steps) without a full-size buffer. BUI-only formats use it too.
    if bui_supports(path) {
        if let Some(mut img) = decode_bui(&bytes, edge) {
            if edge > 0 {
                frame_disk::submit_encode(path, edge, img.width, img.height, img.rgba.clone());
            }
            img.ms = t0.elapsed().as_secs_f64() * 1000.0;
            return Ok(img);
        }
    }

    // PNG and shared formats: the `image` crate. PNG has no scaled decode in
    // the pinned decoders, so it decodes once to RGBA (one buffer) and then
    // nearest-neighbour downscales in a tight loop.
    let (w, h, rgba) = decode_image(&bytes, Some(edge))
        .ok_or_else(|| format!("decode frame: {}", path.display()))?;
    if edge > 0 {
        frame_disk::submit_encode(path, edge, w, h, rgba.clone());
    }
    Ok(DecodedImage {
        width: w,
        height: h,
        rgba,
        decoder: "image",
        disk_hit: false,
        ms: t0.elapsed().as_secs_f64() * 1000.0,
    })
}

/// Decode encoded bytes with the `image` crate (PNG/JPEG here) to RGBA and
/// downscale to `max_edge` when it is set. One RGBA allocation, no extra
/// copy when the source already fits.
fn decode_image(bytes: &[u8], max_edge: Option<u32>) -> Option<(u32, u32, Vec<u8>)> {
    use image::GenericImageView;
    let img = image::load_from_memory(bytes).ok()?;
    let (w, h) = img.dimensions();
    let full = img.to_rgba8().into_raw();
    if let Some(edge) = max_edge {
        if edge > 0 && w.max(h) > edge {
            return Some(downscale_rgba(w, h, &full, edge, edge));
        }
    }
    Some((w, h, full))
}

/// Nearest-neighbour downscale used by the EXR and fallback paths. The JPEG
/// and PNG BUI paths scale in C (box filter) during decode.
fn downscale_rgba(
    src_w: u32,
    src_h: u32,
    src_rgba: &[u8],
    target_w: u32,
    target_h: u32,
) -> (u32, u32, Vec<u8>) {
    if src_rgba.len() < (src_w as usize) * (src_h as usize) * 4 || src_w == 0 || src_h == 0 {
        return (src_w, src_h, src_rgba.to_vec());
    }
    let scale = (src_w as f32 / target_w.max(1) as f32).max(src_h as f32 / target_h.max(1) as f32);
    let out_w = ((src_w as f32) / scale).round().max(1.0) as u32;
    let out_h = ((src_h as f32) / scale).round().max(1.0) as u32;
    let mut out = vec![0u8; (out_w as usize) * (out_h as usize) * 4];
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
            out[dst..dst + 4].copy_from_slice(&src_rgba[idx..idx + 4]);
        }
    }
    (out_w, out_h, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bui_reads_png_and_jpeg_and_scales() {
        let dir = std::env::temp_dir().join(format!("rn-decode-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let png = dir.join("t.png");
        let jpg = dir.join("t.jpg");
        let mut img = image::RgbaImage::new(64, 32);
        for (x, _y, px) in img.enumerate_pixels_mut() {
            *px = image::Rgba([(x * 3) as u8, 40, 90, 255]);
        }
        img.save(&png).unwrap();
        let jpeg = encode_jpeg(64, 32, img.as_raw(), 90).unwrap();
        std::fs::write(&jpg, &jpeg).unwrap();
        let a = decode_bui(&std::fs::read(&png).unwrap(), 32).expect("bui png");
        assert_eq!(a.decoder, "bui");
        assert_eq!(a.width, 32);
        assert!(a.height == 16);
        assert_eq!(a.rgba.len(), 32 * 16 * 4);
        let b = decode_bui(&std::fs::read(&jpg).unwrap(), 32).expect("bui jpeg");
        assert!(b.width <= 32 && b.height <= 16);
        assert_eq!((b.width, b.height), (32, 16));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_bytes_are_rejected() {
        assert!(decode_bui(b"not an image", 32).is_none());
    }
}
