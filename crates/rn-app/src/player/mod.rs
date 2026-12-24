// Render Night - Realtime Sequence Player Subsystem
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod clock;
pub mod decoder;
pub mod lru_cache;
pub mod proxy;
pub mod ring_buffer;
pub mod scan;
pub mod watcher;

use std::path::{Path, PathBuf};
use std::result::Result as StdResult;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use clock::PlaybackClock;
use decoder::FrameDecoder;
use lru_cache::{DecodedFrame, FrameCache};
use proxy::ProxyManager;
use ring_buffer::{ReadAheadConfig, ReadAheadRingBuffer};
use rn_core::media::{CancelToken, Lane, MediaPool, ViewerProxy};
use watcher::SequenceWatcher;

#[derive(Debug, Clone)]
pub struct DecodeRequest {
    pub epoch: u64,
    pub frame: i32,
    pub path: PathBuf,
    pub target_dimensions: Option<(u32, u32)>,
}

pub type DecodeResult = (u64, StdResult<DecodedFrame, String>);
pub type DecodeResultReceiver = Arc<Mutex<std::sync::mpsc::Receiver<DecodeResult>>>;
/// Called from a decoder worker after a result is queued. The preview dock
/// uses it to wake the UI thread so the decoded frame is shown without input.
pub type DecodeWake = Arc<dyn Fn() + Send + Sync>;

/// Proxy settings shared by all decode workers.
#[derive(Debug, Clone)]
struct ProxyConfig {
    mode: ViewerProxy,
    viewport_edge: u32,
    interactive: bool,
}

/// Bounded decode pool on top of `rn_core::media::MediaPool`.
///
/// Workers default to `max(1, min(cores - 2, 4))`; the pool has High / Medium /
/// Low lanes and a latest-wins cancellation token that is checked before the
/// decode starts.
pub struct DecodePool {
    pool: MediaPool,
    result_tx: std::sync::mpsc::Sender<DecodeResult>,
    result_rx: DecodeResultReceiver,
    pub epoch: Arc<AtomicU64>,
    token: Arc<Mutex<CancelToken>>,
    proxy: Arc<Mutex<ProxyConfig>>,
    wake: Arc<Mutex<Option<DecodeWake>>>,
}

impl std::fmt::Debug for DecodePool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DecodePool")
            .field("epoch", &self.epoch.load(Ordering::Relaxed))
            .field("workers", &self.pool.workers())
            .finish()
    }
}

impl Clone for DecodePool {
    fn clone(&self) -> Self {
        Self {
            pool: self.pool.clone(),
            result_tx: self.result_tx.clone(),
            result_rx: Arc::clone(&self.result_rx),
            epoch: Arc::clone(&self.epoch),
            token: Arc::clone(&self.token),
            proxy: Arc::clone(&self.proxy),
            wake: Arc::clone(&self.wake),
        }
    }
}

impl DecodePool {
    /// Worker count 0 means auto (`max(1, min(cores - 2, 4))`).
    pub fn new(num_workers: usize) -> Self {
        Self::with_worker_count(num_workers.max(1))
    }

    /// Create a pool sized directly from the Settings worker count (0 = auto).
    pub fn from_settings(worker_threads: u32) -> Self {
        let pool = MediaPool::from_config(worker_threads);
        Self::build(pool)
    }

    fn with_worker_count(workers: usize) -> Self {
        Self::build(MediaPool::new(workers))
    }

    fn build(pool: MediaPool) -> Self {
        let (result_tx, result_rx) =
            std::sync::mpsc::channel::<(u64, StdResult<DecodedFrame, String>)>();
        Self {
            pool,
            result_tx,
            result_rx: Arc::new(Mutex::new(result_rx)),
            epoch: Arc::new(AtomicU64::new(1)),
            token: Arc::new(Mutex::new(CancelToken::new())),
            proxy: Arc::new(Mutex::new(ProxyConfig {
                mode: ViewerProxy::Auto,
                viewport_edge: 1280,
                interactive: true,
            })),
            wake: Arc::new(Mutex::new(None)),
        }
    }

    /// Set the callback a worker calls after it queues a result.
    pub fn set_wake(&self, cb: DecodeWake) {
        if let Ok(mut guard) = self.wake.lock() {
            *guard = Some(cb);
        }
    }

