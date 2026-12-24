// Render Night - persisted user config (viewer proxy, worker/RAM budget,
// splitters). SPDX-License-Identifier: GPL-3.0-or-later
//
// Every field is `#[serde(default)]` so older config files keep loading after
// new fields are added. Public names match the shared overhaul contract and
// Agent 2's viewer code (`ViewerProxy`, `SplitterDef`, `SPLITTERS`,
// `splitter_def`, `clamp_splitter`, `AppConfig`).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Viewer proxy resolution mode (overhaul contract).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ViewerProxy {
    /// Fit the viewport, capped at 1280 px wide while playing or scrubbing.
    #[default]
    Auto,
    /// Full decode at source resolution.
    Full,
    /// Half scale (0.5).
    Half,
    /// Quarter scale (0.25).
    Quarter,
}

impl ViewerProxy {
    pub const ALL: [ViewerProxy; 4] = [
        ViewerProxy::Auto,
        ViewerProxy::Full,
        ViewerProxy::Half,
        ViewerProxy::Quarter,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ViewerProxy::Auto => "Auto",
            ViewerProxy::Full => "Full",
            ViewerProxy::Half => "Half",
            ViewerProxy::Quarter => "Quarter",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            ViewerProxy::Auto => "auto",
            ViewerProxy::Full => "full",
            ViewerProxy::Half => "half",
            ViewerProxy::Quarter => "quarter",
        }
    }

    /// Parse a key; unknown values fall back to `Auto`.
    pub fn from_key(key: &str) -> ViewerProxy {
        match key.trim().to_ascii_lowercase().as_str() {
            "full" => ViewerProxy::Full,
            "half" => ViewerProxy::Half,
            "quarter" => ViewerProxy::Quarter,
            _ => ViewerProxy::Auto,
        }
    }

    /// Fixed source scale for `Half` / `Quarter` / `Full`; `None` for `Auto`.
    pub fn source_scale(self) -> Option<f32> {
        match self {
            ViewerProxy::Auto => None,
            ViewerProxy::Full => Some(1.0),
            ViewerProxy::Half => Some(0.5),
            ViewerProxy::Quarter => Some(0.25),
        }
    }
}

/// One resizable divider: default, min and max size in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitterDef {
    pub key: &'static str,
    pub default: f32,
    pub min: f32,
    pub max: f32,
}

/// Shared splitter table (short contract keys, as used by the viewer and
/// splitter UI). `monitor_dock_h` also clamps to 60% of the window height at
/// use time (see [`clamp_splitter`]).
pub const SPLITTERS: &[SplitterDef] = &[
    SplitterDef {
        key: "monitor_dock_h",
        default: 240.0,
        min: 140.0,
        max: 2400.0,
    },
    SplitterDef {
        key: "job_drawer_w",
        default: 380.0,
        min: 320.0,
        max: 560.0,
    },
    SplitterDef {
        key: "viewer_presets_w",
        default: 240.0,
        min: 160.0,
        max: 360.0,
    },
    SplitterDef {
        key: "viewer_edit_w",
        default: 356.0,
        min: 280.0,
        max: 520.0,
    },
    SplitterDef {
        key: "viewer_histogram_h",
        default: 150.0,
        min: 64.0,
        max: 200.0,
    },
    SplitterDef {
        key: "viewer_filmstrip_h",
        default: 100.0,
        min: 64.0,
        max: 220.0,
    },
    SplitterDef {
        key: "preview_metrics_h",
        default: 140.0,
        min: 80.0,
        max: 300.0,
    },
];

pub fn splitter_def(key: &str) -> Option<&'static SplitterDef> {
    SPLITTERS.iter().find(|s| s.key == key)
}

/// Normalize the long config field name (`splitter_job_drawer_w`) to the short
/// contract key (`job_drawer_w`).
pub fn normalize_splitter_key(key: &str) -> &str {
    key.strip_prefix("splitter_").unwrap_or(key)
}

