//! Auto device benchmark cache (per frame resolution).
//!
//! On `DevicePreference::Auto`, the first render at a new pixel size times one
//! warm-up and one timed render on the GPU and one timed render on the CPU,
//! picks the faster device, and caches the decision for that `(width, height)`.
//! Later frames at the same size use the cached device without benchmarking
//! again. `set_gpu_enabled(false)`, `shutdown_gpu()` and
//! [`clear_device_cache`] clear the cache.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock};

use serde::{Deserialize, Serialize};

use crate::DeviceUsed;

/// Result of the Auto benchmark for one pixel size.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeviceDecision {
    /// Device chosen by the benchmark.
    pub device: DeviceUsed,
    /// Timed CPU render, milliseconds.
    pub cpu_ms: f64,
    /// Timed (warmed) GPU render, milliseconds; `None` when the GPU was not available.
    pub gpu_ms: Option<f64>,
    /// Why the CPU was used instead of the GPU (disabled, no adapter, or GPU error).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl DeviceDecision {
    pub fn is_gpu(&self) -> bool {
        self.device == DeviceUsed::Gpu
    }
}

type Cache = Mutex<HashMap<(usize, usize), DeviceDecision>>;

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Serializes benchmark misses so two threads do not time the same size at once.
pub(crate) fn bench_lock() -> MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn lookup(width: usize, height: usize) -> Option<DeviceDecision> {
    cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&(width, height))
        .cloned()
}

pub(crate) fn store(width: usize, height: usize, decision: DeviceDecision) {
    cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert((width, height), decision);
}

/// Cached Auto decision for a pixel size, when one has been made.
pub fn device_decision(width: usize, height: usize) -> Option<DeviceDecision> {
    lookup(width, height)
}

/// All cached Auto decisions (sorted by width, height).
pub fn device_decisions() -> Vec<((usize, usize), DeviceDecision)> {
    let guard = cache().lock().unwrap_or_else(|e| e.into_inner());
    let mut out: Vec<_> = guard.iter().map(|(k, v)| (*k, v.clone())).collect();
    out.sort_by_key(|(k, _)| *k);
    out
}

/// Forget all cached Auto decisions.
pub fn clear_device_cache() {
    cache().lock().unwrap_or_else(|e| e.into_inner()).clear();
}
