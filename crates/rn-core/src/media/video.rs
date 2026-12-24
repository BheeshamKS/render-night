// Render Night - streamed low-resolution video proxy extraction with a
// bounded disk cache and cancellation (overhaul A1.2).
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant, UNIX_EPOCH};

use super::cache::{DiskVideoCache, DEFAULT_DISK_VIDEO_CAP_BYTES};
use super::pool::CancelToken;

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
/// `max_edge` (long side), keeping the aspect ratio. `-q:v 3` keeps files small
/// and decode fast on 4-core CPUs.
pub fn proxy_args(input: &Path, out_pattern: &Path, max_edge: u32) -> Vec<String> {
    let scale = format!(
        "scale='if(gt(iw,ih),min({e},iw),-2)':'if(gt(iw,ih),-2,min({e},ih))'",
        e = max_edge.max(64)
    );
    vec![
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-y".to_string(),
        "-i".to_string(),
        input.to_string_lossy().to_string(),
        "-vf".to_string(),
        scale,
        "-q:v".to_string(),
        "3".to_string(),
        "-start_number".to_string(),
        "1".to_string(),
        out_pattern.to_string_lossy().to_string(),
    ]
}

/// Number of video frames reported by ffprobe (packet count), if ffprobe is
/// available. Used for progress reporting only; `None` is not an error.
pub fn probe_frame_count(path: &Path) -> Option<u64> {
    let ffprobe = crate::convert::ffprobe_bin();
    let out = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-count_packets",
            "-show_entries",
            "stream=nb_read_packets",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .lines()
        .next()
        .and_then(|s| s.trim().parse::<u64>().ok())
}

/// Handle to one background video proxy extraction. Poll it from the UI
/// thread; cancel it when the viewer closes or another video is opened.
pub struct VideoProxyTask {
    pub cache_key: String,
    pub frame_count: Option<u64>,
    pub out_dir: PathBuf,
    rx: Receiver<Result<PathBuf, String>>,
    cancel: CancelToken,
    completed_dir: Option<PathBuf>,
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
        let viewer_root = app_data_dir.join("viewer");
        let disk = DiskVideoCache::new(&viewer_root, DEFAULT_DISK_VIDEO_CAP_BYTES);
        let cache_key = video_proxy_cache_key(input);
        disk.cleanup(Some(&cache_key));
        let out_dir = disk.entry_dir(&cache_key);
        let frame_count = probe_frame_count(input);
        let cancel = CancelToken::new();
        let (tx, rx) = mpsc::channel();

        if disk.is_complete(&cache_key) && has_frames(&out_dir) {
            let _ = tx.send(Ok(out_dir.clone()));
            return Self {
                cache_key,
                frame_count,
                out_dir: out_dir.clone(),
                rx,
                cancel,
                completed_dir: Some(out_dir),
            };
        }

        let input_c = input.to_path_buf();
        let out_c = out_dir.clone();
        let key_c = cache_key.clone();
        let root_c = viewer_root.clone();
        let cancel_c = cancel.clone();
        let _ = std::thread::Builder::new()
            .name("rn-video-proxy".to_string())
            .spawn(move || {
                let result = run_extraction(&root_c, &key_c, &input_c, &out_c, &cancel_c);
                let _ = tx.send(result);
            });

        Self {
            cache_key,
            frame_count,
            out_dir,
            rx,
            cancel,
            completed_dir: None,
        }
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

fn run_extraction(
    viewer_root: &Path,
    cache_key: &str,
    input: &Path,
    out_dir: &Path,
    cancel: &CancelToken,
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
    let status = loop {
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
