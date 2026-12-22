// Render Night - Quick Grade preview worker (proxy render off the UI thread)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Instant;

use blenderui::paint::Image;
use blenderui::window::UiSender;
use image::imageops::FilterType;
use rn_grade::{DevicePreference, RenderOptions};
use serde_json::Value;

use super::grade_from_value;

/// Largest edge of the UI preview proxy, in pixels.
pub const PROXY_MAX: u32 = 640;
/// Show "Applying..." only after this many milliseconds.
pub const APPLYING_THRESHOLD_MS: u64 = 100;

/// A rendered proxy image plus its RGBA bytes (for histogram/eyedropper).
#[derive(Clone)]
pub struct CachedImage {
    pub image: Arc<Image>,
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
}

impl fmt::Debug for CachedImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CachedImage")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish()
    }
}

/// RGB/luma histogram bins (0..255) of the graded proxy.
#[derive(Clone, Debug)]
pub struct Histogram {
    pub r: [u32; 256],
    pub g: [u32; 256],
    pub b: [u32; 256],
    pub luma: [u32; 256],
}

impl Default for Histogram {
    fn default() -> Self {
        Self {
            r: [0; 256],
            g: [0; 256],
            b: [0; 256],
            luma: [0; 256],
        }
    }
}

impl Histogram {
    pub fn from_rgba(rgba: &[u8]) -> Self {
        let mut h = Histogram::default();
        for px in rgba.as_chunks::<4>().0 {
            let (r, g, b) = (px[0], px[1], px[2]);
            h.r[r as usize] += 1;
            h.g[g as usize] += 1;
            h.b[b as usize] += 1;
            let l = (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32).round() as usize;
            h.luma[l.min(255)] += 1;
        }
        h
    }
}

/// Input for one preview render.
#[derive(Clone, Debug)]
pub struct PreviewRequest {
    pub id: u64,
    pub frame: PathBuf,
    pub frame_number: Option<u64>,
    pub settings: Value,
    pub device: DevicePreference,
    pub proxy_max: u32,
}

/// Result of one preview render (on the worker or the sync test path).
#[derive(Clone, Debug)]
pub struct PreviewResultData {
    pub id: u64,
    pub graded: CachedImage,
    pub original: CachedImage,
    pub overlay: CachedImage,
    pub histogram: Histogram,
    pub width: u32,
    pub height: u32,
    pub device_used: String,
    pub fallback_reason: Option<String>,
    pub elapsed_ms: f64,
}

pub type PreviewResult = Result<PreviewResultData, (u64, String)>;

fn notify(sender: &Option<UiSender>) {
    if let Some(s) = sender {
        let _ = s.send(|app| app.notify_all());
    }
}

/// Worker handle kept in the UI session. Cheap to clone; the worker thread
/// stops when the request sender is dropped.
#[derive(Clone)]
pub struct PreviewHandle {
    tx: mpsc::Sender<PreviewRequest>,
    rx: Arc<Mutex<mpsc::Receiver<PreviewResult>>>,
    latest: Arc<AtomicU64>,
    finished: Arc<AtomicU64>,
    next_id: Arc<AtomicU64>,
    ui_sender: Option<UiSender>,
}

impl fmt::Debug for PreviewHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreviewHandle")
            .field("latest", &self.latest.load(Ordering::Relaxed))
            .finish()
    }
}

impl PreviewHandle {
    pub fn new(ui_sender: Option<UiSender>) -> Self {
        let (tx, req_rx) = mpsc::channel::<PreviewRequest>();
        let (res_tx, res_rx) = mpsc::channel::<PreviewResult>();
        let latest = Arc::new(AtomicU64::new(0));
        let finished = Arc::new(AtomicU64::new(0));
        let worker_latest = Arc::clone(&latest);
        let worker_finished = Arc::clone(&finished);
        let worker_ui = ui_sender.clone();
        let _ = std::thread::Builder::new()
            .name("rn-grade-preview".to_string())
            .spawn(move || {
                while let Ok(mut req) = req_rx.recv() {
                    // Latest wins: keep only the newest queued request.
                    while let Ok(newer) = req_rx.try_recv() {
                        req = newer;
                    }
                    if worker_latest.load(Ordering::SeqCst) != req.id {
                        continue;
                    }
                    let id = req.id;
                    let result = render_preview(&req);
                    if worker_latest.load(Ordering::SeqCst) == id {
                        worker_finished.store(id, Ordering::SeqCst);
                        let _ = res_tx.send(result);
                        notify(&worker_ui);
                    }
                }
            });
        Self {
            tx,
            rx: Arc::new(Mutex::new(res_rx)),
            latest,
            finished,
            next_id: Arc::new(AtomicU64::new(0)),
            ui_sender,
        }
    }

    /// Queue a render. Returns its generation id; only the latest result is
    /// delivered. Starts a one-shot timer so "Applying..." appears at 100 ms
    /// without blocking the UI thread.
    pub fn submit(&self, mut req: PreviewRequest) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        req.id = id;
        self.latest.store(id, Ordering::SeqCst);
        let _ = self.tx.send(req);
        if let Some(ui) = self.ui_sender.clone() {
            let latest = Arc::clone(&self.latest);
            let finished = Arc::clone(&self.finished);
            let _ = std::thread::Builder::new()
                .name("rn-grade-applying-timer".to_string())
                .spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(
                        APPLYING_THRESHOLD_MS + 10,
                    ));
                    if finished.load(Ordering::SeqCst) < id && latest.load(Ordering::SeqCst) == id {
                        notify(&Some(ui));
                    }
                });
        }
        id
    }

    pub fn try_recv(&self) -> Option<PreviewResult> {
        self.rx.lock().ok().and_then(|rx| rx.try_recv().ok())
    }
}

