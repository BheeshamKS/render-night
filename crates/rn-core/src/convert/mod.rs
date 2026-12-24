// Render Night - Format & Proxy Converter (real ffmpeg invocation)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// One code path is used by the converter job kind in the queue engine and by
// the optional "stitch to MP4 when finished" post-step of a Blender render job.
// Progress comes from `ffmpeg -progress pipe:1`; cancel kills the child PID.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::schemas::convert::{ConvertJobConfig, ConvertPreset};

/// The ffmpeg binary to run.
///
/// Order: the `RN_FFMPEG_BIN` override (kept even when it points at a missing
/// file, so tests can force the missing-ffmpeg UI), a binary on PATH, then the
/// static build Render Night downloaded into its own data folder.
pub fn ffmpeg_bin() -> String {
    if let Some(value) = std::env::var("RN_FFMPEG_BIN")
        .ok()
        .filter(|v| !v.is_empty())
    {
        return value;
    }
    crate::deps::resolve(crate::deps::Tool::Ffmpeg)
        .map(|resolved| resolved.path.to_string_lossy().to_string())
        .unwrap_or_else(|| "ffmpeg".to_string())
}

/// The ffprobe binary to run. Same order as [`ffmpeg_bin`].
pub fn ffprobe_bin() -> String {
    if let Some(value) = std::env::var("RN_FFPROBE_BIN")
        .ok()
        .filter(|v| !v.is_empty())
    {
        return value;
    }
    crate::deps::resolve(crate::deps::Tool::Ffprobe)
        .map(|resolved| resolved.path.to_string_lossy().to_string())
        .unwrap_or_else(|| "ffprobe".to_string())
}

/// True when `bin` (an absolute/relative path or a bare name on PATH) exists.
pub fn binary_available(bin: &str) -> bool {
    crate::deps::binary_available(bin)
}

pub fn ffmpeg_available() -> bool {
    binary_available(&ffmpeg_bin())
}

/// One sentence that tells the user what to do when ffmpeg is missing. The app
/// downloads ffmpeg itself, so the package-manager command is only a fallback.
pub fn ffmpeg_missing_message() -> String {
    format!(
        "ffmpeg is not installed. Render Night can download it automatically, or install it with: {}",
        ffmpeg_install_command()
    )
}

/// The exact command that installs ffmpeg on this distro.
pub fn ffmpeg_install_command() -> String {
    let release = std::fs::read_to_string("/etc/os-release")
        .unwrap_or_default()
        .to_lowercase();
    let family = release
        .lines()
        .filter(|l| l.starts_with("id=") || l.starts_with("id_like="))
        .collect::<Vec<_>>()
        .join(" ");
    if family.contains("arch") || family.contains("cachyos") || family.contains("manjaro") {
        "sudo pacman -S ffmpeg".to_string()
    } else if family.contains("debian") || family.contains("ubuntu") {
        "sudo apt install ffmpeg".to_string()
    } else if family.contains("fedora") || family.contains("rhel") || family.contains("centos") {
        "sudo dnf install ffmpeg".to_string()
    } else if family.contains("suse") {
        "sudo zypper install ffmpeg".to_string()
    } else {
        "install ffmpeg with your package manager".to_string()
    }
}

/// Encoder names reported by `ffmpeg -hide_banner -encoders`.
pub fn detect_encoders(ffmpeg: &str) -> Result<std::collections::HashSet<String>, String> {
    if !binary_available(ffmpeg) {
        return Err(ffmpeg_missing_message());
    }
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-encoders"])
        .output()
        .map_err(|e| format!("Could not run {ffmpeg}: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut names = std::collections::HashSet::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let _flags = parts.next();
        if let Some(name) = parts.next() {
            names.insert(name.to_string());
        }
    }
    Ok(names)
}

/// Presets the detected ffmpeg can actually write.
pub fn supported_presets(ffmpeg: &str) -> Result<Vec<ConvertPreset>, String> {
    let encoders = detect_encoders(ffmpeg)?;
    Ok(ConvertPreset::ALL
        .into_iter()
        .filter(|p| encoders.contains(p.encoder()))
        .collect())
}

/// Frame sequence found in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedSequence {
    /// printf pattern, e.g. `frame_%04d.png`.
    pub pattern: String,
    pub start_number: i32,
    pub frame_count: u32,
}

const IMAGE_EXTENSIONS: [&str; 9] = [
    "png", "jpg", "jpeg", "exr", "tif", "tiff", "bmp", "ppm", "webp",
];

