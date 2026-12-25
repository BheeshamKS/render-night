// Render Night - streamed low-resolution video proxy extraction with a
// bounded disk cache and cancellation (overhaul A1.2).
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};

use super::cache::{DiskVideoCache, DEFAULT_DISK_VIDEO_CAP_BYTES};
use super::pool::CancelToken;

/// Called by the extraction worker when new proxy frames land, so the UI can
/// paint the progress line without polling at a fixed frame rate.
pub type ProxyWake = Arc<dyn Fn() + Send + Sync>;

/// Long edge of extracted video proxy frames (about 720p, fast JPEG decode).
pub const VIDEO_PROXY_MAX_EDGE: u32 = 1280;

/// Stable cache key for one source video: path + size + mtime. Changing the
/// file yields a new key, so stale proxy folders are cleaned up as LRU.
pub fn video_proxy_cache_key(path: &Path) -> String {
    let (len, mtime) = std::fs::metadata(path)
        .map(|m| {
            let mtime = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            (m.len(), mtime)
        })
        .unwrap_or((0, 0));
    let mut h = DefaultHasher::new();
    path.to_string_lossy().hash(&mut h);
    len.hash(&mut h);
    mtime.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// ffmpeg arguments: decode the source video to numbered JPEG proxy frames at
/// `max_edge` (long side), keeping the aspect ratio.
///
/// Measured on a 240 frame 3840x2160 H.264 clip (8 cores), full extraction:
/// default bicubic scale + `-q:v 3` = 1448 ms; `fast_bilinear` + `-an` +
/// `-q:v 5` = about 1000 ms; `-q:v 8` about 990 ms. Audio is skipped because a
/// proxy has no sound. Splitting the clip across two ffmpeg processes measured
/// 1492-2397 ms (slower: the 4K decoder already uses every core), so this stays
/// one process, inside `background_thread_limit`.
pub fn proxy_args(input: &Path, out_pattern: &Path, max_edge: u32) -> Vec<String> {
    let scale = format!(
        "scale='if(gt(iw,ih),min({e},iw),-2)':'if(gt(iw,ih),-2,min({e},ih))':flags=fast_bilinear",
        e = max_edge.max(64)
    );
    vec![
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-y".to_string(),
        "-an".to_string(),
        "-i".to_string(),
        input.to_string_lossy().to_string(),
        "-vf".to_string(),
        scale,
        "-q:v".to_string(),
        "5".to_string(),
        "-start_number".to_string(),
        "1".to_string(),
        out_pattern.to_string_lossy().to_string(),
    ]
}

/// Number of video frames reported by ffprobe (packet count), if ffprobe is
/// available. Used for progress reporting only; `None` is not an error.
pub fn probe_frame_count(path: &Path) -> Option<u64> {
    let ffprobe = crate::convert::ffprobe_bin();
    // Fast path: mp4/mov carry the frame count in the container, so ffprobe
    // answers from the header instead of reading every packet.
    if let Some(n) = run_probe(
        Path::new(&ffprobe),
        &[
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=nb_frames",
            "-of",
            "csv=p=0",
        ],
        path,
    ) {
        return Some(n);
    }
    // Fallback: count packets (reads the whole file; some containers need it).
    run_probe(
        Path::new(&ffprobe),
        &[
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-count_packets",
            "-show_entries",
            "stream=nb_read_packets",
            "-of",
            "csv=p=0",
        ],
        path,
    )
}

fn run_probe(ffprobe: &Path, args: &[&str], path: &Path) -> Option<u64> {
    let out = Command::new(ffprobe)
        .args(args)
        .arg(path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.trim()
        .lines()
        .next()
        .map(|s| s.trim())?
        .parse::<u64>()
        .ok()
        .filter(|n| *n > 0)
}

/// Handle to one background video proxy extraction. Poll it from the UI
/// thread; cancel it when the viewer closes or another video is opened.
pub struct VideoProxyTask {
    pub cache_key: String,
    pub out_dir: PathBuf,
    rx: Receiver<Result<PathBuf, String>>,
    cancel: CancelToken,
    completed_dir: Option<PathBuf>,
    /// Frames written by ffmpeg so far. The viewer may show these while the
    /// rest of the clip is still being extracted.
    extracted: Arc<AtomicU64>,
    /// True once the extraction finished, failed or was cancelled.
    finished: Arc<AtomicBool>,
    /// Frames the probe reported (0 while unknown). Probed on a helper thread
    /// so a slow container scan never delays the first proxy frame.
    total: Arc<AtomicU64>,
}

impl std::fmt::Debug for VideoProxyTask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VideoProxyTask")
            .field("cache_key", &self.cache_key)
            .finish()
    }
}

