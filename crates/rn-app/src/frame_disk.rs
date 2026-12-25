// Render Night - disk cache of small decoded preview frames
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Small frames (about 1280 px JPEG) keyed by source path + mtime + size +
// proxy edge, under `<app data>/viewer/frame-cache/` with a `.complete`
// marker next to every entry (like the video proxy). LRU capped by the cache
// budget (`memory_cache_budget_gb`, clamped to 2 GiB like the video cache).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Smallest disk frame cache allowance (the old 192 MiB floor, rounded).
pub const MIN_DISK_FRAME_CAP_BYTES: u64 = 192 * 1024 * 1024;
/// Largest disk frame cache allowance (same 2 GB cap as the video proxy).
pub const MAX_DISK_FRAME_CAP_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// JPEG quality for cached frames: small files, no visible scrub artefacts.
pub const FRAME_JPEG_QUALITY: u8 = 88;

#[derive(Clone, Debug)]
struct RootInfo {
    dir: PathBuf,
    cap_bytes: u64,
}

static ROOT: OnceLock<RootInfo> = OnceLock::new();

struct WriteJob {
    path: PathBuf,
    edge: u32,
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

static WRITER: OnceLock<std::sync::mpsc::Sender<WriteJob>> = OnceLock::new();
static PENDING: AtomicUsize = AtomicUsize::new(0);

/// Bucketed cache edge for a proxy target: the cache stores small frames at
/// these sizes only, so nearby viewport sizes share one entry.
pub fn bucket_edge(edge: u32) -> Option<u32> {
    if edge == 0 || edge > 1280 {
        return None;
    }
    for bucket in [320u32, 480, 640, 960, 1280] {
        if edge <= bucket {
            return Some(bucket);
        }
    }
    Some(1280)
}

fn cap_for_budget(ram_budget_bytes: usize) -> u64 {
    (ram_budget_bytes as u64).clamp(MIN_DISK_FRAME_CAP_BYTES, MAX_DISK_FRAME_CAP_BYTES)
}

/// Set the cache folder once per process (first caller wins). `app_data_dir`
/// is the app data folder; the budget is read from `AppConfig`.
pub fn init_cache_root(app_data_dir: &Path) {
    let cfg = rn_core::config::AppConfig::load(app_data_dir);
    let _ = ROOT.set(RootInfo {
        dir: app_data_dir.join("viewer").join("frame-cache"),
        cap_bytes: cap_for_budget(cfg.ram_budget_bytes()),
    });
}

pub fn cache_dir() -> Option<PathBuf> {
    ROOT.get().map(|r| r.dir.clone())
}

pub fn cap_bytes() -> Option<u64> {
    ROOT.get().map(|r| r.cap_bytes)
}

fn file_stamp(path: &Path) -> Option<(u128, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((mtime, meta.len()))
}

/// Cache key string: path + mtime (ns) + size + proxy edge bucket.
pub fn cache_key(path: &Path, mtime_ns: u128, size: u64, bucket: u32) -> String {
    let mut h = DefaultHasher::new();
    path.to_string_lossy().hash(&mut h);
    mtime_ns.hash(&mut h);
    size.hash(&mut h);
    bucket.hash(&mut h);
    format!("{:016x}-{bucket}", h.finish())
}

fn entry_paths(dir: &Path, key: &str) -> (PathBuf, PathBuf) {
    (
        dir.join(format!("{key}.jpg")),
        dir.join(format!("{key}.complete")),
    )
}

fn touch(path: &Path) {
    // LRU order uses the marker's mtime; bump it on every hit.
    if let Ok(f) = std::fs::File::options().write(true).open(path) {
        let _ = f.set_modified(SystemTime::now());
    }
}

pub fn total_bytes() -> u64 {
    let Some(info) = ROOT.get() else {
        return 0;
    };
    scan_bytes(&info.dir)
}

pub fn entry_count() -> usize {
    let Some(info) = ROOT.get() else {
        return 0;
    };
    std::fs::read_dir(&info.dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "complete"))
                .count()
        })
        .unwrap_or(0)
}

fn scan_bytes(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| e.metadata().ok())
                .map(|m| m.len())
                .sum()
        })
        .unwrap_or(0)
}

