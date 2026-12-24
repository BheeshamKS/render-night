// Render Night - Persistent User Settings (Settings page, History filters)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// One small JSON file under the app data folder holds every value the Settings
// page can change. It is written on each change and read on start. Old files
// still load: every field has a default.

use std::io::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::state::AppState;
use rn_core::schemas::queue_state::PostAction;

pub const CONFIG_FILE_NAME: &str = "settings.json";

/// The persisted copy of the Settings page values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UserConfig {
    pub default_samples: i64,
    pub default_resolution_pct: f64,
    pub compute_device_preference: String,
    pub crash_retry_policy: String,
    pub background_thread_limit: u32,
    pub memory_cache_budget_gb: u32,
    pub sound_volume: u32,
    pub sound_muted: bool,
    pub when_finished: PostAction,
    pub shutdown_countdown_duration: u32,
    pub preflight_mode: String,
    /// `auto`, `full`, `half` or `quarter`.
    pub viewer_default_proxy: String,
    /// The Queue first-run hint stays dismissed across restarts.
    pub hint_dismissed: bool,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            default_samples: 128,
            default_resolution_pct: 100.0,
            compute_device_preference: "gpu_optix".to_string(),
            crash_retry_policy: "retry_cpu".to_string(),
            background_thread_limit: 4,
            memory_cache_budget_gb: 4,
            sound_volume: 80,
            sound_muted: false,
            when_finished: PostAction::None,
            shutdown_countdown_duration: 60,
            preflight_mode: "never_block".to_string(),
            viewer_default_proxy: "auto".to_string(),
            hint_dismissed: false,
        }
    }
}

impl UserConfig {
    pub fn from_state(state: &AppState) -> Self {
        Self {
            default_samples: state.default_samples,
            default_resolution_pct: state.default_resolution_pct,
            compute_device_preference: state.compute_device_preference.clone(),
            crash_retry_policy: state.crash_retry_policy.clone(),
            background_thread_limit: state.background_thread_limit,
            memory_cache_budget_gb: state.memory_cache_budget_gb,
            sound_volume: state.sound_volume,
            sound_muted: state.sound_muted,
            when_finished: state.when_finished,
            shutdown_countdown_duration: state.shutdown_countdown_duration,
            preflight_mode: state.preflight_mode.clone(),
            viewer_default_proxy: state.viewer_default_proxy.clone(),
            hint_dismissed: state.tools_hint_dismissed,
        }
    }

    /// Copy the values into the live state, clamped to the same bounds the
    /// sliders use. Callers never see a value the UI cannot show.
    pub fn apply_to(self, state: &mut AppState) {
        state.default_samples = self.default_samples.clamp(1, 100_000);
        state.default_resolution_pct = self.default_resolution_pct.clamp(25.0, 200.0);
        state.compute_device_preference = normalize_device(self.compute_device_preference.as_str());
        state.crash_retry_policy = normalize_crash_policy(self.crash_retry_policy.as_str());
        state.background_thread_limit = self.background_thread_limit.clamp(1, 16);
        state.memory_cache_budget_gb = self.memory_cache_budget_gb.clamp(1, 32);
        state.sound_volume = self.sound_volume.min(100);
        state.sound_muted = self.sound_muted;
        state.when_finished = self.when_finished;
        state.queue_state.settings.post_action = self.when_finished;
        state.shutdown_countdown_duration = self.shutdown_countdown_duration.clamp(5, 3600);
        state.preflight_mode = normalize_preflight_mode(self.preflight_mode.as_str());
        state.viewer_default_proxy = normalize_proxy(self.viewer_default_proxy.as_str());
        state.tools_hint_dismissed = self.hint_dismissed;
    }
}

/// Keep only the identifier values the Settings dropdown can select. A value
/// written by an older build (for example a display label) falls back safely.
pub fn normalize_device(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "gpu_optix" | "gpu · optix" | "gpu_optix (nvidia rtx)" => "gpu_optix".to_string(),
        "gpu_cuda" | "gpu" => "gpu_cuda".to_string(),
        "gpu_hip" | "gpu · hip" => "gpu_hip".to_string(),
        "cpu" | "cpu only" => "cpu".to_string(),
        _ => "gpu_optix".to_string(),
    }
}

