// Render Night - staged LightCraft pipeline adapter (overhaul A3.2).
// SPDX-License-Identifier: GPL-3.0-or-later
//
// LightCraft's `render_cached` already keeps intermediate stage buffers
// (`StageCache`): a tone / colour / exposure drag re-runs only the per-pixel
// stage, and a clarity drag skips resampling and noise reduction. This module
// adds:
// - a source decode cache keyed by `source_id` (so slider drags never re-decode
//   the image or the EXR),
// - a `StageDirty` bit set that says which pipeline stage groups changed
//   between two settings snapshots.

use std::sync::{Arc, Mutex};

use lightcraft_develop::DevelopSettings;
use lightcraft_pipeline::{SourceInfo, StageCache};
use lightcraft_raster::{Rgb32f, Rgba8};
use serde_json::Value;

use crate::{
    decode_input, gpu_failure_reason, render_request, resolved_settings, DevicePreference,
    DeviceUsed, GradeError, GradeSettings, RenderOptions, RenderOutcome, Result,
};

/// Stage groups of the LightCraft pipeline (brief A3.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StageDirty {
    /// Source decode / EXR tone-map (only when the source changes).
    pub decode: bool,
    /// Geometry: orientation, optics, crop, straighten.
    pub preprocess: bool,
    /// Exposure, white balance, colour mixer/grading, light.
    pub color: bool,
    /// Tone curves, contrast, tone-map, LUT.
    pub tone: bool,
    /// Clarity, dehaze, texture, sharpen, noise reduction.
    pub spatial: bool,
    /// B&W, vignette, grain, display/finish.
    pub finish: bool,
}

impl StageDirty {
    pub fn all() -> Self {
        Self {
            decode: true,
            preprocess: true,
            color: true,
            tone: true,
            spatial: true,
            finish: true,
        }
    }

    pub fn none() -> Self {
        Self::default()
    }

    /// True when the per-pixel color/tone stage must re-run.
    pub fn needs_pixel_stage(self) -> bool {
        self.color || self.tone || self.finish
    }

    /// True when NV / sharpening / spatial stages must re-run.
    pub fn needs_spatial(self) -> bool {
        self.spatial
    }
}

/// Classify one changed setting path into a stage group.
fn classify_path(path: &str) -> StageDirty {
    let head = path.split('.').next().unwrap_or("").to_ascii_lowercase();
    let mut d = StageDirty::none();
    match head.as_str() {
        "geometry" | "optics" | "orient" | "crop" | "straighten" | "upright" | "lens" => {
            d.preprocess = true
        }
        "effects" | "detail" | "sharpen" | "nr" | "noise" | "clarity" | "dehaze" | "texture"
        | "local" | "masks" | "spots" | "blemish" | "dust" | "redeye" => d.spatial = true,
        "bw" | "vignette" | "grain" | "finish" | "output" | "treatment" => d.finish = true,
        "tone" | "curve" | "curves" | "lut" | "contrast" | "whites" | "blacks" => d.tone = true,
        _ => {
            // light, wb, color, mixer, grading and anything unknown: per-pixel.
            d.color = true
        }
    }
    d
}

fn diff_values(path: &str, prev: &Value, next: &Value, out: &mut StageDirty) {
    if prev == next {
        return;
    }
    match (prev, next) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in b {
                let child = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                match a.get(k) {
                    Some(pv) => diff_values(&child, pv, v, out),
                    None => {
                        let d = classify_path(&child);
                        out.preprocess |= d.preprocess;
                        out.color |= d.color;
                        out.tone |= d.tone;
                        out.spatial |= d.spatial;
                        out.finish |= d.finish;
                    }
                }
            }
            for k in a.keys() {
                if !b.contains_key(k) {
                    let child = if path.is_empty() {
                        k.clone()
                    } else {
                        format!("{path}.{k}")
                    };
                    let d = classify_path(&child);
                    out.preprocess |= d.preprocess;
                    out.color |= d.color;
                    out.tone |= d.tone;
                    out.spatial |= d.spatial;
                    out.finish |= d.finish;
                }
            }
        }
        _ => {
            let d = classify_path(path);
            out.preprocess |= d.preprocess;
            out.color |= d.color;
            out.tone |= d.tone;
            out.spatial |= d.spatial;
            out.finish |= d.finish;
        }
    }
}

