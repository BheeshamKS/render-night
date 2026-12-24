// Render Night - persisted user config (viewer proxy, worker/RAM budget, splitters)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Persisted user configuration. Every field is `#[serde(default)]` so older
//! config files keep loading after new fields are added.

use serde::{Deserialize, Serialize};
use std::path::Path;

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

    pub fn from_key(key: &str) -> ViewerProxy {
        match key {
            "full" => ViewerProxy::Full,
            "half" => ViewerProxy::Half,
            "quarter" => ViewerProxy::Quarter,
            _ => ViewerProxy::Auto,
        }
    }
}

/// One resizable divider: default, min and max size in logical pixels.
#[derive(Clone, Copy, Debug)]
pub struct SplitterDef {
    pub key: &'static str,
    pub default: f32,
    pub min: f32,
    pub max: f32,
}

/// Shared splitter table. `monitor_dock_h` also clamps to 60% of the window
/// height at use time (see [`clamp_splitter`]).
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

/// Clamp a splitter size for the current window height.
pub fn clamp_splitter(key: &str, value: f32, window_h: f32) -> f32 {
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

/// Persisted user config.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub viewer_default_proxy: ViewerProxy,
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
    pub fn config_path(dir: &Path) -> std::path::PathBuf {
        dir.join("config.json")
    }

    pub fn load(dir: &Path) -> Self {
        std::fs::read(Self::config_path(dir))
            .ok()
            .and_then(|b| serde_json::from_slice::<AppConfig>(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        crate::persistence::atomic_file::write_atomic_json(Self::config_path(dir), self)
    }

    /// Read a splitter size by its contract key (clamped to its static bounds).
    pub fn splitter(&self, key: &str) -> f32 {
        let value = self.splitter_raw(key);
        clamp_splitter(key, value, f32::INFINITY)
    }

    fn splitter_raw(&self, key: &str) -> f32 {
        match key {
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
        match key {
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
        if let Some(def) = splitter_def(key) {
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
    }

    #[test]
    fn config_round_trips_and_old_files_load() {
        let dir = std::env::temp_dir().join(format!("rn-config-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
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
        let old = AppConfig::load(&dir);
        assert_eq!(old.viewer_default_proxy, ViewerProxy::Quarter);
        assert_eq!(old.splitter("job_drawer_w"), 380.0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