/// Clamp a splitter size for the current window height.
pub fn clamp_splitter(key: &str, value: f32, window_h: f32) -> f32 {
    let key = normalize_splitter_key(key);
    let Some(def) = splitter_def(key) else {
        return value.max(0.0);
    };
    if !value.is_finite() {
        return def.default;
    }
    let max = if key == "monitor_dock_h" {
        (window_h * 0.6).max(def.min).min(def.max)
    } else {
        def.max
    };
    value.clamp(def.min, max)
}

/// Description of one splitter with its config field name (long contract
/// name) plus default/min/max bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitterSpec {
    pub key: &'static str,
    pub default_px: f32,
    pub min_px: f32,
    pub max_px: f32,
    pub max_is_height_fraction: bool,
}

/// Long-name splitter table (one entry per `AppConfig` field).
pub const SPLITTER_SPECS: &[SplitterSpec] = &[
    SplitterSpec {
        key: "splitter_monitor_dock_h",
        default_px: 240.0,
        min_px: 140.0,
        max_px: 2400.0,
        max_is_height_fraction: true,
    },
    SplitterSpec {
        key: "splitter_job_drawer_w",
        default_px: 380.0,
        min_px: 320.0,
        max_px: 560.0,
        max_is_height_fraction: false,
    },
    SplitterSpec {
        key: "splitter_viewer_presets_w",
        default_px: 240.0,
        min_px: 160.0,
        max_px: 360.0,
        max_is_height_fraction: false,
    },
    SplitterSpec {
        key: "splitter_viewer_edit_w",
        default_px: 356.0,
        min_px: 280.0,
        max_px: 520.0,
        max_is_height_fraction: false,
    },
    SplitterSpec {
        key: "splitter_viewer_histogram_h",
        default_px: 150.0,
        min_px: 64.0,
        max_px: 200.0,
        max_is_height_fraction: false,
    },
    SplitterSpec {
        key: "splitter_viewer_filmstrip_h",
        default_px: 100.0,
        min_px: 64.0,
        max_px: 220.0,
        max_is_height_fraction: false,
    },
    SplitterSpec {
        key: "splitter_preview_metrics_h",
        default_px: 140.0,
        min_px: 80.0,
        max_px: 300.0,
        max_is_height_fraction: false,
    },
];

/// Look up a spec by its long config key.
pub fn splitter_spec(key: &str) -> Option<&'static SplitterSpec> {
    let long = if key.starts_with("splitter_") {
        key.to_string()
    } else {
        format!("splitter_{key}")
    };
    SPLITTER_SPECS.iter().find(|s| s.key == long)
}

/// One splitter value (key + logical px).
#[derive(Clone, Debug, PartialEq)]
pub struct SplitterValue {
    pub key: &'static str,
    pub px: f32,
}

/// Number of physical RAM in GB (1 decimal), fallback 8 GB.
pub fn system_ram_gb() -> f32 {
    #[cfg(unix)]
    {
        unsafe {
            let pages = libc::sysconf(libc::_SC_PHYS_PAGES);
            let page_size = libc::sysconf(libc::_SC_PAGESIZE);
            if pages > 0 && page_size > 0 {
                let bytes = (pages as u64).saturating_mul(page_size as u64);
                return (bytes as f64 / (1024.0 * 1024.0 * 1024.0)) as f32;
            }
        }
    }
    8.0
}

/// Default worker count: `max(1, min(cores - 2, 4))`. Never saturates all cores.
pub fn default_worker_threads() -> u32 {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    default_worker_threads_for_cores(cores)
}

fn default_worker_threads_for_cores(cores: usize) -> u32 {
    (cores.saturating_sub(2)).clamp(1, 4) as u32
}

/// Upper bound for the RAM frame cache budget: 4 GB, or half of system RAM.
pub fn max_ram_budget_gb() -> f32 {
    (system_ram_gb() / 2.0).clamp(0.25, 4.0)
}

/// Clamp a requested RAM cache budget in GB into `0.25 ..= min(4, ram/2)`.
pub fn clamp_ram_budget_gb(requested: f32) -> f32 {
    if !requested.is_finite() {
        return 1.5;
    }
    requested.clamp(0.25, max_ram_budget_gb())
}

