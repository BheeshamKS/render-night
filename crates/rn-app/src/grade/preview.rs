// Render Night - Quick Grade preview worker (proxy render off the UI thread)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::hash_map::DefaultHasher;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use blenderui::paint::Image;
use blenderui::window::UiSender;
use rn_core::media::{SourceKey, SourceProxyCache, ViewerProxy};
use rn_grade::{DevicePreference, RenderOptions, StagedRenderer};
use serde_json::Value;

use super::grade_from_value;

/// Largest edge of the interactive UI preview proxy, in pixels.
pub const PROXY_MAX: u32 = 640;
/// Show "Applying..." only after this many milliseconds.
pub const APPLYING_THRESHOLD_MS: u64 = 100;
/// Histogram input is always subsampled down to at most this many pixels wide.
pub const HISTOGRAM_MAX_WIDTH: u32 = 256;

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

impl CachedImage {
    pub fn transparent() -> Self {
        let rgba = Arc::new(vec![0u8, 0, 0, 0]);
        let image =
            Image::from_rgba(1, 1, &rgba).unwrap_or(Image::from_rgba(1, 1, &[0; 4]).unwrap());
        Self {
            image: Arc::new(image),
            width: 1,
            height: 1,
            rgba,
        }
    }
}

/// RGB/luma histogram bins (0..255) of the graded proxy.
#[derive(Clone, Debug)]
pub struct Histogram {
    pub r: [u32; 256],
    pub g: [u32; 256],
    pub b: [u32; 256],
    pub luma: [u32; 256],
    /// How many pixels were sampled (for tests and logging).
    pub sampled: u32,
}

impl Default for Histogram {
    fn default() -> Self {
        Self {
            r: [0; 256],
            g: [0; 256],
            b: [0; 256],
            luma: [0; 256],
            sampled: 0,
        }
    }
}

impl Histogram {
    /// Histogram from RGBA bytes, subsampled to at most
    /// [`HISTOGRAM_MAX_WIDTH`] pixels wide so it stays cheap.
    pub fn from_rgba(rgba: &[u8]) -> Self {
        let pixels = rgba.len() / 4;
        // Without width we cannot step by row; subsample every nth pixel.
        let step = (pixels / (HISTOGRAM_MAX_WIDTH as usize * 144)).max(1);
        Self::from_rgba_strided(rgba, step)
    }

    /// Histogram from an RGBA buffer of known size, sampling at most
    /// `max_width` px wide (default 256). Rows are sampled too, so the number
    /// of samples is bounded by `max_width * (height * max_width / width)`.
    pub fn from_rgba_subsampled(rgba: &[u8], width: u32, height: u32, max_width: u32) -> Self {
        if width == 0 || height == 0 {
            return Self::default();
        }
        let max_w = max_width.max(1);
        // Round up: the sampled row count is <= max_width pixels wide.
        let step_x = width.div_ceil(max_w).max(1);
        let step_y = step_x;
        let mut h = Histogram::default();
        for y in (0..height).step_by(step_y as usize) {
            for x in (0..width).step_by(step_x as usize) {
                let idx = ((y * width + x) * 4) as usize;
                if idx + 3 >= rgba.len() {
                    continue;
                }
                h.add(rgba[idx], rgba[idx + 1], rgba[idx + 2]);
            }
        }
        h
    }

    fn from_rgba_strided(rgba: &[u8], step: usize) -> Self {
        let mut h = Histogram::default();
        for px in rgba.as_chunks::<4>().0.iter().step_by(step.max(1)) {
            h.add(px[0], px[1], px[2]);
        }
        h
    }

    fn add(&mut self, r: u8, g: u8, b: u8) {
        self.r[r as usize] += 1;
        self.g[g as usize] += 1;
        self.b[b as usize] += 1;
        let l = (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32).round() as usize;
        self.luma[l.min(255)] += 1;
        self.sampled += 1;
    }
}

/// Decoded source proxy kept in the source proxy cache: original RGBA plus the
/// PNG bytes the grade engine decodes. Never cleared by grade edits.
struct SourceDecoded {
    width: u32,
    height: u32,
    original_rgba: Arc<Vec<u8>>,
    proxy_png: Vec<u8>,
}

/// Shared source proxy cache for the preview worker, thumbnail worker and
/// cache worker of one grade session. Wraps the bounded rn-core LRU.
pub struct SourceCache {
    inner: Mutex<SourceCacheInner>,
}

