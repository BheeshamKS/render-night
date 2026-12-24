// Render Night - Quick Grade timeline: graded thumbnails, graded preview cache,
// playback clock and in/out markers (G3)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use blenderui::window::UiSender;
use rn_core::media::THUMBNAIL_LRU_CAP;
use rn_grade::{DevicePreference, FrameEntry, StagedRenderer};
use serde_json::Value;

use super::preview::{
    render_preview, CachedImage, PreviewRequest, PreviewResultData, SourceCache, PROXY_MAX,
};

/// Largest edge of a timeline filmstrip thumbnail, in pixels (160 px wide
/// gives 160x90 for 16:9 sources).
pub const THUMB_MAX: u32 = 160;
/// Default RAM budget for cached graded proxy frames (`RAM Frame Cache Budget`
/// from Settings replaces this through `GradeSession::set_ram_budget_bytes`).
pub const CACHE_BUDGET_BYTES: usize = 1536 * 1024 * 1024;
/// Sequence fps used for the playback clock and timecode (default source fps).
pub const DEFAULT_FPS: f64 = 24.0;

fn notify(sender: &Option<UiSender>) {
    if let Some(s) = sender {
        let _ = s.send(|app| app.notify_all());
    }
}

/// One filmstrip thumbnail, keyed by settings hash + file mtime + size.
#[derive(Clone, Debug)]
pub struct ThumbEntry {
    pub graded: CachedImage,
    pub original: CachedImage,
    pub settings_hash: u64,
    pub mtime_secs: u64,
    pub file_size: u64,
}

/// One request to the thumbnail worker. `indices` lists only the visible
/// filmstrip slots (+ a small lookahead), never the whole sequence.
pub struct ThumbJob {
    pub generation: u64,
    pub frames: Vec<FrameEntry>,
    pub indices: Vec<usize>,
    pub center: usize,
    pub settings: Value,
    pub device: DevicePreference,
    pub settings_hash: u64,
    pub source_cache: Option<Arc<SourceCache>>,
    pub staged: Option<Arc<StagedRenderer>>,
}

/// Background worker that renders graded + original filmstrip thumbnails.
pub struct ThumbnailWorker {
    tx: mpsc::Sender<ThumbJob>,
    generation: Arc<AtomicU64>,
    pub thumbs: Arc<Mutex<HashMap<usize, ThumbEntry>>>,
}

impl std::fmt::Debug for ThumbnailWorker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ThumbnailWorker").finish()
    }
}

impl ThumbnailWorker {
    pub fn new(ui_sender: Option<UiSender>) -> Self {
        let (tx, rx) = mpsc::channel::<ThumbJob>();
        let generation = Arc::new(AtomicU64::new(1));
        let thumbs: Arc<Mutex<HashMap<usize, ThumbEntry>>> = Arc::new(Mutex::new(HashMap::new()));
        let worker_generation = Arc::clone(&generation);
        let worker_thumbs = Arc::clone(&thumbs);
        let _ = std::thread::Builder::new()
            .name("rn-grade-thumbs".to_string())
            .spawn(move || {
                while let Ok(mut job) = rx.recv() {
                    // Latest wins: only the newest settings matter.
                    while let Ok(newer) = rx.try_recv() {
                        job = newer;
                    }
                    let gen = job.generation;
                    for &i in &job.indices {
                        let Some(frame) = job.frames.get(i) else {
                            continue;
                        };
                        if !job.generation_current(&worker_generation, gen) {
                            break;
                        }
                        let (mtime_secs, file_size) = std::fs::metadata(&frame.path)
                            .map(|m| {
                                let mtime = m
                                    .modified()
                                    .ok()
                                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                                    .map(|d| d.as_secs())
                                    .unwrap_or(0);
                                (mtime, m.len())
                            })
                            .unwrap_or((0, 0));
                        let current = worker_thumbs.lock().ok().and_then(|m| m.get(&i).cloned());
                        if let Some(t) = current {
                            if t.settings_hash == job.settings_hash
                                && t.mtime_secs == mtime_secs
                                && t.file_size == file_size
                            {
                                continue;
                            }
                        }
                        let result = render_preview(&PreviewRequest {
                            id: gen,
                            frame: frame.path.clone(),
                            frame_number: frame.frame_number,
                            frame_index: i as i32,
                            settings: job.settings.clone(),
                            device: job.device,
                            proxy_max: THUMB_MAX,
                            proxy_mode: rn_core::media::ViewerProxy::Auto,
                            interactive: false,
                            want_histogram: false,
                            want_clipping: false,
                            source_cache: job.source_cache.clone(),
                            staged: job.staged.clone(),
                        });
                        if let Ok(data) = result {
                            if let Ok(mut map) = worker_thumbs.lock() {
                                // Bounded LRU: evict the entry farthest from the playhead.
                                if !map.contains_key(&i) && map.len() >= THUMBNAIL_LRU_CAP {
                                    if let Some(far) = map
                                        .keys()
                                        .copied()
                                        .max_by_key(|k| (*k as i64 - job.center as i64).abs())
                                    {
                                        map.remove(&far);
                                    }
                                }
                                map.insert(
                                    i,
                                    ThumbEntry {
                                        graded: data.graded,
                                        original: data.original,
                                        settings_hash: job.settings_hash,
                                        mtime_secs,
                                        file_size,
                                    },
                                );
                            }
                            notify(&ui_sender);
                        }
                    }
                }
            });
        Self {
            tx,
            generation,
            thumbs,
        }
    }