pub fn normalize_crash_policy(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "retry_cpu" | "retry_then_cpu_fallback" => "retry_cpu".to_string(),
        "retry_same" => "retry_same".to_string(),
        "never" => "never".to_string(),
        _ => "retry_cpu".to_string(),
    }
}

pub fn normalize_preflight_mode(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "ask" => "ask".to_string(),
        "strict" => "strict".to_string(),
        _ => "never_block".to_string(),
    }
}

pub fn normalize_proxy(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "full" => "full".to_string(),
        "half" => "half".to_string(),
        "quarter" => "quarter".to_string(),
        _ => "auto".to_string(),
    }
}

impl AppState {
    pub fn user_config_path(&self) -> PathBuf {
        self.app_data_dir.join(CONFIG_FILE_NAME)
    }

    /// Read the settings file. A missing or unreadable file leaves the current
    /// values in place, so the first start uses the defaults.
    pub fn load_user_config(&mut self) {
        let path = self.user_config_path();
        let Ok(text) = std::fs::read_to_string(&path) else {
            return;
        };
        match serde_json::from_str::<UserConfig>(&text) {
            Ok(config) => config.apply_to(self),
            Err(e) => {
                crate::trace_event!("CORE_EVENT", "settings load failed: {e}");
            }
        }
    }

    /// Reset every persisted setting to its default (tests, scratch folders).
    pub fn reset_user_config_defaults(&mut self) {
        UserConfig::default().apply_to(self);
    }

    /// Write the Settings page values. Best effort: a failed write is traced,
    /// never a crash.
    pub fn save_user_config(&self) {
        let path = self.user_config_path();
        if let Err(e) = std::fs::create_dir_all(&self.app_data_dir) {
            crate::trace_event!("CORE_EVENT", "settings save failed (mkdir): {e}");
            return;
        }
        let config = UserConfig::from_state(self);
        match serde_json::to_string_pretty(&config) {
            Ok(json) => {
                if let Err(e) = std::fs::write(&path, json) {
                    crate::trace_event!("CORE_EVENT", "settings save failed: {e}");
                }
            }
            Err(e) => {
                crate::trace_event!("CORE_EVENT", "settings encode failed: {e}");
            }
        }
    }

    // -- Settings page setters ------------------------------------------------

    pub fn set_default_samples(&mut self, samples: i64) {
        self.default_samples = samples.clamp(1, 100_000);
        self.save_user_config();
    }

    pub fn set_default_resolution_pct(&mut self, pct: f64) {
        self.default_resolution_pct = pct.clamp(25.0, 200.0);
        self.save_user_config();
    }

    pub fn set_compute_device_preference(&mut self, value: &str) {
        self.compute_device_preference = normalize_device(value);
        self.save_user_config();
    }

    pub fn set_crash_retry_policy(&mut self, value: &str) {
        self.crash_retry_policy = normalize_crash_policy(value);
        self.save_user_config();
    }

    /// Live worker-pool size: the preview pool and the open player change at
    /// once, without a restart. `apply_perf_settings` also persists config.json.
    pub fn set_background_thread_limit(&mut self, threads: u32) {
        self.background_thread_limit = threads.clamp(1, 16);
        self.save_user_config();
        self.apply_perf_settings();
    }

    /// Live RAM cache budget for the preview pool and the open viewer caches.
    pub fn set_ram_cache_budget_gb(&mut self, gb: u32) {
        self.memory_cache_budget_gb = gb.clamp(1, 32);
        self.save_user_config();
        self.apply_perf_settings();
    }

    pub fn set_sound_volume(&mut self, volume: u32) {
        self.sound_volume = volume.min(100);
        self.save_user_config();
    }

    pub fn set_sound_muted(&mut self, muted: bool) {
        self.sound_muted = muted;
        self.save_user_config();
    }

    pub fn set_shutdown_countdown_duration(&mut self, seconds: u32) {
        self.shutdown_countdown_duration = seconds.clamp(5, 3600);
        self.save_user_config();
    }

    pub fn set_preflight_mode(&mut self, mode: &str) {
        self.preflight_mode = normalize_preflight_mode(mode);
        self.save_user_config();
    }

