// Render Night - Media pipeline engine: config, worker pool, caches, proxy and
// video proxy helpers shared by the GUI and CLI (overhaul Track A).
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod cache;
pub mod clock;
pub mod pool;
pub mod proxy;
pub mod video;

/// Config lives in `rn_core::config`; re-export it here for media callers.
pub use crate::config;
pub use crate::config::{
    clamp_ram_budget_gb, default_worker_threads, resolve_worker_threads, splitter_spec,
    system_ram_gb, AppConfig, SplitterSpec, SplitterValue, ViewerProxy, SPLITTERS,
};
pub use cache::{
    DiskVideoCache, GradedKey, GradedPreviewCache, SourceKey, SourceProxyCache, ThumbKey,
    ThumbnailLru, DEFAULT_DISK_VIDEO_CAP_BYTES, THUMBNAIL_LRU_CAP,
};
pub use clock::{MonotonicClock, Tick};
pub use pool::{CancelToken, Channel, Generations, Lane, MediaPool, PoolHandle};
pub use proxy::{
    fit_scale, resolve_preview_max_edge, resolve_proxy_max_edge, MAX_INTERACTIVE_EDGE,
};
pub use video::{probe_frame_count, proxy_args, video_proxy_cache_key, VideoProxyTask};