/// Which stage groups changed between two settings snapshots. Decode is never
/// marked here: the source did not change.
pub fn stage_diff(prev: &DevelopSettings, next: &DevelopSettings) -> StageDirty {
    if prev == next {
        return StageDirty::none();
    }
    let (Ok(a), Ok(b)) = (serde_json::to_value(prev), serde_json::to_value(next)) else {
        let mut d = StageDirty::all();
        d.decode = false;
        return d;
    };
    let mut out = StageDirty::none();
    diff_values("", &a, &b, &mut out);
    if !out.preprocess && !out.color && !out.tone && !out.spatial && !out.finish {
        out.color = true;
    }
    out
}

struct SourceEntry {
    id: u64,
    arc: Arc<Rgb32f>,
    info: SourceInfo,
    baseline: Option<Rgba8>,
    bytes: usize,
}

const MAX_CACHED_SOURCES: usize = 4;

struct StagedState {
    sources: Vec<SourceEntry>,
    stages: StageCache,
    last_settings: Option<DevelopSettings>,
    last_dirty: StageDirty,
    decode_count: u64,
    render_count: u64,
}

/// One pipeline cache per viewer session. `render_bytes_cached` decodes each
/// source once (keyed by `source_id`) and reuses LightCraft stage buffers
/// across grade edits.
pub struct StagedRenderer {
    state: Mutex<StagedState>,
}

impl std::fmt::Debug for StagedRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StagedRenderer").finish()
    }
}