    /// Default scale for the next Sequence Viewer session; an open viewer
    /// switches to the new proxy at once (and the RAM budget is re-applied).
    pub fn set_viewer_default_proxy(&mut self, proxy: &str) {
        self.viewer_default_proxy = normalize_proxy(proxy);
        self.save_user_config();
        self.apply_perf_settings();
    }

    /// `Clear Ignored` on the Settings page: drop every ignored preflight code
    /// and warning id from every queued job.
    pub fn clear_ignored_warnings(&mut self) {
        self.ignored_warning_codes.clear();
        let mut cleared = 0usize;
        for job in &mut self.queue_state.jobs {
            if job.ignored_warning_codes.is_some()
                || job.ignored_warning_ids.is_some()
                || job.ignore_all_warnings == Some(true)
            {
                cleared += 1;
            }
            job.ignored_warning_codes = None;
            job.ignored_warning_ids = None;
            job.ignore_all_warnings = None;
        }
        self.run_preflight_check();
        self.add_toast(
            &format!("Cleared ignored warnings on {} job(s)", cleared),
            None,
        );
    }

    // -- History filters ------------------------------------------------------

    pub fn set_history_search(&mut self, query: &str) {
        self.history_search = query.to_string();
    }

    pub fn set_history_filter_value(&mut self, value: &str) {
        use rn_core::schemas::history::HistoryResult;
        self.history_filter = match value {
            "completed" => Some(HistoryResult::Completed),
            "warnings" => Some(HistoryResult::CompletedWithWarnings),
            "failed" => Some(HistoryResult::Failed),
            "canceled" => Some(HistoryResult::Canceled),
            _ => None,
        };
    }

    // -- Top bar --------------------------------------------------------------

    /// The `! N warnings` chip: show the Queue and open its preflight banner.
    pub fn open_topbar_warnings(&mut self) {
        self.set_nav_item(crate::state::NavItem::Queue);
        self.show_preflight_banner = true;
        self.active_modal = None;
    }

    // -- Clipboard ------------------------------------------------------------