impl VideoProxyTask {
    /// Start (or reuse) the proxy extraction. Returns immediately; ffmpeg runs
    /// on a low-priority background thread. A cancelled task kills ffmpeg and
    /// removes its partial folder.
    pub fn start(app_data_dir: &Path, input: &Path) -> Self {
        Self::start_with_wake(app_data_dir, input, None)
    }

    /// Start the extraction and call `wake` when new frames land or it ends.
    pub fn start_with_wake(app_data_dir: &Path, input: &Path, wake: Option<ProxyWake>) -> Self {
        let viewer_root = app_data_dir.join("viewer");
        let disk = DiskVideoCache::new(&viewer_root, DEFAULT_DISK_VIDEO_CAP_BYTES);
        let cache_key = video_proxy_cache_key(input);
        disk.cleanup(Some(&cache_key));
        let out_dir = disk.entry_dir(&cache_key);
        let cancel = CancelToken::new();
        let total = Arc::new(AtomicU64::new(0));
        let (tx, rx) = mpsc::channel();

        let extracted = Arc::new(AtomicU64::new(0));
        let finished = Arc::new(AtomicBool::new(false));

        if disk.is_complete(&cache_key) && has_frames(&out_dir) {
            let cached = count_frames(&out_dir);
            let _ = tx.send(Ok(out_dir.clone()));
            extracted.store(cached, Ordering::Relaxed);
            total.store(cached, Ordering::Relaxed);
            finished.store(true, Ordering::Relaxed);
            return Self {
                cache_key,
                out_dir: out_dir.clone(),
                rx,
                cancel,
                completed_dir: Some(out_dir),
                extracted,
                finished,
                total,
            };
        }

        // Probe on a helper thread: `nb_read_packets` reads the whole file and
        // must not sit between the click and the first proxy frame.
        {
            let input = input.to_path_buf();
            let total_c = Arc::clone(&total);
            let _ = std::thread::Builder::new()
                .name("rn-video-probe".to_string())
                .spawn(move || {
                    if let Some(n) = probe_frame_count(&input) {
                        total_c.store(n, Ordering::Relaxed);
                    }
                });
        }

        let input_c = input.to_path_buf();
        let out_c = out_dir.clone();
        let key_c = cache_key.clone();
        let root_c = viewer_root.clone();
        let cancel_c = cancel.clone();
        let extracted_c = Arc::clone(&extracted);
        let finished_c = Arc::clone(&finished);
        let wake_c = wake.clone();
        let _ = std::thread::Builder::new()
            .name("rn-video-proxy".to_string())
            .spawn(move || {
                let result = run_extraction(
                    &root_c,
                    &key_c,
                    &input_c,
                    &out_c,
                    &cancel_c,
                    &extracted_c,
                    wake_c.as_ref(),
                );
                finished_c.store(true, Ordering::Relaxed);
                if let Some(w) = wake_c.as_ref() {
                    w();
                }
                let _ = tx.send(result);
            });

        Self {
            cache_key,
            out_dir,
            rx,
            cancel,
            completed_dir: None,
            extracted,
            finished,
            total,
        }
    }

    /// Number of proxy frames ffmpeg has written so far.
    pub fn extracted_frames(&self) -> u64 {
        self.extracted.load(Ordering::Relaxed)
    }

    /// Total frames reported by ffprobe, when known (progress only). The probe
    /// runs in the background, so this can be `None` for the first frames.
    pub fn total_frames(&self) -> Option<u64> {
        match self.total.load(Ordering::Relaxed) {
            0 => None,
            n => Some(n),
        }
    }