fn resize_rgba(img: image::DynamicImage, max_edge: u32) -> (u32, u32, Vec<u8>) {
    let (w, h) = (img.width(), img.height());
    let scale = (max_edge as f32 / w.max(h).max(1) as f32).min(1.0);
    let nw = ((w as f32 * scale).round() as u32).max(1);
    let nh = ((h as f32 * scale).round() as u32).max(1);
    let resized = if (nw, nh) != (w, h) {
        img.resize_exact(nw, nh, FilterType::Triangle)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    (rgba.width(), rgba.height(), rgba.into_raw())
}

fn decode_proxy(bytes: &[u8], max_edge: u32) -> Result<(u32, u32, Vec<u8>, Vec<u8>), String> {
    if let Ok(dynimg) = image::load_from_memory(bytes) {
        let (w, h, rgba) = resize_rgba(dynimg, max_edge);
        let image = rn_grade::Rgba8::from_bytes(w as usize, h as usize, &rgba)
            .ok_or_else(|| "invalid proxy RGBA buffer".to_string())?;
        let png = rn_grade::encode_png(&image).map_err(|e| e.to_string())?;
        return Ok((w, h, rgba, png));
    }
    // Formats the `image` crate build does not decode (EXR, TIFF): let the
    // grade engine decode to 8-bit sRGB, then resize that.
    let out = rn_grade::render_bytes(
        bytes,
        &rn_grade::DevelopSettings::default(),
        &RenderOptions::cpu(),
    )
    .map_err(|e| e.to_string())?;
    let src = image::RgbaImage::from_raw(
        out.image.width as u32,
        out.image.height as u32,
        out.image.as_bytes(),
    )
    .ok_or_else(|| "decoded frame has an invalid RGBA buffer".to_string())?;
    let (w, h, rgba) = resize_rgba(image::DynamicImage::ImageRgba8(src), max_edge);
    let image = rn_grade::Rgba8::from_bytes(w as usize, h as usize, &rgba)
        .ok_or_else(|| "invalid proxy RGBA buffer".to_string())?;
    let png = rn_grade::encode_png(&image).map_err(|e| e.to_string())?;
    Ok((w, h, rgba, png))
}

fn clipping_overlay(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; width as usize * height as usize * 4];
    for (px, dst) in rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(out.as_chunks_mut::<4>().0.iter_mut())
    {
        let (r, g, b) = (px[0], px[1], px[2]);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        if max >= 250 {
            // Highlight clipping: red.
            dst[0] = 255;
            dst[3] = 170;
        } else if max <= 5 {
            // Shadow clipping: blue.
            dst[2] = 255;
            dst[3] = 170;
        } else if min == 0 && max > 0 {
            // Partly clipped channel: mild red tint.
            dst[0] = 200;
            dst[3] = 55;
        }
    }
    out
}

/// Render one preview request at proxy size. Returns graded proxy, original
/// proxy, clipping overlay, histogram and the device that rendered it.
pub fn render_preview(req: &PreviewRequest) -> PreviewResult {
    let t0 = Instant::now();
    let run = || -> Result<PreviewResultData, String> {
        let bytes = std::fs::read(&req.frame).map_err(|e| format!("read frame: {e}"))?;
        let (w, h, original_rgba, proxy_png) = decode_proxy(&bytes, req.proxy_max)?;
        let grade = grade_from_value(&req.settings)?;
        let options = RenderOptions {
            device: req.device,
            sequence_stable: true,
            plan: None,
            frame_number: req.frame_number,
        };
        let out = rn_grade::render_bytes_grade(&proxy_png, &grade, &options)
            .map_err(|e| format!("grade preview: {e}"))?;
        if out.image.width != w as usize || out.image.height != h as usize {
            return Err(format!(
                "preview size mismatch: {}x{} vs {w}x{h}",
                out.image.width, out.image.height
            ));
        }
        let graded_rgba = out.image.as_bytes();
        let original = Image::from_rgba(w, h, &original_rgba)
            .ok_or_else(|| "could not make original preview image".to_string())?;
        let graded = Image::from_rgba(w, h, &graded_rgba)
            .ok_or_else(|| "could not make graded preview image".to_string())?;
        let overlay_rgba = clipping_overlay(w, h, &graded_rgba);
        let overlay = Image::from_rgba(w, h, &overlay_rgba)
            .ok_or_else(|| "could not make clipping overlay image".to_string())?;
        let histogram = Histogram::from_rgba(&graded_rgba);
        Ok(PreviewResultData {
            id: req.id,
            graded: CachedImage {
                image: Arc::new(graded),
                width: w,
                height: h,
                rgba: Arc::new(graded_rgba),
            },
            original: CachedImage {
                image: Arc::new(original),
                width: w,
                height: h,
                rgba: Arc::new(original_rgba),
            },
            overlay: CachedImage {
                image: Arc::new(overlay),
                width: w,
                height: h,
                rgba: Arc::new(overlay_rgba),
            },
            histogram,
            width: w,
            height: h,
            device_used: out.device_used.as_str().to_string(),
            fallback_reason: out.fallback_reason,
            elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
        })
    };
    match run() {
        Ok(data) => {
            let mut data = data;
            data.elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
            Ok(data)
        }
        Err(e) => Err((req.id, e)),
    }
}

/// Render synchronously (headless screenshots and unit tests).
pub fn render_preview_sync(
    frame: &Path,
    frame_number: Option<u64>,
    settings: &Value,
    device: DevicePreference,
) -> Result<PreviewResultData, String> {
    render_preview(&PreviewRequest {
        id: 0,
        frame: frame.to_path_buf(),
        frame_number,
        settings: settings.clone(),
        device,
        proxy_max: PROXY_MAX,
    })
    .map_err(|(_, e)| e)
}