    /// Resize the pool live (0 = auto from Settings).
    pub fn set_worker_threads(&self, worker_threads: u32) {
        self.pool
            .set_workers(rn_core::media::config::resolve_worker_threads(worker_threads) as usize);
    }

    pub fn workers(&self) -> usize {
        self.pool.workers()
    }

    /// Proxy resolution mode for upcoming decodes.
    pub fn set_proxy(&self, mode: ViewerProxy, viewport_edge: u32) {
        if let Ok(mut p) = self.proxy.lock() {
            p.mode = mode;
            if viewport_edge > 0 {
                p.viewport_edge = viewport_edge;
            }
        }
    }

    /// True while playing / scrubbing / dragging (uses the smaller proxy).
    pub fn set_interactive(&self, interactive: bool) {
        if let Ok(mut p) = self.proxy.lock() {
            p.interactive = interactive;
        }
    }

    pub fn dispatch(&self, frame: i32, path: PathBuf, target_dimensions: Option<(u32, u32)>) {
        self.dispatch_lane(frame, path, target_dimensions, Lane::High);
    }

    /// Dispatch a decode on a specific lane. The latest-wins token is checked
    /// before the decode starts; superseded jobs are skipped, not run.
    pub fn dispatch_lane(
        &self,
        frame: i32,
        path: PathBuf,
        target_dimensions: Option<(u32, u32)>,
        lane: Lane,
    ) {
        let epoch = self.epoch.load(Ordering::Relaxed);
        let token = self
            .token
            .lock()
            .map(|t| t.clone())
            .unwrap_or_else(|_| CancelToken::new());
        let cfg = self.proxy.lock().map(|p| p.clone()).unwrap_or(ProxyConfig {
            mode: ViewerProxy::Auto,
            viewport_edge: 1280,
            interactive: true,
        });
        let epoch_arc = Arc::clone(&self.epoch);
        let wake = Arc::clone(&self.wake);
        let result_tx = self.result_tx.clone();
        self.pool.submit(lane, token.clone(), move || {
            if token.is_cancelled() || epoch_arc.load(Ordering::Relaxed) != epoch {
                return;
            }
            let res = if let Some(dims) = target_dimensions {
                FrameDecoder::decode_file(&path, frame, Some(dims))
            } else {
                FrameDecoder::decode_file_proxy(
                    &path,
                    frame,
                    cfg.mode,
                    cfg.viewport_edge,
                    cfg.interactive,
                )
            };
            if token.is_cancelled() || epoch_arc.load(Ordering::Relaxed) != epoch {
                return;
            }
            let _ = result_tx.send((epoch, res));
            let cb = wake.lock().ok().and_then(|g| g.clone());
            if let Some(cb) = cb {
                cb();
            }
        });
    }

    pub fn cancel_stale(&self) {
        self.epoch.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut t) = self.token.lock() {
            t.cancel();
            *t = CancelToken::new();
        }
    }

    /// Drain finished decode results without blocking. Each item carries the
    /// epoch it was decoded under.
    pub fn try_drain_results(&self) -> Vec<DecodeResult> {
        let mut out = Vec::new();
        if let Ok(rx) = self.result_rx.try_lock() {
            while let Ok(item) = rx.try_recv() {
                out.push(item);
            }
        }
        out
    }

    /// Number of queued jobs (High + Medium + Low).
    pub fn pending(&self) -> usize {
        self.pool.pending()
    }
}

#[derive(Debug, Clone)]
pub struct PerformanceHudStats {
    pub target_fps: f64,
    pub measured_fps: f64,
    pub dropped_frames: u64,
    pub drop_rate_pct: f64,
    pub cached_count: usize,
    pub ram_usage_mb: f64,
    pub budget_mb: f64,
    pub avg_decode_ms: f64,
    pub last_scrub_latency_ms: f64,
    pub is_proxy_active: bool,
}

#[derive(Debug, Clone)]
pub struct SequencePlayer {
    pub clock: PlaybackClock,
    pub cache: FrameCache,
    pub ring_buffer: ReadAheadRingBuffer,
    pub decode_pool: DecodePool,
    pub proxy_mgr: ProxyManager,
    pub watcher: SequenceWatcher,

    pub sequence_dir: Option<PathBuf>,
    pub file_pattern: String,
    pub missing_frames: Vec<i32>,