struct SourceCacheInner {
    budget: SourceProxyCache,
    values: std::collections::HashMap<SourceKey, Arc<SourceDecoded>>,
}

impl fmt::Debug for SourceCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SourceCache").finish()
    }
}

impl SourceCache {
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            inner: Mutex::new(SourceCacheInner {
                budget: SourceProxyCache::new(budget_bytes),
                values: std::collections::HashMap::new(),
            }),
        }
    }

    pub fn set_budget_bytes(&self, budget_bytes: usize) {
        if let Ok(mut g) = self.inner.lock() {
            g.budget.set_budget_bytes(budget_bytes);
            // Drop values no longer referenced by the budgeted LRU.
            let live = g.budget.keys();
            g.values.retain(|k, _| live.contains(k));
        }
    }

    pub fn bytes(&self) -> usize {
        self.inner.lock().map(|g| g.budget.bytes()).unwrap_or(0)
    }

    fn get(&self, key: &SourceKey) -> Option<Arc<SourceDecoded>> {
        let mut g = self.inner.lock().ok()?;
        g.budget.get(key)?;
        g.values.get(key).cloned()
    }

    fn insert(&self, key: SourceKey, value: Arc<SourceDecoded>) {
        let bytes = value.original_rgba.len() + value.proxy_png.len() + 16;
        let mut packed = Vec::with_capacity(16 + bytes);
        packed.extend_from_slice(&value.width.to_le_bytes());
        packed.extend_from_slice(&value.height.to_le_bytes());
        packed.extend_from_slice(&(value.proxy_png.len() as u32).to_le_bytes());
        packed.extend_from_slice(&value.proxy_png);
        packed.extend_from_slice(&value.original_rgba);
        if let Ok(mut g) = self.inner.lock() {
            g.budget.insert(key.clone(), Arc::new(packed));
            g.values.insert(key, value);
            if g.values.len() > g.budget.len() + 2 {
                let live = g.budget.keys();
                g.values.retain(|k, _| live.contains(k));
            }
        }
    }
}

/// Input for one preview render.
#[derive(Clone, Debug)]
pub struct PreviewRequest {
    pub id: u64,
    pub frame: PathBuf,
    pub frame_number: Option<u64>,
    /// Frame index inside the sequence (source cache key component).
    pub frame_index: i32,
    pub settings: Value,
    pub device: DevicePreference,
    /// Target max edge for the proxy buffer.
    pub proxy_max: u32,
    /// Viewer proxy mode (`Auto`/`Full`/`Half`/`Quarter`).
    pub proxy_mode: ViewerProxy,
    /// True while dragging a slider / playing (smaller buffer, debounce later).
    pub interactive: bool,
    pub want_histogram: bool,
    pub want_clipping: bool,
    pub source_cache: Option<Arc<SourceCache>>,
    pub staged: Option<Arc<StagedRenderer>>,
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

pub(crate) fn notify(sender: &Option<UiSender>) {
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
    next_id: Arc<AtomicU64>,
    timer: Arc<(Mutex<u64>, Condvar)>,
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
        let timer: Arc<(Mutex<u64>, Condvar)> = Arc::new((Mutex::new(0), Condvar::new()));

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

        // One shared timer thread for the "Applying..." indicator (no thread
        // spawn per slider tick).
        let timer_c = Arc::clone(&timer);
        let latest_t = Arc::clone(&latest);
        let finished_t = Arc::clone(&finished);
        let ui_t = ui_sender.clone();
        let _ = std::thread::Builder::new()
            .name("rn-grade-applying-timer".to_string())
            .spawn(move || {
                let (lock, cv) = &*timer_c;
                let mut last_id = 0u64;
                loop {
                    let mut guard = match lock.lock() {
                        Ok(g) => g,
                        Err(_) => return,
                    };
                    while *guard == last_id {
                        match cv.wait_timeout(guard, Duration::from_millis(500)) {
                            Ok((g, _)) => guard = g,
                            Err(_) => return,
                        }
                    }
                    let id = *guard;
                    drop(guard);
                    if Arc::strong_count(&timer_c) <= 1 {
                        // No PreviewHandle left: stop the timer thread.
                        return;
                    }
                    last_id = id;
                    std::thread::sleep(Duration::from_millis(APPLYING_THRESHOLD_MS + 10));
                    if finished_t.load(Ordering::SeqCst) < id
                        && latest_t.load(Ordering::SeqCst) == id
                    {
                        notify(&ui_t);
                    }
                }
            });

        Self {
            tx,
            rx: Arc::new(Mutex::new(res_rx)),
            latest,
            next_id: Arc::new(AtomicU64::new(0)),
            timer,
            ui_sender,
        }
    }