    /// Copy text to the system clipboard. Tries `wl-copy`, then `xclip`.
    /// Returns false when no clipboard command could be started.
    pub fn copy_text_to_clipboard(&self, text: &str) -> bool {
        let text = text.to_string();
        std::thread::Builder::new()
            .name("rn-clipboard".to_string())
            .spawn(move || {
                let mut copied = false;
                for (program, args) in [
                    ("wl-copy", Vec::new()),
                    ("xclip", vec!["-selection", "clipboard"]),
                ] {
                    let Ok(mut child) = std::process::Command::new(program)
                        .args(&args)
                        .stdin(std::process::Stdio::piped())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()
                    else {
                        continue;
                    };
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(text.as_bytes());
                    }
                    let _ = child.wait();
                    copied = true;
                    break;
                }
                if !copied {
                    crate::trace_event!("SYSTEM", "no clipboard command available");
                }
            })
            .is_ok()
    }

    /// `Copy details` on the Basic Mode modal: the failure reason plus the log
    /// file path, on the real system clipboard.
    pub fn copy_job_details(&mut self, job_name: &str, reason: &str, log_path: &str) {
        let text = format!(
            "Render Night - Basic Mode details\nJob: {job_name}\nFailure: {reason}\nLog file: {log_path}\n"
        );
        if self.copy_text_to_clipboard(&text) {
            self.add_toast(
                "Details copied to clipboard (failure reason and log path)",
                None,
            );
        } else {
            self.add_toast("Could not reach the system clipboard", None);
        }
    }

    // -- Render presets -------------------------------------------------------

    pub fn set_preset_name_input(&mut self, name: &str) {
        self.preset_name_input = name.to_string();
    }

    /// `Save as Preset…` in the Job Settings drawer.
    pub fn save_preset_from_editing_job(&mut self) {
        let name = self.preset_name_input.trim().to_string();
        if name.is_empty() {
            self.add_toast("Type a preset name first", None);
            return;
        }
        let Some(job_id) = self.editing_job_id.clone() else {
            self.add_toast("Open a job in Job Settings first", None);
            return;
        };
        if self.save_preset_from_job(&job_id, &name).is_some() {
            self.preset_name_input.clear();
        }
    }

    /// Export every Render Preset through the native save dialog.
    pub fn export_presets_via_dialog(&mut self) {
        let Some(path) = self.file_dialog.save_preset_file("render-night-presets") else {
            self.add_toast("Preset export canceled", None);
            return;
        };
        let json = self.export_presets_json();
        match std::fs::write(&path, json) {
            Ok(()) => self.add_toast(
                &format!(
                    "Exported {} preset(s) to {}",
                    self.presets.len(),
                    path.display()
                ),
                None,
            ),
            Err(e) => self.add_toast(&format!("Preset export failed: {e}"), None),
        }
    }

    /// Import Render Presets through the native open dialog.
    pub fn import_presets_via_dialog(&mut self) {
        let Some(path) = self.file_dialog.pick_preset_file() else {
            self.add_toast("Preset import canceled", None);
            return;
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => match self.import_presets_json(&text) {
                Ok(_) => {}
                Err(e) => self.add_toast(&e, None),
            },
            Err(e) => self.add_toast(&format!("Could not read {}: {e}", path.display()), None),
        }
    }

    /// Two-step delete: first click arms the preset, second click removes it.
    pub fn request_delete_preset(&mut self, preset_id: &str) {
        if self.preset_pending_delete.as_deref() == Some(preset_id) {
            self.delete_preset(preset_id);
            return;
        }
        self.preset_pending_delete = Some(preset_id.to_string());
        let name = self
            .presets
            .iter()
            .find(|p| p.id == preset_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| preset_id.to_string());
        self.add_toast(&format!("Click Delete again to remove \"{name}\""), None);
    }

    fn delete_preset(&mut self, preset_id: &str) {
        let before = self.presets.len();
        self.presets.retain(|p| p.id != preset_id);
        self.preset_pending_delete = None;
        if self.presets.len() != before {
            self.add_toast("Preset deleted", None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_through_the_config_file() {
        let tmp = tempfile::tempdir().unwrap();
        let mut state = AppState::new().with_app_data_dir(tmp.path().to_path_buf());
        state.set_default_samples(512);
        state.set_background_thread_limit(3);
        state.set_ram_cache_budget_gb(2);
        state.set_sound_muted(true);
        state.set_viewer_default_proxy("quarter");
        state.dismiss_tools_hint();

        let mut loaded = AppState::new().with_app_data_dir(tmp.path().to_path_buf());
        loaded.load_user_config();
        assert_eq!(loaded.default_samples, 512);
        assert_eq!(loaded.background_thread_limit, 3);
        assert_eq!(loaded.memory_cache_budget_gb, 2);
        assert!(loaded.sound_muted);
        assert_eq!(loaded.viewer_default_proxy, "quarter");
        assert!(loaded.tools_hint_dismissed);
    }

    #[test]
    fn setters_clamp_to_the_ui_bounds() {
        let tmp = tempfile::tempdir().unwrap();
        let mut state = AppState::new().with_app_data_dir(tmp.path().to_path_buf());
        state.set_background_thread_limit(99);
        assert_eq!(state.background_thread_limit, 16);
        state.set_background_thread_limit(0);
        assert_eq!(state.background_thread_limit, 1);
        state.set_ram_cache_budget_gb(0);
        assert_eq!(state.memory_cache_budget_gb, 1);
        state.set_sound_volume(300);
        assert_eq!(state.sound_volume, 100);
        state.set_default_resolution_pct(500.0);
        assert_eq!(state.default_resolution_pct, 200.0);
    }

    #[test]
    fn an_old_or_wrong_value_falls_back_to_a_valid_one() {
        assert_eq!(normalize_device("GPU · OptiX"), "gpu_optix");
        assert_eq!(normalize_device("nonsense"), "gpu_optix");
        assert_eq!(
            normalize_crash_policy("retry_then_cpu_fallback"),
            "retry_cpu"
        );
        assert_eq!(normalize_proxy("full"), "full");
        assert_eq!(normalize_proxy("bad"), "auto");
        assert_eq!(normalize_preflight_mode(""), "never_block");
    }

    #[test]
    fn missing_config_keeps_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        let mut state = AppState::new().with_app_data_dir(tmp.path().to_path_buf());
        state.load_user_config();
        assert_eq!(state.default_samples, 128);
        assert_eq!(state.viewer_default_proxy, "auto");
        assert!(!state.tools_hint_dismissed);
    }
}