    pub zoom_level: f32, // 1.0 = 100%, 0.0 = fit
    pub pan_offset: (f32, f32),
    pub show_hud: bool,
    pub checkerboard_alpha: bool,
    pub current_frame_data: Option<DecodedFrame>,
    pub last_scrub_latency_ms: f64,
    /// Viewer proxy mode for interactive frames.
    pub proxy_mode: ViewerProxy,
    /// True while playing / scrubbing (interactive proxy cap).
    pub interactive: bool,
    /// Frame waiting for an async decode (latest wins).
    pub pending_frame: Option<i32>,
    /// Generation counter for scrub requests (latest wins).
    pub scrub_gen: u64,
    /// Set while the player needs periodic UI wakes; the repaint thread reads
    /// it so an idle, paused player does not redraw the window.
    pub repaint_hint: Arc<AtomicBool>,
}

impl Default for SequencePlayer {
    fn default() -> Self {
        Self::new(1, 250, 24.0)
    }
}

impl SequencePlayer {
    pub fn new(start_frame: i32, end_frame: i32, fps: f64) -> Self {
        let cfg = rn_core::media::AppConfig::default();
        Self::with_limits(
            start_frame,
            end_frame,
            fps,
            cfg.viewer_default_proxy,
            cfg.effective_worker_threads(),
            cfg.ram_budget_bytes(),
        )
    }

    /// Construct a player with the Settings proxy mode, worker count and RAM
    /// cache budget.
    pub fn with_limits(
        start_frame: i32,
        end_frame: i32,
        fps: f64,
        proxy_mode: ViewerProxy,
        worker_threads: u32,
        ram_budget_bytes: usize,
    ) -> Self {
        let pool = DecodePool::from_settings(worker_threads);
        pool.set_proxy(proxy_mode, 1280);
        Self {
            clock: PlaybackClock::new(start_frame, end_frame, fps),
            cache: FrameCache::new(ram_budget_bytes),
            ring_buffer: ReadAheadRingBuffer::new(ReadAheadConfig::default()),
            decode_pool: pool,
            proxy_mgr: ProxyManager::new(),
            watcher: SequenceWatcher::new(),
            sequence_dir: None,
            file_pattern: "frame_####.png".to_string(),
            missing_frames: Vec::new(),
            zoom_level: 0.0, // Fit
            pan_offset: (0.0, 0.0),
            show_hud: true,
            checkerboard_alpha: true,
            current_frame_data: None,
            last_scrub_latency_ms: 0.0,
            proxy_mode,
            interactive: true,
            pending_frame: None,
            scrub_gen: 1,
            repaint_hint: Arc::new(AtomicBool::new(true)),
        }
    }

    /// Refresh the repaint hint (true while playing or a decode is pending).
    fn update_repaint_hint(&self) {
        self.repaint_hint
            .store(self.wants_redraw(), Ordering::Relaxed);
    }

    /// Set the viewer proxy mode (from the `Proxy: Auto/Full/Half/Quarter`
    /// control or Settings).
    pub fn set_proxy_mode(&mut self, mode: ViewerProxy) {
        self.proxy_mode = mode;
        self.decode_pool.set_proxy(mode, 1280);
    }

    pub fn set_worker_threads(&mut self, worker_threads: u32) {
        self.decode_pool.set_worker_threads(worker_threads);
    }

    pub fn set_ram_budget_bytes(&mut self, bytes: usize) {
        self.cache.set_budget_bytes(bytes);
    }

    /// Mark interactive (playing / scrubbing) vs settled.
    pub fn set_interactive(&mut self, interactive: bool) {
        self.interactive = interactive;
        self.decode_pool.set_interactive(interactive);
    }

    /// True when the player needs a repaint (playing, interactive, or a
    /// pending decode). Lets the idle tick thread stay quiet.
    pub fn wants_redraw(&self) -> bool {
        self.clock.is_playing
            || self.pending_frame.is_some()
            || self.decode_pool.pending() > 0
            || self.ring_buffer.queue_len() > 0
    }

    /// True while a decode is in flight for the wanted frame.
    pub fn needs_repaint(&self) -> bool {
        self.wants_redraw()
    }

