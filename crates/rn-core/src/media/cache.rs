// Render Night - bounded RAM caches and disk video cache (overhaul contract 5).
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Maximum number of thumbnails kept in the filmstrip LRU.
pub const THUMBNAIL_LRU_CAP: usize = 512;
/// Default hard cap for the disk video proxy cache (2 GB).
pub const DEFAULT_DISK_VIDEO_CAP_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Key for the raw decoded/downscaled source proxy cache:
/// `(source_id, frame, scale)`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SourceKey {
    pub source_id: String,
    pub frame: i32,
    /// Target max edge in px (rounded); 0 means full source.
    pub scale: u32,
}

impl SourceKey {
    pub fn new(source_id: impl Into<String>, frame: i32, scale: u32) -> Self {
        Self {
            source_id: source_id.into(),
            frame,
            scale,
        }
    }
}

/// Key for the graded preview cache:
/// `(source_id, frame, scale, grade_revision)`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GradedKey {
    pub source_id: String,
    pub frame: i32,
    pub scale: u32,
    pub grade_revision: u64,
}

impl GradedKey {
    pub fn new(source_id: impl Into<String>, frame: i32, scale: u32, grade_revision: u64) -> Self {
        Self {
            source_id: source_id.into(),
            frame,
            scale,
            grade_revision,
        }
    }
}

/// Key for the thumbnail LRU: `(frame_index, thumb_size, grade_mode_revision)`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ThumbKey {
    pub frame_index: usize,
    pub thumb_size: u32,
    pub grade_mode_revision: u64,
}

impl ThumbKey {
    pub fn new(frame_index: usize, thumb_size: u32, grade_mode_revision: u64) -> Self {
        Self {
            frame_index,
            thumb_size,
            grade_mode_revision,
        }
    }
}

/// Byte-bounded LRU map with a monotonically increasing use tick.
#[derive(Debug)]
struct ByteLru<K: Eq + std::hash::Hash + Clone> {
    entries: HashMap<K, (Arc<Vec<u8>>, u64)>,
    order: VecDeque<(K, u64)>,
    bytes: usize,
    budget_bytes: usize,
    clock: u64,
}

impl<K: Eq + std::hash::Hash + Clone> ByteLru<K> {
    fn new(budget_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
            budget_bytes: budget_bytes.max(1024),
            clock: 0,
        }
    }

    fn get(&mut self, key: &K) -> Option<Arc<Vec<u8>>> {
        let value = self.entries.get(key).map(|(v, _)| Arc::clone(v))?;
        self.clock += 1;
        let tick = self.clock;
        if let Some((_, t)) = self.entries.get_mut(key) {
            *t = tick;
        }
        self.order.push_back((key.clone(), tick));
        Some(value)
    }

    fn insert(&mut self, key: K, value: Arc<Vec<u8>>) {
        let size = value.len();
        if size > self.budget_bytes {
            return; // never evict everything for one oversized item
        }
        if let Some((old, _)) = self.entries.remove(&key) {
            self.bytes = self.bytes.saturating_sub(old.len());
        }
        self.clock += 1;
        let tick = self.clock;
        self.entries.insert(key.clone(), (value, tick));
        self.order.push_back((key, tick));
        self.bytes += size;
        self.evict();
    }

    fn evict(&mut self) {
        while self.bytes > self.budget_bytes {
            let Some((key, tick)) = self.order.pop_front() else {
                break;
            };
            let remove = match self.entries.get(&key) {
                Some((_, current)) if *current == tick => true,
                Some(_) => false, // stale order record
                None => false,
            };
            if remove {
                if let Some((old, _)) = self.entries.remove(&key) {
                    self.bytes = self.bytes.saturating_sub(old.len());
                }
            }
        }
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.bytes = 0;
    }
}

/// Source proxy cache: raw decoded/downscaled frame bytes. Never cleared by
/// grade edits. Bounded by the RAM cache budget.
#[derive(Debug)]
pub struct SourceProxyCache {
    lru: ByteLru<SourceKey>,
    pub hits: u64,
    pub misses: u64,
}