    pub fn request(&self, job: ThumbJob) {
        self.generation.store(job.generation, Ordering::SeqCst);
        let _ = self.tx.send(job);
    }

    pub fn bump(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }
}

impl ThumbJob {
    fn generation_current(&self, worker_generation: &AtomicU64, gen: u64) -> bool {
        worker_generation.load(Ordering::SeqCst) == gen
    }
}

/// State of the "Cache graded preview" worker and its bounded RAM cache.
#[derive(Clone, Debug)]
pub struct CacheState {
    pub settings_hash: u64,
    pub entries: HashMap<usize, PreviewResultData>,
    pub bytes: usize,
    pub budget_bytes: usize,
    pub building: bool,
    pub progress: usize,
    pub total: usize,
    pub generation: u64,
    pub center: usize,
    pub device_used: String,
    pub fallback_reason: Option<String>,
}

impl Default for CacheState {
    fn default() -> Self {
        Self {
            settings_hash: 0,
            entries: HashMap::new(),
            bytes: 0,
            budget_bytes: CACHE_BUDGET_BYTES,
            building: false,
            progress: 0,
            total: 0,
            generation: 0,
            center: 0,
            device_used: String::new(),
            fallback_reason: None,
        }
    }
}

impl CacheState {
    /// Keep the cache within its byte budget by dropping the entry farthest
    /// from `center` (the current playhead) until it fits.
    pub fn enforce_budget(&mut self, center: usize) {
        self.center = center;
        while self.bytes > self.budget_bytes && !self.entries.is_empty() {
            let far = self
                .entries
                .keys()
                .copied()
                .max_by_key(|i| (*i as i64 - center as i64).unsigned_abs())
                .unwrap();
            if let Some(img) = self.entries.remove(&far) {
                self.bytes = self.bytes.saturating_sub(image_bytes(&img));
            }
        }
    }

    pub fn insert(&mut self, index: usize, img: PreviewResultData, center: usize) {
        let size = image_bytes(&img);
        if let Some(old) = self.entries.insert(index, img) {
            self.bytes = self.bytes.saturating_sub(image_bytes(&old));
        }
        self.bytes += size;
        self.enforce_budget(center);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
        self.progress = 0;
    }
}

fn image_bytes(img: &PreviewResultData) -> usize {
    img.graded.rgba.len()
        + img.original.rgba.len()
        + img.overlay.rgba.len()
        + ((img.width * img.height) as usize / 8)
        + std::mem::size_of::<PreviewResultData>()
}

pub struct CacheJob {
    pub generation: u64,
    pub settings_hash: u64,
    pub frames: Vec<FrameEntry>,
    pub settings: Value,
    pub device: DevicePreference,
    pub start_index: usize,
    pub source_cache: Option<Arc<SourceCache>>,
    pub staged: Option<Arc<StagedRenderer>>,
}

/// Worker that renders graded proxy frames for the whole sequence into the
/// bounded RAM cache and reports progress.
pub struct CacheWorker {
    tx: mpsc::Sender<CacheJob>,
    generation: Arc<AtomicU64>,
    pub cache: Arc<Mutex<CacheState>>,
}

impl std::fmt::Debug for CacheWorker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CacheWorker").finish()
    }
}