/// Resolve `worker_threads` (0 = auto) into a concrete worker count, 1..=16.
pub fn resolve_worker_threads(requested: u32) -> u32 {
    if requested == 0 {
        default_worker_threads()
    } else {
        requested.clamp(1, 16)
    }
}

/// Persisted user config.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub viewer_default_proxy: ViewerProxy,
    /// 0 = auto: `max(1, min(cores - 2, 4))`. Clamped 1..=16 when resolved.
    pub worker_threads: u32,
    pub ram_cache_budget_gb: f32,
    pub hint_dismissed: bool,
    pub splitter_monitor_dock_h: f32,
    pub splitter_job_drawer_w: f32,
    pub splitter_viewer_presets_w: f32,
    pub splitter_viewer_edit_w: f32,
    pub splitter_viewer_histogram_h: f32,
    pub splitter_viewer_filmstrip_h: f32,
    pub splitter_preview_metrics_h: f32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            viewer_default_proxy: ViewerProxy::Auto,
            worker_threads: 0,
            ram_cache_budget_gb: 1.5,
            hint_dismissed: false,
            splitter_monitor_dock_h: 240.0,
            splitter_job_drawer_w: 380.0,
            splitter_viewer_presets_w: 240.0,
            splitter_viewer_edit_w: 356.0,
            splitter_viewer_histogram_h: 150.0,
            splitter_viewer_filmstrip_h: 100.0,
            splitter_preview_metrics_h: 140.0,
        }
    }
}

impl AppConfig {
    pub fn config_path(dir: &Path) -> PathBuf {
        dir.join("config.json")
    }

    /// Load config; a missing or invalid file yields defaults (never fails).
    pub fn load(dir: &Path) -> Self {
        let path = Self::config_path(dir);
        let Ok(bytes) = std::fs::read(&path) else {
            return Self::default().clamped();
        };
        match serde_json::from_slice::<AppConfig>(&bytes) {
            Ok(cfg) => cfg.clamped(),
            Err(e) => {
                tracing::warn!("config: ignoring invalid {}: {e}", path.display());
                Self::default().clamped()
            }
        }
    }