/// Queue the small-frame write (JPEG encode + atomic file write) on the
/// cache's background writer thread. The cold decode path only pays for
/// cloning the RGBA buffer; warm reads see the entry when the writer finishes
/// it (or after [`flush_pending`]).
pub fn submit_encode(path: &Path, edge: u32, width: u32, height: u32, rgba: Vec<u8>) {
    if bucket_edge(edge).is_none() || ROOT.get().is_none() {
        return;
    }
    let tx = WRITER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<WriteJob>();
        let _ = std::thread::Builder::new()
            .name("rn-frame-cache".to_string())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    if let Some(jpeg) = crate::decode::encode_jpeg(
                        job.width,
                        job.height,
                        &job.rgba,
                        FRAME_JPEG_QUALITY,
                    ) {
                        put_jpeg(&job.path, job.edge, &jpeg);
                    }
                    PENDING.fetch_sub(1, Ordering::SeqCst);
                }
            });
        tx
    });
    PENDING.fetch_add(1, Ordering::SeqCst);
    if tx
        .send(WriteJob {
            path: path.to_path_buf(),
            edge,
            width,
            height,
            rgba,
        })
        .is_err()
    {
        PENDING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Wait until every queued small-frame write is on disk (bounded wait).
pub fn flush_pending(timeout: Duration) -> bool {
    let start = std::time::Instant::now();
    while PENDING.load(Ordering::SeqCst) > 0 {
        if start.elapsed() > timeout {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    true
}

/// Read a cached small frame (JPEG bytes). Touches the entry for LRU order.
pub fn get_jpeg(path: &Path, edge: u32) -> Option<Vec<u8>> {
    let info = ROOT.get()?;
    let bucket = bucket_edge(edge)?;
    let (mtime_ns, size) = file_stamp(path)?;
    let key = cache_key(path, mtime_ns, size, bucket);
    let (jpg, marker) = entry_paths(&info.dir, &key);
    if !marker.is_file() {
        return None;
    }
    let bytes = std::fs::read(&jpg).ok()?;
    touch(&marker);
    Some(bytes)
}

/// Store a cached small frame atomically: `.tmp` -> rename -> `.complete`.
/// Returns the number of bytes evicted (0 when no eviction was needed).
pub fn put_jpeg(path: &Path, edge: u32, jpeg: &[u8]) -> u64 {
    let Some(info) = ROOT.get() else {
        return 0;
    };
    let Some(bucket) = bucket_edge(edge) else {
        return 0;
    };
    let Some((mtime_ns, size)) = file_stamp(path) else {
        return 0;
    };
    if jpeg.is_empty() {
        return 0;
    }
    let key = cache_key(path, mtime_ns, size, bucket);
    if std::fs::create_dir_all(&info.dir).is_err() {
        return 0;
    }
    let (jpg, marker) = entry_paths(&info.dir, &key);
    let tmp = info.dir.join(format!("{key}.jpg.tmp"));
    if std::fs::write(&tmp, jpeg).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return 0;
    }
    if std::fs::rename(&tmp, &jpg).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return 0;
    }
    let _ = std::fs::write(&marker, b"ok");
    evict_to_cap(&info.dir, info.cap_bytes)
}

/// Remove entries (oldest access/mtime first) until the folder is under cap.
/// Also removes stale `.tmp` files and orphan markers from crashed writes.
fn evict_to_cap(dir: &Path, cap: u64) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut entries: Vec<(SystemTime, u64, PathBuf, Option<PathBuf>)> = Vec::new();
    let mut used = 0u64;
    let mut orphans: Vec<PathBuf> = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Ok(meta) = e.metadata() else { continue };
        let modified = meta.modified().unwrap_or(UNIX_EPOCH);
        if name.ends_with(".tmp") {
            // Incomplete write from an older process.
            if modified.elapsed().unwrap_or_default() > Duration::from_secs(30) {
                orphans.push(p);
            }
            continue;
        }
        if let Some(stem) = name.strip_suffix(".jpg") {
            used = used.saturating_add(meta.len());
            let marker = dir.join(format!("{stem}.complete"));
            let marker_time = std::fs::metadata(&marker)
                .and_then(|m| m.modified())
                .unwrap_or(modified);
            entries.push((marker_time, meta.len(), p.clone(), Some(marker)));
        } else if let Some(stem) = name.strip_suffix(".complete") {
            let jpg = dir.join(format!("{stem}.jpg"));
            if !jpg.is_file() {
                orphans.push(p);
            }
        }
    }
    for p in orphans {
        let _ = std::fs::remove_file(p);
    }
    if used <= cap {
        return 0;
    }
    entries.sort_by_key(|e| e.0);
    let mut freed = 0u64;
    for (_, len, jpg, marker) in entries {
        if used <= cap {
            break;
        }
        let _ = std::fs::remove_file(&jpg);
        if let Some(m) = marker {
            let _ = std::fs::remove_file(m);
        }
        // Remove a sidecar marker file as well if present.
        used = used.saturating_sub(len);
        freed = freed.saturating_add(len);
    }
    freed
}

/// Startup/exit cleanup: remove incomplete `.tmp` files and orphan markers;
/// enforce the cap. Returns freed bytes.
pub fn cleanup() -> u64 {
    let Some(info) = ROOT.get() else {
        return 0;
    };
    evict_to_cap(&info.dir, info.cap_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_edges_are_bounded() {
        assert_eq!(bucket_edge(0), None);
        assert_eq!(bucket_edge(160), Some(320));
        assert_eq!(bucket_edge(640), Some(640));
        assert_eq!(bucket_edge(1000), Some(1280));
        assert_eq!(bucket_edge(1280), Some(1280));
        assert_eq!(bucket_edge(1281), None);
    }

    #[test]
    fn cap_follows_budget_with_floor_and_ceiling() {
        assert_eq!(cap_for_budget(0), MIN_DISK_FRAME_CAP_BYTES);
        assert_eq!(cap_for_budget(1024 * 1024), MIN_DISK_FRAME_CAP_BYTES);
        assert_eq!(cap_for_budget(1536 * 1024 * 1024), 1536 * 1024 * 1024);
        assert_eq!(cap_for_budget(usize::MAX), MAX_DISK_FRAME_CAP_BYTES);
    }

    #[test]
    fn key_changes_with_stamp_and_edge() {
        let p = Path::new("/tmp/a.png");
        let a = cache_key(p, 1, 100, 640);
        assert_eq!(a, cache_key(p, 1, 100, 640));
        assert_ne!(a, cache_key(p, 2, 100, 640));
        assert_ne!(a, cache_key(p, 1, 101, 640));
        assert_ne!(a, cache_key(p, 1, 100, 1280));
    }
}