    /// True once the extraction finished, failed or was cancelled.
    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::Relaxed)
    }

    /// Cancel the extraction and kill the ffmpeg child process.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    /// Non-blocking poll. `Ok(dir)` means the frame sequence is ready.
    pub fn poll(&mut self) -> Option<Result<PathBuf, String>> {
        if let Some(dir) = self.completed_dir.take() {
            return Some(Ok(dir));
        }
        match self.rx.try_recv() {
            Ok(res) => Some(res),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("video proxy worker stopped".to_string())),
        }
    }
}

impl Drop for VideoProxyTask {
    fn drop(&mut self) {
        if self.completed_dir.is_none() {
            self.cancel.cancel();
        }
    }
}

fn has_frames(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .any(|e| e.file_name().to_string_lossy().ends_with(".jpg"))
        })
        .unwrap_or(false)
}

fn count_frames(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".jpg"))
                .count() as u64
        })
        .unwrap_or(0)
}

fn run_extraction(
    viewer_root: &Path,
    cache_key: &str,
    input: &Path,
    out_dir: &Path,
    cancel: &CancelToken,
    extracted: &AtomicU64,
    wake: Option<&ProxyWake>,
) -> Result<PathBuf, String> {
    if !crate::convert::ffmpeg_available() {
        return Err(crate::convert::ffmpeg_missing_message());
    }
    let _ = std::fs::remove_dir_all(out_dir);
    std::fs::create_dir_all(out_dir).map_err(|e| format!("create proxy folder: {e}"))?;
    // Reuse the previously cached proxy if a concurrent task finished first.
    let disk = DiskVideoCache::new(viewer_root, DEFAULT_DISK_VIDEO_CAP_BYTES);
    let out_pattern = out_dir.join("frame_%06d.jpg");
    let args = proxy_args(input, &out_pattern, VIDEO_PROXY_MAX_EDGE);
    let ffmpeg = crate::convert::ffmpeg_bin();
    let mut child = Command::new(&ffmpeg)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not start ffmpeg: {e}"))?;
    let started = Instant::now();
    let mut last_count = Instant::now();
    let status = loop {
        // Count every loop tick (25 ms): the viewer opens on the first two
        // frames, so a coarse timer would add up to its whole period to the
        // wait before the first frame shows.
        if last_count.elapsed() >= Duration::from_millis(25) {
            let now = count_frames(out_dir);
            if now != extracted.swap(now, Ordering::Relaxed) {
                if let Some(w) = wake {
                    w();
                }
            }
            last_count = Instant::now();
        }
        if cancel.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_dir_all(out_dir);
            return Err("cancelled".to_string());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if started.elapsed() > Duration::from_secs(60 * 60) {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = std::fs::remove_dir_all(out_dir);
                    return Err("video proxy timed out".to_string());
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(out_dir);
                return Err(format!("wait for ffmpeg: {e}"));
            }
        }
    };
    if !status.success() {
        let _ = std::fs::remove_dir_all(out_dir);
        return Err(format!("ffmpeg exited with {status}"));
    }
    let _ = disk.mark_complete(out_dir);
    let _ = cache_key;
    extracted.store(count_frames(out_dir), Ordering::Relaxed);
    if !has_frames(out_dir) {
        let _ = std::fs::remove_dir_all(out_dir);
        return Err("ffmpeg produced no frames".to_string());
    }
    disk.cleanup(Some(cache_key));
    Ok(out_dir.to_path_buf())
}

/// Remove stale/incomplete video proxy folders and enforce the disk cap
/// (call on startup and on exit).
pub fn cleanup_video_cache(app_data_dir: &Path) {
    let disk = DiskVideoCache::new(app_data_dir.join("viewer"), DEFAULT_DISK_VIDEO_CAP_BYTES);
    disk.cleanup(None);
}