impl CacheWorker {
    pub fn new(ui_sender: Option<UiSender>) -> Self {
        let (tx, rx) = mpsc::channel::<CacheJob>();
        let generation = Arc::new(AtomicU64::new(1));
        let cache = Arc::new(Mutex::new(CacheState::default()));
        let worker_generation = Arc::clone(&generation);
        let worker_cache = Arc::clone(&cache);
        let _ = std::thread::Builder::new()
            .name("rn-grade-cache".to_string())
            .spawn(move || {
                while let Ok(mut job) = rx.recv() {
                    while let Ok(newer) = rx.try_recv() {
                        job = newer;
                    }
                    let n = job.frames.len();
                    if n == 0 {
                        continue;
                    }
                    let gen = job.generation;
                    if let Ok(mut c) = worker_cache.lock() {
                        if c.settings_hash != job.settings_hash {
                            c.clear();
                            c.settings_hash = job.settings_hash;
                        }
                        c.generation = gen;
                        c.building = true;
                        c.progress = 0;
                        c.total = n;
                    }
                    let start = job.start_index % n;
                    for step in 0..n {
                        if worker_generation.load(Ordering::SeqCst) != gen {
                            break;
                        }
                        let idx = (start + step) % n;
                        let frame = &job.frames[idx];
                        let result = render_preview(&PreviewRequest {
                            id: gen,
                            frame: frame.path.clone(),
                            frame_number: frame.frame_number,
                            frame_index: idx as i32,
                            settings: job.settings.clone(),
                            device: job.device,
                            proxy_max: PROXY_MAX,
                            proxy_mode: rn_core::media::ViewerProxy::Auto,
                            interactive: false,
                            want_histogram: false,
                            want_clipping: false,
                            source_cache: job.source_cache.clone(),
                            staged: job.staged.clone(),
                        });
                        if let Ok(data) = result {
                            let device_used = data.device_used.clone();
                            let fallback_reason = data.fallback_reason.clone();
                            if let Ok(mut c) = worker_cache.lock() {
                                if c.generation != gen {
                                    break;
                                }
                                c.insert(idx, data, idx);
                                c.progress += 1;
                                c.device_used = device_used;
                                c.fallback_reason = fallback_reason;
                            }
                            notify(&ui_sender);
                        }
                    }
                    if let Ok(mut c) = worker_cache.lock() {
                        if c.generation == gen {
                            c.building = false;
                        }
                    }
                    notify(&ui_sender);
                }
            });
        Self {
            tx,
            generation,
            cache,
        }
    }

    pub fn request(&self, job: CacheJob) {
        self.generation.store(job.generation, Ordering::SeqCst);
        if let Ok(mut c) = self.cache.lock() {
            c.settings_hash = job.settings_hash;
            c.generation = job.generation;
            c.building = true;
            c.progress = 0;
            c.total = job.frames.len();
            c.device_used.clear();
            c.fallback_reason = None;
        }
        let _ = self.tx.send(job);
    }

    pub fn cancel(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut c) = self.cache.lock() {
            c.building = false;
        }
    }
}

/// Playback and timeline UI state for one grade session.
#[derive(Clone, Debug)]
pub struct TimelineState {
    /// Filmstrip zoom (1.0 = default cell width).
    pub zoom: f32,
    /// Show graded thumbnails (true) or original thumbnails (false).
    pub graded: bool,
    /// In/out markers (frame indices, inclusive). None = sequence ends.
    pub in_index: Option<usize>,
    pub out_index: Option<usize>,
    /// Playback clock.
    pub playing: bool,
    pub speed: f32,
    pub next_due: Instant,
    pub presented: u64,
    pub dropped: u64,
    pub measured_fps: f32,
    pub presentation_times: VecDeque<Instant>,
    /// True while the user drags the playhead.
    pub scrubbing: bool,
    /// Settings hash the thumbnail/cache entries are valid for.
    pub settings_hash: u64,
    pub generation: u64,
    pub thumbnail_worker: Arc<ThumbnailWorker>,
    pub cache_worker: Arc<CacheWorker>,
    pub cache: Arc<Mutex<CacheState>>,
}

impl TimelineState {
    pub fn new(ui_sender: Option<UiSender>) -> Self {
        let cache_worker = Arc::new(CacheWorker::new(ui_sender.clone()));
        let cache = Arc::clone(&cache_worker.cache);
        Self {
            zoom: 1.0,
            graded: true,
            in_index: None,
            out_index: None,
            playing: false,
            speed: 1.0,
            next_due: Instant::now(),
            presented: 0,
            dropped: 0,
            measured_fps: 0.0,
            presentation_times: VecDeque::new(),
            scrubbing: false,
            settings_hash: 0,
            generation: 1,
            thumbnail_worker: Arc::new(ThumbnailWorker::new(ui_sender)),
            cache_worker,
            cache,
        }
    }

    pub fn frame_interval(&self) -> Duration {
        let fps = DEFAULT_FPS * self.speed.abs().max(0.25) as f64;
        Duration::from_secs_f64(1.0 / fps.max(1.0))
    }