    /// Load or open a sequence from directory
    pub fn load_sequence(&mut self, dir: &Path, pattern: &str, start: i32, end: i32, fps: f64) {
        self.sequence_dir = Some(dir.to_path_buf());
        self.file_pattern = pattern.to_string();
        self.clock = PlaybackClock::new(start, end, fps);
        self.cache.clear();
        self.decode_pool.cancel_stale();
        self.ring_buffer.cancel_stale();
        self.watcher.start_watching(dir).ok();

        // Check for missing frames
        self.missing_frames.clear();
        for f in start..=end {
            let path = self.resolve_frame_path(f);
            if !path.exists() {
                self.missing_frames.push(f);
            }
        }

        // Decode first frame immediately
        self.seek_and_load(start);
    }

    pub fn resolve_frame_path(&self, frame: i32) -> PathBuf {
        let Some(ref dir) = self.sequence_dir else {
            return PathBuf::from(format!("frame_{:04}.png", frame));
        };

        let file_name = scan::expand_frame_pattern(&self.file_pattern, frame);

        dir.join(file_name)
    }

    /// Poll completed off-thread decode results
    pub fn poll_completed_decodes(&mut self) {
        if let Ok(rx) = self.decode_pool.result_rx.try_lock() {
            let cur_epoch = self.decode_pool.epoch.load(Ordering::Relaxed);
            while let Ok((epoch, res)) = rx.try_recv() {
                if epoch == cur_epoch {
                    if let Ok(decoded) = res {
                        let frame = decoded.frame;
                        self.cache.insert(decoded.clone());
                        self.ring_buffer.mark_completed(frame);
                        if frame == self.clock.current_frame {
                            self.current_frame_data = Some(decoded);
                            if self.pending_frame == Some(frame) {
                                self.pending_frame = None;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Primary clock tick invoked on display refresh turn
    pub fn tick(&mut self, now: Instant) {
        // Drain any finished off-thread decodes first
        self.poll_completed_decodes();

        // Poll live folder watcher
        let new_files = self.watcher.poll_new_files();
        if !new_files.is_empty() {
            // Re-evaluate missing frames when render is actively outputting
            let seq_dir = self.sequence_dir.clone();
            let pat = self.file_pattern.clone();
            self.missing_frames.retain(|&f| {
                let path = if let Some(ref dir) = seq_dir {
                    dir.join(scan::expand_frame_pattern(&pat, f))
                } else {
                    PathBuf::from(scan::expand_frame_pattern(&pat, f))
                };
                !path.exists()
            });
        }

        let is_ready = self.cache.contains(self.clock.current_frame);
        let (current_frame, changed) = self.clock.update(now, is_ready);

        if changed {
            if let Some(cached) = self.cache.get(current_frame) {
                self.current_frame_data = Some(cached);
            } else {
                // Never block the UI thread: queue the frame on the High lane
                // and show it when the decode finishes. Latest frame wins.
                self.pending_frame = Some(current_frame);
                let path = self.resolve_frame_path(current_frame);
                self.decode_pool
                    .dispatch_lane(current_frame, path, None, Lane::High);
            }
        }

        // Update read-ahead ring buffer priorities with effective in/out range
        let cached = self.cache.cached_frames();
        self.ring_buffer.update_priority(
            current_frame,
            self.clock.effective_start(),
            self.clock.effective_end(),
            self.clock.fps,
            self.clock.is_playing,
            self.clock.shuttle_speed >= 0,
            &cached,
        );

        // Dispatch next frames to the Medium lane (playback lookahead).
        let mut lookahead = 0;
        while let Some(next_frame) = self.ring_buffer.pop_next_to_decode() {
            let path = self.resolve_frame_path(next_frame);
            let lane = if lookahead < 2 {
                Lane::Medium
            } else {
                Lane::Low
            };
            self.decode_pool.dispatch_lane(next_frame, path, None, lane);
            lookahead += 1;
            if lookahead >= 6 {
                break;
            }
        }

        self.update_repaint_hint();

        // Automated proxy trigger evaluation
        let is_exr = self.file_pattern.to_lowercase().ends_with(".exr");
        if self
            .proxy_mgr
            .should_trigger_proxy(now, self.clock.drop_rate_pct(), is_exr)
        {
            if let Some(ref dir) = self.sequence_dir {
                let cache_key = ProxyManager::compute_cache_key(
                    dir,
                    self.clock.start_frame,
                    self.clock.end_frame,
                    0,
                );
                let proxy_path = dir.join(cache_key);
                let input_pat = dir.join(&self.file_pattern).to_string_lossy().to_string();
                self.proxy_mgr
                    .spawn_proxy_generation(
                        &input_pat,
                        self.clock.start_frame,
                        self.clock.fps,
                        &proxy_path,
                    )
                    .ok();
            }
        }
    }

    /// Latest-wins async scrub: only the newest seek target is decoded.
    /// Cancels superseded in-flight decodes; does not block the UI thread.
    pub fn scrub_to(&mut self, target_frame: i32) {
        let t0 = Instant::now();
        self.clock.seek(target_frame);
        self.decode_pool.cancel_stale();
        self.ring_buffer.cancel_stale();
        self.scrub_gen = self.scrub_gen.wrapping_add(1);
        let target = self.clock.current_frame;

        if let Some(cached) = self.cache.get(target) {
            self.current_frame_data = Some(cached);
            self.pending_frame = None;
        } else {
            self.pending_frame = Some(target);
            let path = self.resolve_frame_path(target);
            self.decode_pool
                .dispatch_lane(target, path, None, Lane::High);
        }
        self.last_scrub_latency_ms = (Instant::now() - t0).as_secs_f64() * 1000.0;
        self.update_repaint_hint();
    }

    /// Immediate scrubbing to a target frame with latency measurement.
    /// Kept synchronous so headless tools and tests get the frame at once.
    /// UI code should call [`Self::scrub_to`] to stay non-blocking.
    pub fn seek_and_load(&mut self, target_frame: i32) {
        let t0 = Instant::now();
        self.clock.seek(target_frame);
        self.decode_pool.cancel_stale();
        self.ring_buffer.cancel_stale();
        let target = self.clock.current_frame;

        if let Some(cached) = self.cache.get(target) {
            self.current_frame_data = Some(cached);
        } else {
            let path = self.resolve_frame_path(target);
            let res = FrameDecoder::decode_file_proxy(
                &path,
                target,
                self.proxy_mode,
                1280,
                self.interactive,
            );
            if let Ok(decoded) = res {
                self.cache.insert(decoded.clone());
                self.current_frame_data = Some(decoded);
            }
        }

        self.last_scrub_latency_ms = (Instant::now() - t0).as_secs_f64() * 1000.0;
        self.update_repaint_hint();
    }

    pub fn handle_key(&mut self, key: &str, shift: bool, alt: bool) {
        match key {
            "Space" => self.clock.toggle_play(),
            "ArrowRight" => {
                let step = if shift { 10 } else { 1 };
                self.scrub_to(self.clock.current_frame + step);
            }
            "ArrowLeft" => {
                let step = if shift { 10 } else { 1 };
                self.scrub_to(self.clock.current_frame - step);
            }
            "j" | "J" => self.clock.shuttle_reverse(),
            "k" | "K" => self.clock.pause(),
            "l" | "L" => self.clock.shuttle_forward(),
            "i" | "I" => self.clock.set_in_marker(self.clock.current_frame),
            "o" | "O" => self.clock.set_out_marker(self.clock.current_frame),
            "x" | "X" if alt => self.clock.clear_markers(),
            "f" | "F" => {
                self.zoom_level = 0.0; // Fit
                self.pan_offset = (0.0, 0.0);
            }
            "1" => {
                self.zoom_level = 1.0; // 100% 1:1
                self.pan_offset = (0.0, 0.0);
            }
            "s" | "S" => self.show_hud = !self.show_hud,
            _ => {}
        }
    }

    pub fn get_hud_stats(&self) -> PerformanceHudStats {
        PerformanceHudStats {
            target_fps: self.clock.fps
                * self.clock.speed_multiplier
                * (self.clock.shuttle_speed as f64).abs(),
            measured_fps: self.clock.measured_fps(),
            dropped_frames: self.clock.dropped_frames,
            drop_rate_pct: self.clock.drop_rate_pct(),
            cached_count: self.cache.cached_frames().len(),
            ram_usage_mb: self.cache.current_usage_mb(),
            budget_mb: self.cache.budget_mb(),
            avg_decode_ms: self.cache.average_decode_ms(),
            last_scrub_latency_ms: self.last_scrub_latency_ms,
            is_proxy_active: self.proxy_mgr.is_ready(),
        }
    }
}
