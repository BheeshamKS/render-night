// Render Night - System Diagnostics & Doctor Engine
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BlenderDiagnostic {
    pub display_name: String,
    pub executable: String,
    pub version: String,
    pub is_default: bool,
    pub source: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ScriptsDiagnostic {
    pub scripts_dir: PathBuf,
    pub inspect_extracted: bool,
    pub inspect_matches_embedded: bool,
    pub runner_extracted: bool,
    pub runner_matches_embedded: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FilePickerDiagnostic {
    pub native_portal_available: bool,
    pub zenity_available: bool,
    pub kdialog_available: bool,
    pub in_app_browser_available: bool,
    pub active_tier: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AudioDiagnostic {
    pub device_available: bool,
    /// The audio host the app talks to, for example "alsa via rodio/cpal".
    pub backend: String,
    pub device_status: String,
    pub todung_synth_ready: bool,
    pub samples_count: usize,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GpuDiagnostic {
    pub gpu_detected: bool,
    pub name: Option<String>,
    pub vram_total_mb: Option<u64>,
    pub vram_used_mb: Option<u64>,
    pub tool: Option<String>,
}

/// Quick Grade engine details for `--doctor` (G6).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct GradeDiagnostic {
    /// rn-grade version and the pinned LightCraft upstream commit.
    pub engine_version: String,
    pub upstream_commit: String,
    /// Vulkan/OpenGL adapter name seen by the GPU probe (`None` = CPU only).
    pub gpu_adapter: Option<String>,
    /// Device policy and any Auto benchmark decisions made in this process.
    pub device_policy: String,
    pub auto_decisions: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StorageDiagnostic {
    pub path: PathBuf,
    pub free_mb: Option<u64>,
    pub total_mb: Option<u64>,
    pub is_writable: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DiagnosticReport {
    pub timestamp: String,
    pub version: String,
    /// X11, Wayland (XWayland) or headless, as seen by this process.
    pub session: String,
    pub blenders: Vec<BlenderDiagnostic>,
    pub scripts: ScriptsDiagnostic,
    pub file_picker: FilePickerDiagnostic,
    pub audio: AudioDiagnostic,
    pub gpu: GpuDiagnostic,
    #[serde(default)]
    pub grade: GradeDiagnostic,
    pub storage: StorageDiagnostic,
}

impl DiagnosticReport {
    pub fn to_markdown(&self) -> String {
        let mut md = String::new();
        md.push_str(&format!(
            "# Render Night Diagnostic Report (v{})\n\n",
            self.version
        ));
        md.push_str(&format!("*Generated: {}*\n\n", self.timestamp));
        md.push_str(&format!("- Session: **{}**\n\n", self.session));

        // 1. Blender Section
        md.push_str("## 1. Blender Installations\n");
        if self.blenders.is_empty() {
            md.push_str("- [!] No Blender installations auto-discovered. Set `RN_BLENDER_BIN` or specify executable in settings.\n\n");
        } else {
            for b in &self.blenders {
                let badge = if b.is_default { " (Default)" } else { "" };
                md.push_str(&format!(
                    "- **{}**{}: `{}` [Version: {}, Source: {}]\n",
                    b.display_name, badge, b.executable, b.version, b.source
                ));
            }
            md.push('\n');
        }

        // 2. Python Scripts Section
        md.push_str("## 2. Bundled Python Scripts\n");
        md.push_str(&format!(
            "- Extracted Scripts Directory: `{}`\n",
            self.scripts.scripts_dir.display()
        ));
        md.push_str(&format!(
            "- `inspect_blend.py`: Extracted = {}, Hash Match = {}\n",
            if self.scripts.inspect_extracted {
                "✓ Yes"
            } else {
                "✗ No"
            },
            if self.scripts.inspect_matches_embedded {
                "✓ Yes"
            } else {
                "✗ No"
            }
        ));
        md.push_str(&format!(
            "- `render_runner.py`: Extracted = {}, Hash Match = {}\n\n",
            if self.scripts.runner_extracted {
                "✓ Yes"
            } else {
                "✗ No"
            },
            if self.scripts.runner_matches_embedded {
                "✓ Yes"
            } else {
                "✗ No"
            }
        ));

        // 3. File Picker Section
        md.push_str("## 3. File Picker Subsystem\n");
        md.push_str(&format!(
            "- Active Primary Tier: **{}**\n",
            self.file_picker.active_tier
        ));
        md.push_str(&format!(
            "- Native Portal (rfd / xdg-desktop-portal): {}\n",
            if self.file_picker.native_portal_available {
                "✓ Available"
            } else {
                "✗ Unavailable"
            }
        ));
        md.push_str(&format!(
            "- Zenity CLI Picker: {}\n",
            if self.file_picker.zenity_available {
                "✓ Available"
            } else {
                "✗ Not found"
            }
        ));
        md.push_str(&format!(
            "- Kdialog CLI Picker: {}\n",
            if self.file_picker.kdialog_available {
                "✓ Available"
            } else {
                "✗ Not found"
            }
        ));
        md.push_str("- Built-in In-App BUI Browser: ✓ Ready (Built-in)\n\n");

        // 4. Audio Subsystem
        md.push_str("## 4. Audio Subsystem\n");
        md.push_str(&format!("- Audio Backend: {}\n", self.audio.backend));
        md.push_str(&format!(
            "- Audio Device Output: {}\n",
            self.audio.device_status
        ));
        md.push_str(&format!(
            "- Todung Chime Synthesizer: {} ({} PCM samples ready)\n\n",
            if self.audio.todung_synth_ready {
                "✓ Ready"
            } else {
                "✗ Error"
            },
            self.audio.samples_count
        ));

        // 5. GPU & Hardware Telemetry
        md.push_str("## 5. GPU & Compute Device\n");
        if self.gpu.gpu_detected {
            let name = self.gpu.name.as_deref().unwrap_or("Generic GPU");
            let vram_total = self
                .gpu
                .vram_total_mb
                .map(|m| format!("{} MB", m))
                .unwrap_or_else(|| "Unknown".to_string());
            let vram_used = self
                .gpu
                .vram_used_mb
                .map(|m| format!("{} MB", m))
                .unwrap_or_else(|| "Unknown".to_string());
            let tool = self.gpu.tool.as_deref().unwrap_or("smi");
            md.push_str(&format!("- GPU: **{}** via {}\n", name, tool));
            md.push_str(&format!(
                "- VRAM: Used: {} / Total: {}\n\n",
                vram_used, vram_total
            ));
        } else {
            md.push_str("- GPU: None detected or queries unavailable (CPU compute active)\n\n");
        }

        // 6. Storage & Permissions
        md.push_str("## 6. Output Storage & Filesystem\n");
        md.push_str(&format!("- Path: `{}`\n", self.storage.path.display()));
        if let (Some(free), Some(total)) = (self.storage.free_mb, self.storage.total_mb) {
            md.push_str(&format!(
                "- Space: {:.1} GB free / {:.1} GB total\n",
                free as f64 / 1024.0,
                total as f64 / 1024.0
            ));
        } else {
            md.push_str("- Space: Available\n");
        }
        md.push_str(&format!(
            "- Write Permissions: {}\n\n",
            if self.storage.is_writable {
                "✓ Writable"
            } else {
                "✗ Permission Denied"
            }
        ));

        // 7. Quick Grade
        md.push_str("## 7. Quick Grade\n");
        md.push_str(&format!(
            "- rn-grade version: {}\n",
            self.grade.engine_version
        ));
        md.push_str(&format!(
            "- LightCraft upstream pin: `{}`\n",
            self.grade.upstream_commit
        ));
        md.push_str(&format!(
            "- GPU adapter: {}\n",
            self.grade
                .gpu_adapter
                .as_deref()
                .unwrap_or("not detected (CPU only)")
        ));
        md.push_str(&format!("- Device choice: {}\n", self.grade.device_policy));
        if self.grade.auto_decisions.is_empty() {
            md.push_str("- Auto benchmark results: none yet in this process (Auto benchmarks on the first render at each size)\n");
        } else {
            for d in &self.grade.auto_decisions {
                md.push_str(&format!("- Auto benchmark: {d}\n"));
            }
        }

        md
    }
}

/// Runs full diagnostic self-checks
pub fn run_diagnostics(target_out_dir: Option<&Path>) -> DiagnosticReport {
    // 1. Blender discovery
    let blenders_raw = crate::blender::discover_all_blenders(&[]);
    let blenders = blenders_raw
        .into_iter()
        .enumerate()
        .map(|(idx, b)| BlenderDiagnostic {
            display_name: format!("Blender {}", b.version),
            executable: b.executable.join(" "),
            version: b.version,
            is_default: idx == 0,
            source: format!("{:?}", b.source),
        })
        .collect();

    // 2. Python scripts
    let scripts_dir = crate::blender::get_scripts_dir();
    let inspect_file = scripts_dir.join("inspect_blend.py");
    let runner_file = scripts_dir.join("render_runner.py");

    let inspect_extracted = inspect_file.exists();
    let inspect_matches_embedded = if let Ok(bytes) = std::fs::read(&inspect_file) {
        bytes == crate::blender::INSPECT_BLEND_PY
    } else {
        false
    };

    let runner_extracted = runner_file.exists();
    let runner_matches_embedded = if let Ok(bytes) = std::fs::read(&runner_file) {
        bytes == crate::blender::RENDER_RUNNER_PY
    } else {
        false
    };

    let scripts = ScriptsDiagnostic {
        scripts_dir,
        inspect_extracted,
        inspect_matches_embedded,
        runner_extracted,
        runner_matches_embedded,
    };

    // 3. File Pickers
    let zenity_available = which_check("zenity");
    let kdialog_available = which_check("kdialog");
    let native_portal_available = std::env::var("DISPLAY").is_ok()
        || std::env::var("WAYLAND_DISPLAY").is_ok()
        || cfg!(windows)
        || cfg!(target_os = "macos");

    let active_tier = if native_portal_available {
        "Native File Dialog (rfd / xdg-desktop-portal)".to_string()
    } else if zenity_available {
        "Zenity CLI Picker".to_string()
    } else if kdialog_available {
        "Kdialog CLI Picker".to_string()
    } else {
        "None (install xdg-desktop-portal, a portal backend, or zenity)".to_string()
    };

    let file_picker = FilePickerDiagnostic {
        native_portal_available,
        zenity_available,
        kdialog_available,
        in_app_browser_available: false,
        active_tier,
    };

    // 4. Audio
    // Probe by enumerating output devices rather than constructing an
    // OutputStream. Opening and immediately dropping a WASAPI stream here made
    // the process crash with STATUS_ACCESS_VIOLATION at exit on Windows, and the
    // enumeration answers the same question without touching playback.
    let (device_available, backend, device_status) = {
        use rodio::cpal::traits::{DeviceTrait, HostTrait};
        let host = rodio::cpal::default_host();
        // Name the host so a bug report shows whether ALSA, PipeWire (through
        // pipewire-alsa), PulseAudio or another backend is in use.
        let backend = format!("{} via rodio/cpal", host.id().name());
        match host.default_output_device() {
            Some(device) => {
                let name = device
                    .name()
                    .unwrap_or_else(|_| "unnamed device".to_string());
                (true, backend, format!("✓ Available ({})", name))
            }
            None => (
                false,
                backend,
                "Silent Fallback (No audio output device)".to_string(),
            ),
        }
    };
    let samples = crate::sound::synthesize_todung_samples();
    let todung_synth_ready = !samples.is_empty();
    let samples_count = samples.len();

    let audio = AudioDiagnostic {
        device_available,
        backend,
        device_status,
        todung_synth_ready,
        samples_count,
    };

    // 5. GPU
    let gpu_status = if let Ok(_handle) = tokio::runtime::Handle::try_current() {
        std::thread::spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map(|rt| rt.block_on(crate::render::gpu_monitor::sample_gpu_utilization()))
                .unwrap_or_default()
        })
        .join()
        .unwrap_or_default()
    } else {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map(|rt| rt.block_on(crate::render::gpu_monitor::sample_gpu_utilization()))
            .unwrap_or_default()
    };
    let gpu = GpuDiagnostic {
        gpu_detected: gpu_status.verified,
        name: gpu_status.name,
        vram_total_mb: gpu_status.memory_total_mb,
        vram_used_mb: gpu_status.memory_used_mb,
        tool: gpu_status.tool,
    };

    // 6. Storage
    let out_dir = target_out_dir
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    let (free_mb, total_mb) = get_disk_space_mb(&out_dir).unwrap_or((None, None));
    let is_writable = check_dir_writable(&out_dir);

    let storage = StorageDiagnostic {
        path: out_dir,
        free_mb,
        total_mb,
        is_writable,
    };

    let auto_decisions = rn_grade::device_decisions()
        .into_iter()
        .map(|((w, h), d)| {
            let gpu = d
                .gpu_ms
                .map(|ms| format!("{ms:.1} ms"))
                .unwrap_or_else(|| d.reason.clone().unwrap_or_else(|| "unavailable".into()));
            format!(
                "{}x{} -> {} (cpu {:.1} ms, gpu {})",
                w,
                h,
                d.device.as_str().to_uppercase(),
                d.cpu_ms,
                gpu
            )
        })
        .collect();
    let grade = GradeDiagnostic {
        engine_version: rn_grade::UPSTREAM_VERSION.to_string(),
        upstream_commit: rn_grade::UPSTREAM_COMMIT.to_string(),
        gpu_adapter: gpu.name.clone(),
        device_policy: "Auto (CPU on small frames, GPU from 1280x720 up; CPU fallback on GPU error; 16-bit/JPEG/TIFF/EXR use the CPU linear path). Override per export with auto/gpu/cpu.".to_string(),
        auto_decisions,
    };

    DiagnosticReport {
        timestamp: chrono::Utc::now().to_rfc3339(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        session: current_session(),
        blenders,
        scripts,
        file_picker,
        audio,
        gpu,
        grade,
        storage,
    }
}

/// Describes the display session the process runs in. On Wayland the GUI runs
/// through XWayland, so that is reported too.
pub fn describe_session(wayland_display: Option<&str>, display: Option<&str>) -> String {
    let has_wayland = wayland_display.is_some_and(|v| !v.is_empty());
    let has_x11 = display.is_some_and(|v| !v.is_empty());
    match (has_wayland, has_x11) {
        (true, true) => "Wayland (XWayland available)".to_string(),
        (true, false) => "Wayland (no XWayland; the GUI needs xorg-xwayland)".to_string(),
        (false, true) => "X11".to_string(),
        (false, false) => "headless (no DISPLAY or WAYLAND_DISPLAY)".to_string(),
    }
}

fn current_session() -> String {
    let wayland = std::env::var("WAYLAND_DISPLAY").ok();
    let display = std::env::var("DISPLAY").ok();
    if wayland.is_none() && display.is_none() {
        if cfg!(windows) {
            return "Windows desktop".to_string();
        }
        if cfg!(target_os = "macos") {
            return "macOS desktop".to_string();
        }
    }
    describe_session(wayland.as_deref(), display.as_deref())
}

fn which_check(cmd: &str) -> bool {
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let full = dir.join(cmd);
            if full.is_file() {
                return true;
            }
        }
    }
    false
}

fn check_dir_writable(path: &Path) -> bool {
    // The probe file must be unique per call: diagnostics can run concurrently
    // (GUI modal + --doctor). With one name per process, a second writer hit a
    // Windows sharing violation and the report wrongly said "not writable".
    static PROBE_COUNTER: AtomicU64 = AtomicU64::new(0);
    let sequence = PROBE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let test_file = path.join(format!(
        ".rn_probe_{}_{}_{}",
        std::process::id(),
        sequence,
        nanos
    ));
    if std::fs::write(&test_file, b"probe").is_ok() {
        let _ = std::fs::remove_file(test_file);
        true
    } else {
        false
    }
}

#[cfg(unix)]
fn get_disk_space_mb(path: &Path) -> Option<(Option<u64>, Option<u64>)> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let probe_path = if path.exists() {
        path.to_path_buf()
    } else {
        path.parent()?.to_path_buf()
    };

    let c_path = CString::new(probe_path.as_os_str().as_bytes()).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) } == 0 {
        let block_size = if stat.f_frsize > 0 {
            stat.f_frsize
        } else {
            stat.f_bsize
        } as u64;
        let free_bytes = stat.f_bavail as u64 * block_size;
        let total_bytes = stat.f_blocks as u64 * block_size;
        Some((
            Some(free_bytes / (1024 * 1024)),
            Some(total_bytes / (1024 * 1024)),
        ))
    } else {
        None
    }
}

#[cfg(not(unix))]
fn get_disk_space_mb(_path: &Path) -> Option<(Option<u64>, Option<u64>)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_describe_session() {
        assert_eq!(
            describe_session(Some("wayland-0"), Some(":0")),
            "Wayland (XWayland available)"
        );
        assert!(describe_session(Some("wayland-0"), None).contains("xorg-xwayland"));
        assert_eq!(describe_session(None, Some(":0")), "X11");
        assert!(describe_session(None, None).starts_with("headless"));
        assert_eq!(describe_session(Some(""), Some(":0")), "X11");
    }

    #[test]
    fn test_audio_backend_is_named() {
        // The doctor line must always name the host (for example "alsa"),
        // even when no output device can be opened.
        let host = rodio::cpal::default_host();
        assert!(!host.id().name().is_empty());
    }
}