    /// Record one presented frame and update the measured playback fps over a
    /// one second sliding window.
    pub fn record_presented(&mut self, now: Instant) {
        self.presented += 1;
        if !self.playing {
            return;
        }
        self.presentation_times.push_back(now);
        while let Some(t) = self.presentation_times.front() {
            if now.duration_since(*t) > Duration::from_secs(1) {
                self.presentation_times.pop_front();
            } else {
                break;
            }
        }
        let span = self
            .presentation_times
            .front()
            .map(|t| now.duration_since(*t).as_secs_f64())
            .unwrap_or(0.0);
        if span > 0.05 {
            self.measured_fps = (self.presentation_times.len() as f64 - 1.0) as f32 / span as f32;
        } else if self.presentation_times.len() >= 2 {
            self.measured_fps = self.presentation_times.len() as f32;
        }
    }
}

/// Layout of the visible filmstrip cells inside `width` pixels:
/// returns `(cell_width, first_visible_index, visible_count)`.
///
/// At zoom 1 the whole sequence fits across the strip when it can; zooming in
/// (or long sequences) scroll the strip so the playhead stays visible.
pub fn filmstrip_layout(
    frames: usize,
    width: f32,
    zoom: f32,
    playhead: usize,
) -> (f32, usize, usize) {
    let n = frames.max(1);
    let width = width.max(1.0);
    let zoom = zoom.clamp(0.5, 8.0);
    let fit_cell = width / n as f32;
    let base_cell = fit_cell.min(96.0);
    let cell_w = (base_cell * zoom).max(2.0);
    let visible = ((width / cell_w).floor() as usize).clamp(1, n);
    if visible >= n {
        (width / n as f32, 0, n)
    } else {
        let half = visible / 2;
        let start = playhead.saturating_sub(half).min(n - visible);
        ((base_cell * zoom).max(2.0), start, visible)
    }
}

/// Format a frame number as `HH:MM:SS:FF` at `fps`.
pub fn timecode(frame_number: i64, fps: f64) -> String {
    let fps = fps.max(1.0);
    let frame = frame_number.rem_euclid(i64::MAX) as f64;
    let total_seconds = frame / fps;
    let h = (total_seconds / 3600.0).floor() as i64;
    let m = ((total_seconds % 3600.0) / 60.0).floor() as i64;
    let s = (total_seconds % 60.0).floor() as i64;
    let f = (frame as i64) % (fps.round() as i64).max(1);
    format!("{h:02}:{m:02}:{s:02}:{f:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timecode_formats_hours_minutes_seconds_frames() {
        assert_eq!(timecode(0, 24.0), "00:00:00:00");
        assert_eq!(timecode(24, 24.0), "00:00:01:00");
        assert_eq!(timecode(25, 24.0), "00:00:01:01");
        assert_eq!(timecode(24 * 60 * 60 + 9, 24.0), "01:00:00:09");
    }

    #[test]
    fn filmstrip_shows_the_whole_short_sequence_and_follows_the_playhead_when_zoomed() {
        let (cell, start, visible) = filmstrip_layout(6, 600.0, 1.0, 2);
        assert_eq!((start, visible), (0, 6));
        assert!((cell - 100.0).abs() < 0.01);
        let (cell, start, visible) = filmstrip_layout(100, 600.0, 2.0, 50);
        assert!(cell > 10.0);
        assert_eq!(visible, (600.0 / cell).floor() as usize);
        assert!(start <= 50 && 50 < start + visible);
    }

    #[test]
    fn cache_budget_evicts_the_farthest_entry() {
        let img = |v: u8| {
            let ci = crate::grade::preview::CachedImage {
                image: Arc::new(blenderui::paint::Image::from_rgba(1, 1, &[v, v, v, 255]).unwrap()),
                width: 1,
                height: 1,
                rgba: Arc::new(vec![v, v, v, 255]),
            };
            PreviewResultData {
                id: 0,
                graded: ci.clone(),
                original: ci.clone(),
                overlay: ci,
                histogram: Default::default(),
                width: 1,
                height: 1,
                device_used: String::new(),
                fallback_reason: None,
                elapsed_ms: 0.0,
            }
        };
        let one = image_bytes(&img(1));
        let mut cache = CacheState {
            budget_bytes: one,
            ..Default::default()
        };
        cache.insert(0, img(1), 0);
        cache.insert(1, img(2), 1);
        assert_eq!(cache.entries.len(), 1);
        assert!(cache.entries.contains_key(&1));
        assert!(cache.bytes <= cache.budget_bytes);
    }
}