    /// Queue a render. Returns its generation id; only the latest result is
    /// delivered. The worker skips superseded requests before decoding.
    pub fn submit(&self, mut req: PreviewRequest) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        req.id = id;
        self.latest.store(id, Ordering::SeqCst);
        let _ = self.tx.send(req);
        if self.ui_sender.is_some() {
            let (lock, cv) = &*self.timer;
            if let Ok(mut g) = lock.lock() {
                *g = id;
            }
            cv.notify_all();
        }
        id
    }

    pub fn try_recv(&self) -> Option<PreviewResult> {
        self.rx.lock().ok().and_then(|rx| rx.try_recv().ok())
    }
}

fn encode_png_rgba(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let enc = image::codecs::png::PngEncoder::new(&mut out);
    use image::ImageEncoder;
    enc.write_image(rgba, w, h, image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("encode proxy: {e}"))?;
    Ok(out)
}

/// Proxy tag for the source cache key: viewport cap + mode + interactive.
fn proxy_tag(req: &PreviewRequest) -> u32 {
    let mode_bits = match req.proxy_mode {
        ViewerProxy::Auto => 0u32,
        ViewerProxy::Full => 1,
        ViewerProxy::Half => 2,
        ViewerProxy::Quarter => 3,
    };
    req.proxy_max.min(0xFFFF) | (mode_bits << 16) | (if req.interactive { 1 } else { 0 } << 20)
}

fn source_key_for(req: &PreviewRequest) -> SourceKey {
    let meta = std::fs::metadata(&req.frame).map(|m| m.len()).unwrap_or(0);
    SourceKey::new(
        format!(
            "{}|{}|{}",
            req.frame.display(),
            meta,
            req.frame_number.unwrap_or(0)
        ),
        req.frame_index,
        proxy_tag(req),
    )
}

/// Decoded preview source: `(width, height, original RGBA, proxy PNG bytes)`.
type DecodedSource = (u32, u32, Arc<Vec<u8>>, Vec<u8>);

fn decode_source_cached(
    req: &PreviewRequest,
    source_cache: Option<&Arc<SourceCache>>,
) -> Result<DecodedSource, String> {
    let key = source_key_for(req);
    if let Some(cache) = source_cache {
        if let Some(hit) = cache.get(&key) {
            return Ok((
                hit.width,
                hit.height,
                Arc::clone(&hit.original_rgba),
                hit.proxy_png.clone(),
            ));
        }
    }
    // Decode at the drawn size: BUI's C decoders (PNG box scale in C, JPEG
    // DCT scaling) and the disk frame cache for repeat opens; EXR goes through
    // the `exr` crate (BUI 0.5.1 has no EXR decoder).
    let is_exr = req
        .frame
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("exr"));
    let target = if is_exr {
        rn_core::media::resolve_preview_max_edge(
            req.proxy_mode,
            100_000,
            req.proxy_max.max(320),
            req.interactive,
        )
    } else {
        let src_long = std::fs::File::open(&req.frame)
            .ok()
            .and_then(|f| {
                image::ImageReader::new(std::io::BufReader::new(f))
                    .with_guessed_format()
                    .ok()
            })
            .and_then(|r| r.into_dimensions().ok())
            .map(|(w, h)| w.max(h))
            .unwrap_or(3840);
        rn_core::media::resolve_preview_max_edge(
            req.proxy_mode,
            src_long,
            req.proxy_max.max(320),
            req.interactive,
        )
    };
    let decoded = crate::decode::decode_file_scaled(&req.frame, Some(target))?;
    let (w, h, rgba) = (decoded.width, decoded.height, decoded.rgba);
    let proxy_png = encode_png_rgba(w, h, &rgba)?;
    let original = Arc::new(rgba);
    if let Some(cache) = source_cache {
        cache.insert(
            key,
            Arc::new(SourceDecoded {
                width: w,
                height: h,
                original_rgba: Arc::clone(&original),
                proxy_png: proxy_png.clone(),
            }),
        );
    }
    Ok((w, h, original, proxy_png))
}