impl SourceProxyCache {
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            lru: ByteLru::new(budget_bytes),
            hits: 0,
            misses: 0,
        }
    }

    pub fn get(&mut self, key: &SourceKey) -> Option<Arc<Vec<u8>>> {
        match self.lru.get(key) {
            Some(v) => {
                self.hits += 1;
                Some(v)
            }
            None => {
                self.misses += 1;
                None
            }
        }
    }

    pub fn insert(&mut self, key: SourceKey, bytes: Arc<Vec<u8>>) {
        self.lru.insert(key, bytes);
    }

    pub fn set_budget_bytes(&mut self, budget_bytes: usize) {
        self.lru.budget_bytes = budget_bytes.max(1024);
        self.lru.evict();
    }

    pub fn budget_bytes(&self) -> usize {
        self.lru.budget_bytes
    }

    pub fn bytes(&self) -> usize {
        self.lru.bytes
    }

    pub fn len(&self) -> usize {
        self.lru.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lru.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.lru.clear();
    }

    /// Snapshot of the keys currently held (for owner-side cleanup).
    pub fn keys(&self) -> Vec<SourceKey> {
        self.lru.entries.keys().cloned().collect()
    }
}

/// Graded preview cache keyed by `(source_id, frame, scale, grade_revision)`.
/// On a drag only the active frame entry is replaced; a new revision never
/// removes other revisions implicitly (the owner evicts or clears).
#[derive(Debug)]
pub struct GradedPreviewCache {
    lru: ByteLru<GradedKey>,
    pub hits: u64,
    pub misses: u64,
}

impl GradedPreviewCache {
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            lru: ByteLru::new(budget_bytes),
            hits: 0,
            misses: 0,
        }
    }

    pub fn get(&mut self, key: &GradedKey) -> Option<Arc<Vec<u8>>> {
        match self.lru.get(key) {
            Some(v) => {
                self.hits += 1;
                Some(v)
            }
            None => {
                self.misses += 1;
                None
            }
        }
    }

    pub fn insert(&mut self, key: GradedKey, bytes: Arc<Vec<u8>>) {
        self.lru.insert(key, bytes);
    }

    /// Drop every entry of one source (e.g. sequence closed).
    pub fn remove_source(&mut self, source_id: &str) {
        self.lru.entries.retain(|k, _| k.source_id != source_id);
        self.lru.bytes = self.lru.entries.values().map(|(v, _)| v.len()).sum();
        self.lru.order.retain(|(k, _)| k.source_id != source_id);
    }

    pub fn set_budget_bytes(&mut self, budget_bytes: usize) {
        self.lru.budget_bytes = budget_bytes.max(1024);
        self.lru.evict();
    }

    pub fn bytes(&self) -> usize {
        self.lru.bytes
    }

    pub fn len(&self) -> usize {
        self.lru.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lru.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.lru.clear();
    }
}

/// Bounded thumbnail LRU keyed `(frame_index, thumb_size, grade_mode_revision)`.
#[derive(Debug)]
pub struct ThumbnailLru {
    map: HashMap<ThumbKey, (Arc<Vec<u8>>, u64)>,
    order: VecDeque<(ThumbKey, u64)>,
    clock: u64,
    cap: usize,
    bytes: usize,
}