impl Default for StagedRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl StagedRenderer {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(StagedState {
                sources: Vec::new(),
                stages: StageCache::default(),
                last_settings: None,
                last_dirty: StageDirty::all(),
                decode_count: 0,
                render_count: 0,
            }),
        }
    }

    /// Drop all cached sources and stage buffers.
    pub fn clear(&self) {
        if let Ok(mut s) = self.state.lock() {
            s.sources.clear();
            s.stages.clear();
            s.last_settings = None;
        }
    }

    /// Approximate bytes held by cached sources and stage buffers.
    pub fn cached_bytes(&self) -> usize {
        self.state
            .lock()
            .map(|s| s.stages.bytes() + s.sources.iter().map(|e| e.bytes).sum::<usize>())
            .unwrap_or(0)
    }

    /// Number of source decodes performed since the session started.
    pub fn decode_count(&self) -> u64 {
        self.state.lock().map(|s| s.decode_count).unwrap_or(0)
    }

    /// Total renders performed through this renderer.
    pub fn render_count(&self) -> u64 {
        self.state.lock().map(|s| s.render_count).unwrap_or(0)
    }

    /// Dirty stage groups of the last render (relative to the previous one).
    pub fn last_dirty(&self) -> StageDirty {
        self.state
            .lock()
            .map(|s| s.last_dirty)
            .unwrap_or_else(|_| StageDirty::all())
    }

    /// Decode `bytes` once per `source_id` and render with LightCraft's stage
    /// cache. Output matches [`crate::render_bytes_grade`] bit for bit.
    pub fn render_bytes_cached(
        &self,
        source_id: u64,
        bytes: &[u8],
        grade: &GradeSettings,
        options: &RenderOptions,
    ) -> Result<RenderOutcome> {
        let settings = &grade.settings;
        let mut state = self
            .state
            .lock()
            .map_err(|_| GradeError::Render("staged pipeline lock poisoned".to_string()))?;

        let idx = state.sources.iter().position(|e| e.id == source_id);
        let source_index = match idx {
            Some(i) => {
                // Move to the front (most recently used).
                let entry = state.sources.remove(i);
                state.sources.insert(0, entry);
                0
            }
            None => {
                let (working, baseline, info) = decode_input(bytes)?;
                let width = working.width;
                let height = working.height;
                let bytes_len = width * height * std::mem::size_of::<Rgb32f>();
                let entry = SourceEntry {
                    id: source_id,
                    arc: Arc::new(working),
                    info,
                    baseline,
                    bytes: bytes_len,
                };
                state.sources.insert(0, entry);
                state.sources.truncate(MAX_CACHED_SOURCES);
                state.decode_count += 1;
                0
            }
        };

        let resolved = {
            let entry = &state.sources[source_index];
            resolved_settings(&entry.info, settings, options)
        };
        let identity_requested = *settings == DevelopSettings::default()
            && (options.plan.is_none() || !options.sequence_stable);
        if identity_requested {
            if let Some(image) = state.sources[source_index].baseline.clone() {
                let dirty = state
                    .last_settings
                    .as_ref()
                    .map(|prev| stage_diff(prev, settings))
                    .unwrap_or_else(StageDirty::none);
                state.last_settings = Some(settings.clone());
                state.last_dirty = dirty;
                state.render_count += 1;
                return Ok(RenderOutcome {
                    image,
                    device_used: DeviceUsed::Cpu,
                    fallback_reason: None,
                    identity_pass_through: true,
                });
            }
        }

        let (arc, info, width, height) = {
            let entry = &state.sources[source_index];
            (
                Arc::clone(&entry.arc),
                entry.info.clone(),
                entry.arc.width,
                entry.arc.height,
            )
        };
        let req = render_request(width, height);
        let dirty = state
            .last_settings
            .as_ref()
            .map(|prev| stage_diff(prev, settings))
            .unwrap_or_else(StageDirty::all);
        let outcome = match options.device {
            DevicePreference::Cpu => RenderOutcome {
                image: lightcraft_pipeline::render_cached(
                    &arc,
                    &info,
                    &resolved,
                    &req,
                    &state.stages,
                )
                .image,
                device_used: DeviceUsed::Cpu,
                fallback_reason: None,
                identity_pass_through: false,
            },
            DevicePreference::Gpu => {
                match lightcraft_gpu::try_render(&arc, &info, &resolved, &req, None) {
                    Ok(r) => RenderOutcome {
                        image: r.image,
                        device_used: DeviceUsed::Gpu,
                        fallback_reason: None,
                        identity_pass_through: false,
                    },
                    Err(fallback) => RenderOutcome {
                        image: lightcraft_pipeline::render_cached(
                            &arc,
                            &info,
                            &resolved,
                            &req,
                            &state.stages,
                        )
                        .image,
                        device_used: DeviceUsed::Cpu,
                        fallback_reason: Some(gpu_failure_reason(&fallback)),
                        identity_pass_through: false,
                    },
                }
            }
            DevicePreference::Auto => {
                if lightcraft_gpu::available() {
                    match lightcraft_gpu::try_render(&arc, &info, &resolved, &req, None) {
                        Ok(r) => RenderOutcome {
                            image: r.image,
                            device_used: DeviceUsed::Gpu,
                            fallback_reason: None,
                            identity_pass_through: false,
                        },
                        Err(fallback) => RenderOutcome {
                            image: lightcraft_pipeline::render_cached(
                                &arc,
                                &info,
                                &resolved,
                                &req,
                                &state.stages,
                            )
                            .image,
                            device_used: DeviceUsed::Cpu,
                            fallback_reason: Some(gpu_failure_reason(&fallback)),
                            identity_pass_through: false,
                        },
                    }
                } else {
                    RenderOutcome {
                        image: lightcraft_pipeline::render_cached(
                            &arc,
                            &info,
                            &resolved,
                            &req,
                            &state.stages,
                        )
                        .image,
                        device_used: DeviceUsed::Cpu,
                        fallback_reason: lightcraft_gpu::unavailable_reason(),
                        identity_pass_through: false,
                    }
                }
            }
        };
        state.last_settings = Some(settings.clone());
        state.last_dirty = dirty;
        state.render_count += 1;
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings_with(path: &str, value: Value) -> DevelopSettings {
        let mut v = serde_json::to_value(DevelopSettings::default()).unwrap();
        let parts: Vec<&str> = path.split('.').collect();
        let mut cur = &mut v;
        for p in &parts[..parts.len() - 1] {
            if cur.get(*p).is_none() {
                cur[*p] = Value::Object(Default::default());
            }
            cur = cur.get_mut(*p).unwrap();
        }
        cur[parts[parts.len() - 1]] = value;
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn identical_settings_mark_no_stage_dirty() {
        let d = DevelopSettings::default();
        let dirty = stage_diff(&d, &d);
        assert_eq!(dirty, StageDirty::none());
    }

    #[test]
    fn exposure_change_only_marks_per_pixel_stage() {
        let prev = DevelopSettings::default();
        let next = settings_with("light.exposure", serde_json::json!(1.5));
        let dirty = stage_diff(&prev, &next);
        assert!(!dirty.decode, "decode must never be marked by a slider");
        assert!(!dirty.spatial, "exposure must not re-run NR/sharpen");
        assert!(!dirty.preprocess, "exposure must not re-run geometry");
        assert!(dirty.needs_pixel_stage());
    }

    #[test]
    fn spatial_change_marks_spatial_stage() {
        let prev = DevelopSettings::default();
        let next = settings_with("effects.clarity", serde_json::json!(30.0));
        let dirty = stage_diff(&prev, &next);
        assert!(dirty.needs_spatial());
        assert!(!dirty.decode);
    }

    #[test]
    fn staged_renderer_reuses_decode_and_stage_cache() {
        // 4x4 identity PNG generated with the image crate is not available in
        // rn-grade dev-deps; use a tiny raw RGBA PNG (1x1) built by hand.
        let png = tiny_png();
        let renderer = StagedRenderer::new();
        let grade = GradeSettings::default();
        let opts = RenderOptions::cpu();
        let a = renderer
            .render_bytes_cached(7, &png, &grade, &opts)
            .unwrap();
        let b = renderer
            .render_bytes_cached(7, &png, &grade, &opts)
            .unwrap();
        assert_eq!(renderer.decode_count(), 1, "source decoded once");
        assert_eq!(renderer.render_count(), 2);
        assert_eq!(a.image.data, b.image.data);
        assert!(renderer.cached_bytes() > 0);

        // A different grade on the same source must not decode again.
        let next = settings_with("light.exposure", serde_json::json!(0.75));
        let grade2 = GradeSettings {
            settings: next,
            ..GradeSettings::default()
        };
        let c = renderer
            .render_bytes_cached(7, &png, &grade2, &opts)
            .unwrap();
        assert_eq!(renderer.decode_count(), 1);
        assert_ne!(a.image.data, c.image.data);
    }

    fn tiny_png() -> Vec<u8> {
        // 1x1 RGB PNG (red) generated from the CRC-exact literals below.
        // IHDR + IDAT for 1x1 RGB #FF0000 stored with zlib.
        let mut bytes: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        let mut chunk = |kind: &[u8; 4], data: &[u8]| {
            let mut body = Vec::with_capacity(4 + data.len());
            body.extend_from_slice(kind);
            body.extend_from_slice(data);
            let crc = crc32(&body);
            bytes.extend_from_slice(&(data.len() as u32).to_be_bytes());
            bytes.extend_from_slice(&body);
            bytes.extend_from_slice(&crc.to_be_bytes());
        };
        chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]);
        // zlib stream: header + stored block (1 row: filter 0 + RGB) + adler32
        let raw = [0x00u8, 0xff, 0x00, 0x00];
        let mut idat = vec![0x78, 0x01, 0x01, 0x04, 0x00, 0xfb, 0xff];
        idat.extend_from_slice(&raw);
        let mut a = 1u32;
        let mut b = 0u32;
        for &byte in &raw {
            a = (a + byte as u32) % 65521;
            b = (b + a) % 65521;
        }
        idat.extend_from_slice(&((b << 16) | a).to_be_bytes());
        chunk(b"IDAT", &idat);
        chunk(b"IEND", &[]);
        bytes
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc ^= b as u32;
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }
}