fn clipping_overlay(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; rgba.len()];
    for (i, px) in rgba.as_chunks::<4>().0.iter().enumerate() {
        let any_hi = px[0] >= 250 || px[1] >= 250 || px[2] >= 250;
        let any_lo = px[0] <= 4 && px[1] <= 4 && px[2] <= 4;
        if any_hi {
            // Highlight clipping: red.
            out[i * 4] = 255;
            out[i * 4 + 3] = 200;
        } else if any_lo {
            // Shadow clipping: blue.
            out[i * 4 + 2] = 255;
            out[i * 4 + 3] = 200;
        }
    }
    let _ = (width, height);
    out
}

/// Render one preview: decode (or hit the source proxy cache), grade through
/// the staged LightCraft pipeline, and build the histogram / clipping overlay
/// only when they are toggled on.
pub fn render_preview(req: &PreviewRequest) -> PreviewResult {
    let t0 = Instant::now();
    let run = || -> Result<PreviewResultData, String> {
        let (w, h, original_rgba, proxy_png) =
            decode_source_cached(req, req.source_cache.as_ref())?;
        let grade = grade_from_value(&req.settings)?;
        let options = RenderOptions {
            device: req.device,
            sequence_stable: true,
            plan: None,
            frame_number: req.frame_number,
        };
        let out = match &req.staged {
            Some(staged) => {
                let mut hasher = DefaultHasher::new();
                req.frame.hash(&mut hasher);
                req.frame_number.hash(&mut hasher);
                w.hash(&mut hasher);
                h.hash(&mut hasher);
                staged.render_bytes_cached(hasher.finish(), &proxy_png, &grade, &options)
            }
            None => rn_grade::render_bytes_grade(&proxy_png, &grade, &options),
        }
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
        let overlay = if req.want_clipping {
            let overlay_rgba = clipping_overlay(w, h, &graded_rgba);
            let img = Image::from_rgba(w, h, &overlay_rgba)
                .ok_or_else(|| "could not make clipping overlay image".to_string())?;
            CachedImage {
                image: Arc::new(img),
                width: w,
                height: h,
                rgba: Arc::new(overlay_rgba),
            }
        } else {
            CachedImage::transparent()
        };
        let histogram = if req.want_histogram {
            Histogram::from_rgba_subsampled(&graded_rgba, w, h, HISTOGRAM_MAX_WIDTH)
        } else {
            Histogram::default()
        };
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
                rgba: original_rgba,
            },
            overlay,
            histogram,
            width: w,
            height: h,
            device_used: out.device_used.as_str().to_string(),
            fallback_reason: out.fallback_reason,
            elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
        })
    };
    match run() {
        Ok(mut data) => {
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
        frame_index: frame_number.unwrap_or(0) as i32,
        settings: settings.clone(),
        device,
        proxy_max: PROXY_MAX,
        proxy_mode: ViewerProxy::Auto,
        interactive: false,
        want_histogram: true,
        want_clipping: true,
        source_cache: None,
        staged: None,
    })
    .map_err(|(_, e)| e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn histogram_subsamples_to_at_most_256_px_wide() {
        let w = 1280u32;
        let h = 720u32;
        let rgba = vec![128u8; (w * h * 4) as usize];
        let hist = Histogram::from_rgba_subsampled(&rgba, w, h, HISTOGRAM_MAX_WIDTH);
        // step = 1280/256 = 5 on both axes: 144 rows x 256 cols = 36864 samples.
        assert_eq!(hist.sampled, 144 * 256);
        assert!(hist.sampled as u32 <= HISTOGRAM_MAX_WIDTH * 144);
        assert_eq!(hist.r[128], hist.sampled);
    }

    #[test]
    fn histogram_from_rgba_without_dims_stays_bounded() {
        let rgba = vec![10u8; 1024 * 1024 * 4];
        let hist = Histogram::from_rgba(&rgba);
        assert!(hist.sampled > 0);
        assert!(hist.sampled < 300_000);
        assert_eq!(hist.r[10], hist.sampled);
    }

    #[test]
    fn transparent_placeholder_is_valid() {
        let img = CachedImage::transparent();
        assert_eq!((img.width, img.height), (1, 1));
    }
}