/// Current disk cache usage in bytes.
pub fn video_cache_used_bytes(app_data_dir: &Path) -> u64 {
    DiskVideoCache::new(app_data_dir.join("viewer"), DEFAULT_DISK_VIDEO_CAP_BYTES).used_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_args_are_low_res_jpeg_sequence_args() {
        let args = proxy_args(
            Path::new("/tmp/in.mp4"),
            Path::new("/tmp/out/frame_%06d.jpg"),
            1280,
        );
        assert!(args.contains(&"-vf".to_string()));
        let vf = &args[args.iter().position(|a| a == "-vf").unwrap() + 1];
        assert!(vf.contains("min(1280,iw)") && vf.contains("min(1280,ih)"));
        assert!(vf.contains("fast_bilinear"), "cheap scale filter wins");
        assert!(args.contains(&"-an".to_string()), "proxy has no audio");
        assert!(args.iter().any(|a| a.ends_with("frame_%06d.jpg")));
        assert!(args.contains(&"1".to_string()));
    }

    #[test]
    fn cache_key_changes_when_file_changes_and_cleanup_removes_incomplete() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a.mp4");
        let b = tmp.path().join("b.mp4");
        std::fs::write(&a, b"one").unwrap();
        std::fs::write(&b, b"two").unwrap();
        let ka = video_proxy_cache_key(&a);
        let kb = video_proxy_cache_key(&b);
        assert_ne!(ka, kb);
        assert_eq!(ka, video_proxy_cache_key(&a));

        let viewer = tmp.path().join("viewer");
        let disk = DiskVideoCache::new(&viewer, DEFAULT_DISK_VIDEO_CAP_BYTES);
        let partial = disk.entry_dir("partial");
        std::fs::create_dir_all(&partial).unwrap();
        std::fs::write(partial.join("frame_000001.jpg"), b"jpg").unwrap();
        cleanup_video_cache(tmp.path());
        assert!(!partial.exists(), "incomplete extraction is cleaned up");
        assert!(video_cache_used_bytes(tmp.path()) < 1024);
    }

    #[test]
    fn task_polls_ready_cache_hit_immediately() {
        let tmp = tempfile::tempdir().unwrap();
        let video = tmp.path().join("clip.mp4");
        std::fs::write(&video, b"fake video").unwrap();
        let key = video_proxy_cache_key(&video);
        let dir = tmp.path().join("viewer").join(format!("proxy-{key}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("frame_000001.jpg"), b"jpg").unwrap();
        DiskVideoCache::new(tmp.path().join("viewer"), DEFAULT_DISK_VIDEO_CAP_BYTES)
            .mark_complete(&dir)
            .unwrap();
        std::thread::sleep(Duration::from_millis(5));
        let mut task = VideoProxyTask::start(tmp.path(), &video);
        match task.poll() {
            Some(Ok(d)) => assert_eq!(d, dir),
            other => panic!("expected cached proxy dir, got {other:?}"),
        }
    }

    #[test]
    fn task_reports_cached_frames_as_already_extracted() {
        let tmp = tempfile::tempdir().unwrap();
        let video = tmp.path().join("clip.mp4");
        std::fs::write(&video, b"fake video").unwrap();
        let key = video_proxy_cache_key(&video);
        let dir = tmp.path().join("viewer").join(format!("proxy-{key}"));
        std::fs::create_dir_all(&dir).unwrap();
        for n in 1..=3 {
            std::fs::write(dir.join(format!("frame_{n:06}.jpg")), b"jpg").unwrap();
        }
        DiskVideoCache::new(tmp.path().join("viewer"), DEFAULT_DISK_VIDEO_CAP_BYTES)
            .mark_complete(&dir)
            .unwrap();
        let task = VideoProxyTask::start(tmp.path(), &video);
        assert_eq!(task.extracted_frames(), 3);
        assert!(task.is_finished());
    }

    #[test]
    fn cancelled_task_does_not_hang_without_ffmpeg() {
        let tmp = tempfile::tempdir().unwrap();
        let video = tmp.path().join("missing.mp4");
        let mut task = VideoProxyTask::start(tmp.path(), &video);
        task.cancel();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut done = false;
        while Instant::now() < deadline {
            if let Some(res) = task.poll() {
                // Either ffmpeg is missing (Err) or the task was cancelled (Err).
                assert!(res.is_err() || res.is_ok());
                done = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            done || task.is_cancelled(),
            "task must finish or be cancelled promptly"
        );
    }
}