    /// Save config (atomic write: temp file in the same folder then rename).
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let path = Self::config_path(dir);
        let tmp = path.with_extension("json.tmp");
        let body =
            serde_json::to_vec_pretty(&self.clone().clamped()).map_err(std::io::Error::other)?;
        std::fs::write(&tmp, body)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }

    /// Clamp every numeric field into its valid range.
    pub fn clamped(mut self) -> Self {
        self.worker_threads = self.worker_threads.min(16);
        self.ram_cache_budget_gb = clamp_ram_budget_gb(self.ram_cache_budget_gb);
        for def in SPLITTERS {
            let v = clamp_splitter(def.key, self.splitter(def.key), f32::INFINITY);
            self.set_splitter_raw(def.key, v);
        }
        self
    }

    /// Effective worker count (`worker_threads = 0` means auto).
    pub fn effective_worker_threads(&self) -> u32 {
        resolve_worker_threads(self.worker_threads)
    }

    /// RAM budget in bytes.
    pub fn ram_budget_bytes(&self) -> usize {
        (self.ram_cache_budget_gb as f64 * 1024.0 * 1024.0 * 1024.0).max(256.0 * 1024.0) as usize
    }

    /// Read a splitter size by its contract key (clamped to its static bounds).
    pub fn splitter(&self, key: &str) -> f32 {
        let value = self.splitter_raw(key);
        clamp_splitter(key, value, f32::INFINITY)
    }

    fn splitter_raw(&self, key: &str) -> f32 {
        match normalize_splitter_key(key) {
            "monitor_dock_h" => self.splitter_monitor_dock_h,
            "job_drawer_w" => self.splitter_job_drawer_w,
            "viewer_presets_w" => self.splitter_viewer_presets_w,
            "viewer_edit_w" => self.splitter_viewer_edit_w,
            "viewer_histogram_h" => self.splitter_viewer_histogram_h,
            "viewer_filmstrip_h" => self.splitter_viewer_filmstrip_h,
            "preview_metrics_h" => self.splitter_preview_metrics_h,
            _ => 0.0,
        }
    }

    fn set_splitter_raw(&mut self, key: &str, value: f32) {
        match normalize_splitter_key(key) {
            "monitor_dock_h" => self.splitter_monitor_dock_h = value,
            "job_drawer_w" => self.splitter_job_drawer_w = value,
            "viewer_presets_w" => self.splitter_viewer_presets_w = value,
            "viewer_edit_w" => self.splitter_viewer_edit_w = value,
            "viewer_histogram_h" => self.splitter_viewer_histogram_h = value,
            "viewer_filmstrip_h" => self.splitter_viewer_filmstrip_h = value,
            "preview_metrics_h" => self.splitter_preview_metrics_h = value,
            _ => {}
        }
    }

    /// Set a splitter size, clamped for the current window height.
    pub fn set_splitter(&mut self, key: &str, value: f32, window_h: f32) {
        let v = clamp_splitter(key, value, window_h);
        self.set_splitter_raw(key, v);
    }

    /// Restore one splitter to its default.
    pub fn reset_splitter(&mut self, key: &str) {
        if let Some(def) = splitter_def(normalize_splitter_key(key)) {
            self.set_splitter_raw(key, def.default);
        }
    }

    /// Clamp every splitter to its bounds for a window of `window_h` height.
    pub fn clamp_for_window(&mut self, window_h: f32) {
        for def in SPLITTERS {
            let v = clamp_splitter(def.key, self.splitter_raw(def.key), window_h);
            self.set_splitter_raw(def.key, v);
        }
    }

    /// Copy splitter sizes from another config (used when saving the live UI
    /// config over a snapshot built from the Settings fields).
    pub fn ui_splitters_from(&mut self, other: &AppConfig) {
        for def in SPLITTERS {
            self.set_splitter_raw(def.key, other.splitter_raw(def.key));
        }
    }

    /// All splitters as (long config key, px) pairs in table order.
    pub fn splitters(&self) -> Vec<SplitterValue> {
        SPLITTER_SPECS
            .iter()
            .map(|s| SplitterValue {
                key: s.key,
                px: self.splitter(s.key),
            })
            .collect()
    }

    /// Clamp every splitter to the current window size (long names, kept for
    /// code that uses the contract field names).
    pub fn clamp_splitters_for_window(&mut self, window_w: f32, window_h: f32) {
        self.clamp_for_window(window_h);
        for spec in SPLITTER_SPECS {
            if spec.key.ends_with("_w") {
                let min = spec.min_px;
                let current = self.splitter(spec.key);
                let max_by_window = (window_w - 320.0).max(min);
                if current > max_by_window {
                    self.set_splitter_raw(spec.key, max_by_window);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitter_defaults_and_bounds_match_contract() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.splitter("monitor_dock_h"), 240.0);
        assert_eq!(cfg.splitter("job_drawer_w"), 380.0);
        assert_eq!(cfg.splitter("viewer_presets_w"), 240.0);
        assert_eq!(cfg.splitter("viewer_edit_w"), 356.0);
        assert_eq!(cfg.splitter("viewer_histogram_h"), 150.0);
        assert_eq!(cfg.splitter("viewer_filmstrip_h"), 100.0);
        assert_eq!(cfg.splitter("preview_metrics_h"), 140.0);
        assert_eq!(clamp_splitter("viewer_presets_w", 10.0, 800.0), 160.0);
        assert_eq!(clamp_splitter("viewer_presets_w", 999.0, 800.0), 360.0);
        assert_eq!(clamp_splitter("job_drawer_w", 999.0, 800.0), 560.0);
        assert!((clamp_splitter("monitor_dock_h", 999.0, 800.0) - 480.0).abs() < 0.01);
        assert_eq!(SPLITTERS.len(), 7);
        assert_eq!(SPLITTER_SPECS.len(), 7);
    }

    #[test]
    fn long_and_short_splitter_names_both_work() {
        let mut cfg = AppConfig::default();
        cfg.set_splitter("splitter_job_drawer_w", 420.0, 800.0);
        assert_eq!(cfg.splitter_job_drawer_w, 420.0);
        assert_eq!(cfg.splitter("job_drawer_w"), 420.0);
        cfg.set_splitter("viewer_edit_w", 9999.0, 800.0);
        assert_eq!(cfg.splitter("splitter_viewer_edit_w"), 520.0);
        cfg.reset_splitter("viewer_edit_w");
        assert_eq!(cfg.splitter("viewer_edit_w"), 356.0);
    }

    #[test]
    fn config_round_trips_and_old_files_load() {
        let dir = std::env::temp_dir().join(format!("rn-config-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut cfg = AppConfig::default();
        cfg.set_splitter("viewer_edit_w", 420.0, 800.0);
        cfg.viewer_default_proxy = ViewerProxy::Half;
        cfg.save(&dir).unwrap();
        let loaded = AppConfig::load(&dir);
        assert_eq!(loaded.splitter("viewer_edit_w"), 420.0);
        assert_eq!(loaded.viewer_default_proxy, ViewerProxy::Half);
        // Old config with only one field still loads with defaults for the rest.
        std::fs::write(
            AppConfig::config_path(&dir),
            b"{\"viewer_default_proxy\":\"quarter\"}",
        )
        .unwrap();
        let loaded = AppConfig::load(&dir);
        assert_eq!(loaded.viewer_default_proxy, ViewerProxy::Quarter);
        assert_eq!(loaded.worker_threads, 0);
        assert_eq!(loaded.ram_cache_budget_gb, 1.5);
        assert_eq!(loaded.splitter("viewer_edit_w"), 356.0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_config_file_falls_back_to_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(AppConfig::config_path(tmp.path()), b"not json").unwrap();
        assert_eq!(AppConfig::load(tmp.path()), AppConfig::default());
    }

    #[test]
    fn defaults_match_contract() {
        let c = AppConfig::default();
        assert_eq!(c.viewer_default_proxy, ViewerProxy::Auto);
        assert_eq!(c.worker_threads, 0);
        assert_eq!(c.ram_cache_budget_gb, 1.5);
        assert!(!c.hint_dismissed);
        assert_eq!(c.splitter_monitor_dock_h, 240.0);
        assert_eq!(c.splitter_job_drawer_w, 380.0);
        assert_eq!(c.splitter_viewer_edit_w, 356.0);
    }

    #[test]
    fn worker_default_leaves_headroom_and_is_bounded() {
        let d = default_worker_threads();
        assert!((1..=4).contains(&d));
        assert_eq!(resolve_worker_threads(0), d);
        assert_eq!(resolve_worker_threads(2), 2);
        assert_eq!(resolve_worker_threads(99), 16);
        assert_eq!(default_worker_threads_for_cores(4), 2);
        assert_eq!(default_worker_threads_for_cores(2), 1);
        assert_eq!(default_worker_threads_for_cores(8), 4);
        assert_eq!(default_worker_threads_for_cores(64), 4);
    }

    #[test]
    fn ram_budget_is_clamped_below_system_ram() {
        assert_eq!(clamp_ram_budget_gb(f32::NAN), 1.5);
        assert_eq!(clamp_ram_budget_gb(0.01), 0.25);
        assert!(clamp_ram_budget_gb(999.0) <= 4.0);
        assert!(clamp_ram_budget_gb(999.0) <= system_ram_gb() / 2.0 + 0.001);
    }

    #[test]
    fn proxy_labels_keys_and_scales() {
        for p in ViewerProxy::ALL {
            assert_eq!(ViewerProxy::from_key(p.key()), p);
            assert!(!p.label().is_empty());
        }
        assert_eq!(ViewerProxy::from_key("garbage"), ViewerProxy::Auto);
        assert_eq!(ViewerProxy::Half.source_scale(), Some(0.5));
        assert_eq!(ViewerProxy::Quarter.source_scale(), Some(0.25));
        assert_eq!(ViewerProxy::Full.source_scale(), Some(1.0));
        assert_eq!(ViewerProxy::Auto.source_scale(), None);
        assert_eq!(
            serde_json::from_str::<ViewerProxy>("\"quarter\"").unwrap(),
            ViewerProxy::Quarter
        );
    }
}