impl ThumbnailLru {
    pub fn new(cap: usize) -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            clock: 0,
            cap: cap.max(1),
            bytes: 0,
        }
    }

    pub fn get(&mut self, key: &ThumbKey) -> Option<Arc<Vec<u8>>> {
        let v = self.map.get(key).map(|(v, _)| Arc::clone(v))?;
        self.clock += 1;
        let tick = self.clock;
        if let Some((_, t)) = self.map.get_mut(key) {
            *t = tick;
        }
        self.order.push_back((key.clone(), tick));
        Some(v)
    }

    pub fn insert(&mut self, key: ThumbKey, bytes: Arc<Vec<u8>>) {
        if let Some((old, _)) = self.map.remove(&key) {
            self.bytes = self.bytes.saturating_sub(old.len());
        }
        self.clock += 1;
        let tick = self.clock;
        self.bytes += bytes.len();
        self.map.insert(key.clone(), (bytes, tick));
        self.order.push_back((key, tick));
        while self.map.len() > self.cap {
            let Some((k, t)) = self.order.pop_front() else {
                break;
            };
            if self.map.get(&k).map(|(_, cur)| *cur) == Some(t) {
                if let Some((old, _)) = self.map.remove(&k) {
                    self.bytes = self.bytes.saturating_sub(old.len());
                }
            }
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn set_cap(&mut self, cap: usize) {
        self.cap = cap.max(1);
        while self.map.len() > self.cap {
            let Some((k, t)) = self.order.pop_front() else {
                break;
            };
            if self.map.get(&k).map(|(_, cur)| *cur) == Some(t) {
                if let Some((old, _)) = self.map.remove(&k) {
                    self.bytes = self.bytes.saturating_sub(old.len());
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
        self.bytes = 0;
    }
}

/// Split a total RAM budget between the caches: 60% source proxy, 30% graded
/// preview, 10% thumbnails. Always returns at least the minimums.
pub fn split_ram_budget(total_bytes: usize) -> (usize, usize, usize) {
    let total = total_bytes.max(4 * 1024 * 1024);
    (total * 60 / 100, total * 30 / 100, total * 10 / 100)
}

/// Disk cache for video proxy frames under `<app data>/viewer/`.
/// Hard capped (default 2 GB), LRU eviction by last use, stale temp folders
/// cleaned on startup and exit.
#[derive(Clone, Debug)]
pub struct DiskVideoCache {
    root: PathBuf,
    cap_bytes: u64,
    stale_age: Duration,
}

impl DiskVideoCache {
    pub fn new(root: impl Into<PathBuf>, cap_bytes: u64) -> Self {
        Self {
            root: root.into(),
            cap_bytes: cap_bytes.max(16 * 1024 * 1024),
            stale_age: Duration::from_secs(24 * 60 * 60),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn cap_bytes(&self) -> u64 {
        self.cap_bytes
    }

    pub fn set_stale_age(mut self, age: Duration) -> Self {
        self.stale_age = age;
        self
    }

    /// Folder for one video's proxy frames.
    pub fn entry_dir(&self, cache_key: &str) -> PathBuf {
        self.root.join(format!("proxy-{cache_key}"))
    }

    /// Marker file written when a proxy extraction completed.
    pub fn complete_marker(dir: &Path) -> PathBuf {
        dir.join(".complete")
    }

    pub fn is_complete(&self, cache_key: &str) -> bool {
        Self::complete_marker(&self.entry_dir(cache_key)).is_file()
    }

    pub fn mark_complete(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::write(Self::complete_marker(dir), b"ok")
    }

    /// Remove incomplete or old proxy folders, then evict the least recently
    /// used complete folders until the cache is under its cap.
    pub fn cleanup(&self, keep: Option<&str>) {
        let Ok(rd) = std::fs::read_dir(&self.root) else {
            return;
        };
        let now = SystemTime::now();
        let mut entries: Vec<(PathBuf, u64, SystemTime, bool)> = Vec::new();
        for e in rd.flatten() {
            let path = e.path();
            // The viewer root also holds the preview frame cache; only proxy
            // folders are ours to delete.
            if !path.is_dir() || !is_proxy_entry(&path) {
                continue;
            }
            let complete = Self::complete_marker(&path).is_file();
            let Ok(meta) = e.metadata() else { continue };
            let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            let size = dir_size(&path);
            let old = now
                .duration_since(mtime)
                .map(|d| d > self.stale_age)
                .unwrap_or(false);
            if !complete || old {
                let _ = std::fs::remove_dir_all(&path);
            } else {
                entries.push((path, size, mtime, complete));
            }
        }
        entries.sort_by_key(|(_, _, mtime, _)| *mtime);
        let mut total: u64 = entries.iter().map(|(_, s, _, _)| *s).sum();
        for (path, size, _, _) in entries {
            if total <= self.cap_bytes {
                break;
            }
            let keep_name = keep.map(|k| format!("proxy-{k}"));
            if keep_name.as_deref() == path.file_name().and_then(|n| n.to_str()) {
                continue;
            }
            if std::fs::remove_dir_all(&path).is_ok() {
                total = total.saturating_sub(size);
            }
        }
    }

    /// Total bytes currently used by proxy folders under the cache root.
    /// Other folders that share the viewer root (the preview frame cache) are
    /// not counted against the video cap.
    pub fn used_bytes(&self) -> u64 {
        let Ok(rd) = std::fs::read_dir(&self.root) else {
            return 0;
        };
        rd.flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && is_proxy_entry(p))
            .map(|p| dir_size(&p))
            .sum()
    }
}

/// True for one video proxy entry folder (`proxy-<key>`) under the viewer
/// root. The preview frame cache (`frame-cache/`) lives next to these and must
/// never be treated as an incomplete proxy.
fn is_proxy_entry(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("proxy-"))
}

fn dir_size(path: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for e in rd.flatten() {
        let p = e.path();
        match e.metadata() {
            Ok(m) if m.is_dir() => total += dir_size(&p),
            Ok(m) => total += m.len(),
            Err(_) => {}
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_cache_is_bounded_and_never_touched_by_grades() {
        let mut cache = SourceProxyCache::new(3000);
        for i in 0..10 {
            cache.insert(SourceKey::new("seq", i, 640), Arc::new(vec![0u8; 1000]));
        }
        assert!(cache.bytes() <= 3000);
        assert_eq!(cache.len(), 3);
        // Latest entries survive.
        assert!(cache.get(&SourceKey::new("seq", 9, 640)).is_some());
        assert_eq!(cache.hits, 1);
        // Setting a budget shrinks immediately.
        cache.set_budget_bytes(1000);
        assert!(cache.bytes() <= 1000);
    }

    #[test]
    fn graded_cache_key_includes_revision() {
        let mut cache = GradedPreviewCache::new(100_000);
        cache.insert(GradedKey::new("seq", 3, 640, 1), Arc::new(vec![1u8; 500]));
        assert!(cache.get(&GradedKey::new("seq", 3, 640, 1)).is_some());
        assert!(cache.get(&GradedKey::new("seq", 3, 640, 2)).is_none());
        cache.insert(GradedKey::new("other", 3, 640, 1), Arc::new(vec![1u8; 500]));
        cache.remove_source("seq");
        assert_eq!(cache.len(), 1);
        assert!(cache.get(&GradedKey::new("other", 3, 640, 1)).is_some());
    }

    #[test]
    fn thumbnail_lru_caps_count() {
        let mut lru = ThumbnailLru::new(4);
        for i in 0..10 {
            lru.insert(ThumbKey::new(i, 160, 1), Arc::new(vec![0u8; 16]));
        }
        assert_eq!(lru.len(), 4);
        assert!(lru.get(&ThumbKey::new(9, 160, 1)).is_some());
        assert!(lru.get(&ThumbKey::new(0, 160, 1)).is_none());
        assert_eq!(lru.len(), 4);
        assert_eq!(lru.bytes(), 64);
    }

    #[test]
    fn split_budget_never_exceeds_total() {
        let total = 1024 * 1024 * 1024;
        let (a, b, c) = split_ram_budget(total);
        assert!(a + b + c <= total);
        assert!(a > b && b > c && c > 0);
    }

    #[test]
    fn disk_cache_evicts_lru_and_removes_incomplete() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = DiskVideoCache::new(tmp.path(), 16 * 1024 * 1024); // min clamp 16 MB
        let small = DiskVideoCache {
            cap_bytes: 1500,
            ..cache.clone()
        };
        let _ = &cache;
        let d1 = small.entry_dir("one");
        let d2 = small.entry_dir("two");
        let d3 = small.entry_dir("three");
        for d in [&d1, &d2, &d3] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("frame_000001.png"), vec![0u8; 1000]).unwrap();
        }
        // Leave "three" incomplete: cleanup removes it.
        small.mark_complete(&d1).unwrap();
        small.mark_complete(&d2).unwrap();
        // Age d1 so d2 is newer and d1 is evicted when over cap.
        let old = SystemTime::now() - Duration::from_secs(600);
        let f = std::fs::File::options()
            .write(true)
            .open(DiskVideoCache::complete_marker(&d1))
            .unwrap();
        f.set_modified(old).unwrap();
        drop(f);
        small.cleanup(Some("two"));
        assert!(!d3.exists(), "incomplete extraction is removed");
        assert!(d2.exists(), "kept entry survives");
        assert!(!d1.exists(), "LRU entry evicted over cap");
        assert!(small.used_bytes() <= 1500);
    }

    #[test]
    fn video_cleanup_leaves_the_sibling_frame_cache_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = DiskVideoCache::new(tmp.path(), 16 * 1024 * 1024);
        // The preview frame cache shares the viewer root and has no proxy
        // marker, so a naive cleanup would delete it as "incomplete".
        let frame_cache = tmp.path().join("frame-cache");
        std::fs::create_dir_all(&frame_cache).unwrap();
        std::fs::write(frame_cache.join("entry.jpg"), vec![0u8; 4096]).unwrap();
        std::fs::write(frame_cache.join("entry.complete"), b"ok").unwrap();

        let proxy = cache.entry_dir("kept");
        std::fs::create_dir_all(&proxy).unwrap();
        std::fs::write(proxy.join("frame_000001.jpg"), vec![0u8; 2048]).unwrap();
        cache.mark_complete(&proxy).unwrap();

        cache.cleanup(None);

        assert!(frame_cache.join("entry.jpg").is_file());
        assert!(proxy.join("frame_000001.jpg").is_file());
        // The complete marker (2 bytes) is inside the proxy folder; the 4 KiB
        // frame cache entry is outside it and must not be counted.
        assert_eq!(cache.used_bytes(), 2050, "only proxy bytes count");
    }
}