/// Find one numbered image sequence in `dir`. Picks the sequence with the most
/// frames. Returns None when the folder holds no numbered image sequence.
pub fn detect_sequence(dir: &Path) -> Option<DetectedSequence> {
    let entries = std::fs::read_dir(dir).ok()?;
    // key: (prefix, extension, digits) -> Vec<(number, filename)>
    let mut groups: std::collections::HashMap<(String, String, usize), Vec<(i64, String)>> =
        std::collections::HashMap::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some((stem, ext)) = name.rsplit_once('.') else {
            continue;
        };
        if !IMAGE_EXTENSIONS.contains(&ext.to_lowercase().as_str()) {
            continue;
        }
        let digits = stem
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit())
            .count();
        if digits == 0 || digits == stem.len() {
            continue;
        }
        let split = stem.len() - digits;
        let (prefix, number) = stem.split_at(split);
        if let Ok(n) = number.parse::<i64>() {
            groups
                .entry((prefix.to_string(), ext.to_lowercase(), digits))
                .or_default()
                .push((n, name));
        }
    }
    groups
        .into_iter()
        .max_by_key(|(_, frames)| frames.len())
        .map(|((prefix, ext, digits), mut frames)| {
            frames.sort_by_key(|(n, _)| *n);
            let start = frames.first().map(|(n, _)| *n).unwrap_or(1) as i32;
            DetectedSequence {
                pattern: format!("{prefix}%0{digits}d.{ext}"),
                start_number: start.max(0),
                frame_count: frames.len() as u32,
            }
        })
}

/// Convert a Render Night pattern (`####`) into an ffmpeg printf pattern.
pub fn to_printf_pattern(pattern: &str) -> String {
    if pattern.contains('%') {
        return pattern.to_string();
    }
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(pos) = rest.find('#') {
        out.push_str(&rest[..pos]);
        let count = rest[pos..].chars().take_while(|c| *c == '#').count();
        out.push_str(&format!("%0{count}d"));
        rest = &rest[pos + count..];
    }
    out.push_str(rest);
    out
}

/// ffmpeg arguments for a converter job. `-progress pipe:1` prints machine
/// readable key=value progress on stdout.
pub fn build_ffmpeg_args(cfg: &ConvertJobConfig) -> Vec<String> {
    let pattern = to_printf_pattern(&cfg.input_pattern);
    let input = Path::new(&cfg.input_dir)
        .join(&pattern)
        .to_string_lossy()
        .to_string();
    let mut args: Vec<String> = vec![
        "-y".into(),
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-nostats".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-framerate".into(),
        format!("{}", cfg.fps),
        "-start_number".into(),
        cfg.start_number.max(0).to_string(),
        "-i".into(),
        input,
    ];
    match cfg.preset {
        ConvertPreset::Mp4H264 => {
            args.extend([
                "-vf".into(),
                "scale=trunc((iw+1)/2)*2:trunc((ih+1)/2)*2".into(),
                "-c:v".into(),
                "libx264".into(),
                "-crf".into(),
                cfg.quality.to_string(),
                "-pix_fmt".into(),
                "yuv420p".into(),
                "-movflags".into(),
                "+faststart".into(),
            ]);
        }
        ConvertPreset::Mp4H265 => {
            args.extend([
                "-vf".into(),
                "scale=trunc((iw+1)/2)*2:trunc((ih+1)/2)*2".into(),
                "-c:v".into(),
                "libx265".into(),
                "-crf".into(),
                cfg.quality.to_string(),
                "-pix_fmt".into(),
                "yuv420p".into(),
                "-tag:v".into(),
                "hvc1".into(),
                "-movflags".into(),
                "+faststart".into(),
            ]);
        }
        ConvertPreset::ProRes => {
            args.extend([
                "-c:v".into(),
                "prores_ks".into(),
                "-profile:v".into(),
                "3".into(),
                "-pix_fmt".into(),
                "yuv422p10le".into(),
            ]);
        }
        ConvertPreset::WebM => {
            args.extend([
                "-vf".into(),
                "scale=trunc((iw+1)/2)*2:trunc((ih+1)/2)*2".into(),
                "-c:v".into(),
                "libvpx-vp9".into(),
                "-crf".into(),
                cfg.quality.to_string(),
                "-b:v".into(),
                "0".into(),
                "-pix_fmt".into(),
                "yuv420p".into(),
            ]);
        }
        ConvertPreset::Proxy => {
            args.extend([
                "-vf".into(),
                "scale='min(1280,iw)':-2,scale=trunc((iw+1)/2)*2:trunc((ih+1)/2)*2".into(),
                "-c:v".into(),
                "libx264".into(),
                "-g".into(),
                "1".into(),
                "-crf".into(),
                cfg.quality.to_string(),
                "-pix_fmt".into(),
                "yuv420p".into(),
                "-movflags".into(),
                "+faststart".into(),
            ]);
        }
    }
    args.push(cfg.output_path.clone());
    args
}

/// Shared cancel switch used by the queue engine to stop a running ffmpeg.
#[derive(Clone, Default)]
pub struct CancelToken {
    flag: Arc<AtomicBool>,
    pid: Arc<Mutex<Option<u32>>>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    /// Request a cancel and kill the running child if there is one.
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
        if let Ok(pid) = self.pid.lock() {
            if let Some(pid) = *pid {
                kill_pid(pid);
            }
        }
    }
}

#[cfg(unix)]
fn kill_pid(pid: u32) {
    // SIGTERM lets ffmpeg remove a half-written output file.
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGTERM);
    }
}

#[cfg(windows)]
fn kill_pid(pid: u32) {
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(not(any(unix, windows)))]
fn kill_pid(_pid: u32) {}

/// Progress sample passed to the caller while ffmpeg runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConvertProgress {
    pub frames_done: u32,
    pub total_frames: u32,
    /// 0..=100
    pub percent: f64,
    pub eta_seconds: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvertOutcomeStatus {
    Completed,
    Canceled,
}

#[derive(Debug, Clone)]
pub struct ConvertOutcome {
    pub status: ConvertOutcomeStatus,
    pub frames_done: u32,
    pub elapsed_seconds: f64,
    pub output_path: PathBuf,
}

/// Run ffmpeg for one converter job. Blocks the calling thread.
pub fn run_convert<F>(
    cfg: &ConvertJobConfig,
    cancel: &CancelToken,
    mut on_progress: F,
) -> Result<ConvertOutcome, String>
where
    F: FnMut(ConvertProgress),
{
    let ffmpeg = ffmpeg_bin();
    if !binary_available(&ffmpeg) {
        return Err(ffmpeg_missing_message());
    }
    if cancel.is_cancelled() {
        return Ok(ConvertOutcome {
            status: ConvertOutcomeStatus::Canceled,
            frames_done: 0,
            elapsed_seconds: 0.0,
            output_path: PathBuf::from(&cfg.output_path),
        });
    }
    if let Some(parent) = Path::new(&cfg.output_path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Could not create output folder: {e}"))?;
        }
    }

    let args = build_ffmpeg_args(cfg);
    let started = Instant::now();
    let mut child: Child = Command::new(&ffmpeg)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not start {ffmpeg}: {e}"))?;

    if let Ok(mut guard) = cancel.pid.lock() {
        *guard = Some(child.id());
    }

    let stdout = child.stdout.take();
    let total = cfg.frame_count;
    let total_duration = if cfg.fps > 0.0 {
        total as f64 / cfg.fps
    } else {
        0.0
    };
    let mut frames_done: u32 = 0;
    let mut out_time_secs: f64 = 0.0;

    if let Some(stdout) = stdout {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            let line = line.trim();
            if let Some((key, value)) = line.split_once('=') {
                match key {
                    "frame" => {
                        if let Ok(n) = value.trim().parse::<u32>() {
                            frames_done = n;
                        }
                    }
                    "out_time_us" => {
                        if let Ok(us) = value.trim().parse::<i64>() {
                            out_time_secs = (us.max(0) as f64) / 1_000_000.0;
                        }
                    }
                    "progress" if matches!(value.trim(), "continue" | "end") => {
                        let percent = if total > 0 {
                            ((frames_done as f64 / total as f64) * 100.0).clamp(0.0, 100.0)
                        } else {
                            0.0
                        };
                        let eta = if total_duration > 0.0 && percent < 100.0 {
                            Some((total_duration - out_time_secs).max(0.0).ceil() as u64)
                        } else {
                            None
                        };
                        on_progress(ConvertProgress {
                            frames_done,
                            total_frames: total,
                            percent,
                            eta_seconds: eta,
                        });
                    }
                    _ => {}
                }
            }
        }
    }

    // Wait for the child. A cancel token can have killed it already.
    let status = child
        .wait()
        .map_err(|e| format!("Could not wait for {ffmpeg}: {e}"))?;
    if let Ok(mut guard) = cancel.pid.lock() {
        *guard = None;
    }
    let elapsed = started.elapsed().as_secs_f64();

    if cancel.is_cancelled() {
        let _ = std::fs::remove_file(&cfg.output_path);
        return Ok(ConvertOutcome {
            status: ConvertOutcomeStatus::Canceled,
            frames_done,
            elapsed_seconds: elapsed,
            output_path: PathBuf::from(&cfg.output_path),
        });
    }

    if !status.success() {
        let mut stderr = String::new();
        if let Some(mut pipe) = child.stderr.take() {
            use std::io::Read;
            let mut buf = String::new();
            let _ = pipe.read_to_string(&mut buf);
            stderr = buf;
        }
        let tail = stderr.trim();
        let detail = if tail.is_empty() {
            format!("ffmpeg exited with {status}")
        } else {
            format!(
                "ffmpeg exited with {status}: {}",
                tail.lines().rev().take(4).collect::<Vec<_>>().join(" | ")
            )
        };
        return Err(detail);
    }

    let final_frames = if frames_done > 0 { frames_done } else { total };
    on_progress(ConvertProgress {
        frames_done: final_frames,
        total_frames: total,
        percent: 100.0,
        eta_seconds: Some(0),
    });
    Ok(ConvertOutcome {
        status: ConvertOutcomeStatus::Completed,
        frames_done: final_frames,
        elapsed_seconds: elapsed,
        output_path: PathBuf::from(&cfg.output_path),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printf_conversion_handles_hash_patterns() {
        assert_eq!(to_printf_pattern("frame_####.png"), "frame_%04d.png");
        assert_eq!(to_printf_pattern("shot_#####.exr"), "shot_%05d.exr");
        assert_eq!(to_printf_pattern("already_%03d.png"), "already_%03d.png");
    }

    #[test]
    fn args_choose_the_preset_encoder() {
        let base = ConvertJobConfig {
            input_dir: "/in".into(),
            input_pattern: "f_####.png".into(),
            start_number: 1,
            frame_count: 10,
            fps: 24.0,
            preset: ConvertPreset::Mp4H264,
            quality: 20,
            output_path: "/out/a.mp4".into(),
        };
        let h264 = build_ffmpeg_args(&base).join(" ");
        assert!(h264.contains("-c:v libx264"));
        assert!(h264.contains("-crf 20"));
        // Path joining differs on Windows (backslashes); compare the same join.
        let input = Path::new("/in")
            .join("f_%04d.png")
            .to_string_lossy()
            .to_string();
        assert!(h264.contains(&format!("-i {input}")), "{h264}");
        assert!(h264.contains("-progress pipe:1"));

        let h265 = build_ffmpeg_args(&ConvertJobConfig {
            preset: ConvertPreset::Mp4H265,
            output_path: "/out/a.mp4".into(),
            ..base.clone()
        })
        .join(" ");
        assert!(h265.contains("libx265"));

        let prores = build_ffmpeg_args(&ConvertJobConfig {
            preset: ConvertPreset::ProRes,
            output_path: "/out/a.mov".into(),
            ..base.clone()
        })
        .join(" ");
        assert!(prores.contains("prores_ks"));

        let webm = build_ffmpeg_args(&ConvertJobConfig {
            preset: ConvertPreset::WebM,
            output_path: "/out/a.webm".into(),
            ..base.clone()
        })
        .join(" ");
        assert!(webm.contains("libvpx-vp9"));

        let proxy = build_ffmpeg_args(&ConvertJobConfig {
            preset: ConvertPreset::Proxy,
            output_path: "/out/p.mp4".into(),
            ..base.clone()
        })
        .join(" ");
        assert!(proxy.contains("libx264"));
        assert!(proxy.contains("-g 1"));
        assert!(proxy.contains("min(1280,iw)"));
    }

    #[test]
    fn preset_ids_round_trip() {
        for p in ConvertPreset::ALL {
            assert_eq!(ConvertPreset::from_id(p.id()), Some(p));
            assert!(!p.label().is_empty());
        }
    }

    #[test]
    fn detects_a_numbered_ppm_sequence() {
        let dir = tempfile::tempdir().unwrap();
        for n in 1..=3 {
            std::fs::write(
                dir.path().join(format!("frame_{n:04}.ppm")),
                b"P6 1 1 255\n",
            )
            .unwrap();
        }
        std::fs::write(dir.path().join("notes.txt"), b"x").unwrap();
        let seq = detect_sequence(dir.path()).expect("sequence");
        assert_eq!(seq.pattern, "frame_%04d.ppm");
        assert_eq!(seq.start_number, 1);
        assert_eq!(seq.frame_count, 3);
    }

    #[test]
    fn install_command_names_a_package_manager_command() {
        let cmd = ffmpeg_install_command();
        assert!(
            cmd.contains("ffmpeg")
                && (cmd.contains("pacman")
                    || cmd.contains("apt")
                    || cmd.contains("dnf")
                    || cmd.contains("zypper")
                    || cmd.contains("install")),
            "install hint: {cmd}"
        );
    }
}
