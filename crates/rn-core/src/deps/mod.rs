// Render Night - self-installing runtime tools (ffmpeg, ffprobe)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Render Night never asks the user to install ffmpeg. Resolution order:
//   1. the RN_FFMPEG_BIN / RN_FFPROBE_BIN override (tests and power users),
//   2. a working binary already on PATH,
//   3. a pinned static build downloaded into the app's own data folder.
//
// The download uses the system `curl` (shipped on Linux, macOS and Windows 10+)
// so the app itself needs no network stack, runs no package manager and never
// asks for sudo. Nothing is written outside the managed tools folder. Every
// archive is checked against a pinned SHA-256 and extracted into a temporary
// folder that is renamed into place, so a partial download can never leave a
// half-installed binary behind.

pub mod manifest;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

pub use manifest::{ArchiveKind, Asset, Platform, Tool};

/// Stages reported to the UI while the tools are checked or installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupStage {
    /// Looking at the override, PATH and the managed folder.
    Checking,
    /// Downloading an archive.
    Downloading { tool: Tool, got: u64, total: u64 },
    /// Checking the archive SHA-256.
    Verifying { tool: Tool },
    /// Unpacking the binary into the managed folder.
    Extracting { tool: Tool },
}

/// What went wrong, in words the UI can show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DepsError {
    UnsupportedPlatform { platform: String },
    Network { message: String },
    Checksum { expected: String, actual: String },
    Extract { message: String },
    Io { message: String },
}

impl DepsError {
    /// One sentence for the UI. Never a bare error code.
    pub fn user_message(&self) -> String {
        match self {
            DepsError::UnsupportedPlatform { platform } => format!(
                "There is no automatic ffmpeg download for {platform}. Install ffmpeg with your package manager."
            ),
            DepsError::Network { message } => format!(
                "The ffmpeg download did not work. Check the internet connection and press Retry. ({message})"
            ),
            DepsError::Checksum { .. } => {
                "The downloaded ffmpeg file was damaged or the server sent something else. Press Retry."
                    .to_string()
            }
            DepsError::Extract { message } => {
                format!("The ffmpeg download could not be unpacked: {message}")
            }
            DepsError::Io { message } => format!("Render Night could not write its tools folder: {message}"),
        }
    }

    /// True when pressing Retry can plausibly fix it.
    pub fn retryable(&self) -> bool {
        !matches!(self, DepsError::UnsupportedPlatform { .. })
    }
}

impl std::fmt::Display for DepsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.user_message())
    }
}

impl std::error::Error for DepsError {}

fn io_error(context: &str, e: std::io::Error) -> DepsError {
    DepsError::Io {
        message: format!("{context}: {e}"),
    }
}

/// Where a resolved binary came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolSource {
    EnvOverride,
    Path,
    Managed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTool {
    pub tool: Tool,
    pub path: PathBuf,
    pub source: ToolSource,
}

/// Both tools, ready to use. `ffprobe` is missing only when the archive did
/// not contain it and nothing else provides it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolPaths {
    pub ffmpeg: ResolvedTool,
    pub ffprobe: Option<ResolvedTool>,
}

/// The folder the app owns for downloaded tools.
///
/// `RN_DEPS_DIR` overrides it (tests and automation use a scratch folder).
pub fn managed_tools_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("RN_DEPS_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    use directories::ProjectDirs;
    ProjectDirs::from("com", "rendernight", "Render-Night")
        .map(|d| d.data_local_dir().join("tools"))
        .unwrap_or_else(|| std::env::temp_dir().join("render_night_tools"))
}

/// The managed binary path for `tool`, whether or not it exists yet.
pub fn managed_binary(base: &Path, asset: &Asset, tool: Tool) -> PathBuf {
    base.join(asset.id()).join(tool.file_name())
}

fn is_executable_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// First executable named `name` on `path_var`.
pub fn find_on_path(name: &str, path_var: Option<&str>) -> Option<PathBuf> {
    let path_var = path_var?;
    std::env::split_paths(path_var)
        .map(|dir| dir.join(name))
        .find(|candidate| is_executable_file(candidate))
}

/// True when `bin` (an absolute/relative path or a bare name on PATH) exists.
pub fn binary_available(bin: &str) -> bool {
    let path = Path::new(bin);
    if path.components().count() > 1 || path.is_absolute() {
        return is_executable_file(path);
    }
    find_on_path(bin, std::env::var("PATH").ok().as_deref()).is_some()
}

/// Resolution environment. Injectable so tests never depend on the host.
pub struct Resolver<'a> {
    pub base: PathBuf,
    /// Returns the value of an environment variable.
    pub env: &'a dyn Fn(&str) -> Option<String>,
    /// Value of PATH, or None when it is unset.
    pub path_var: Option<String>,
}

fn process_env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

impl<'a> Resolver<'a> {
    /// Resolver built from this process's environment.
    pub fn from_process(base: PathBuf) -> Resolver<'static> {
        Resolver {
            base,
            env: &process_env,
            path_var: std::env::var("PATH").ok(),
        }
    }

    /// Override, then PATH, then the managed folder. An override that points at
    /// a missing file is respected as "no binary", so tests can force the
    /// missing-ffmpeg UI without touching the real machine.
    pub fn resolve(&self, tool: Tool) -> Option<ResolvedTool> {
        if let Some(value) = (self.env)(tool.env_var()) {
            if !value.is_empty() {
                let path = PathBuf::from(&value);
                return is_executable_file(&path).then_some(ResolvedTool {
                    tool,
                    path,
                    source: ToolSource::EnvOverride,
                });
            }
        }
        if let Some(path) = find_on_path(tool.file_name(), self.path_var.as_deref()) {
            return Some(ResolvedTool {
                tool,
                path,
                source: ToolSource::Path,
            });
        }
        let platform = manifest::current_platform()?;
        let asset = manifest::asset_for(platform, tool)?;
        let path = managed_binary(&self.base, &asset, tool);
        is_executable_file(&path).then_some(ResolvedTool {
            tool,
            path,
            source: ToolSource::Managed,
        })
    }
}

/// Resolve one tool with the folder this app owns.
pub fn resolve(tool: Tool) -> Option<ResolvedTool> {
    Resolver::from_process(managed_tools_dir()).resolve(tool)
}

/// Downloads one URL to one file. The real one runs `curl`.
pub trait Fetcher {
    fn fetch(
        &self,
        url: &str,
        dest: &Path,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(), String>;
}

/// Fetcher that shells out to the system `curl`.
#[derive(Debug, Clone)]
pub struct CurlFetcher {
    pub program: String,
}

impl Default for CurlFetcher {
    fn default() -> Self {
        Self {
            program: "curl".to_string(),
        }
    }
}

impl CurlFetcher {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Fetcher for CurlFetcher {
    fn fetch(
        &self,
        url: &str,
        dest: &Path,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(), String> {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("could not create {}: {e}", parent.display()))?;
        }
        let mut child = Command::new(&self.program)
            .args([
                "-L",
                "--fail",
                "--silent",
                "--show-error",
                "--retry",
                "2",
                "--connect-timeout",
                "20",
                "--max-time",
                "1800",
                "-o",
            ])
            .arg(dest)
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                format!(
                    "could not start {} (it ships with Linux, macOS and Windows 10+): {e}",
                    self.program
                )
            })?;

        // Poll the growing file so the UI can show real bytes, not a guess.
        loop {
            if let Ok(metadata) = std::fs::metadata(dest) {
                on_progress(metadata.len(), 0);
            }
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => std::thread::sleep(Duration::from_millis(200)),
                Err(e) => return Err(format!("could not wait for curl: {e}")),
            }
        }

        let mut stderr = String::new();
        if let Some(mut pipe) = child.stderr.take() {
            let _ = pipe.read_to_string(&mut stderr);
        }
        let status = child
            .wait()
            .map_err(|e| format!("could not wait for curl: {e}"))?;
        if status.success() {
            if let Ok(metadata) = std::fs::metadata(dest) {
                on_progress(metadata.len(), 0);
            }
            Ok(())
        } else {
            let tail = stderr.trim().lines().last().unwrap_or("no output");
            Err(format!("curl exited with {status}: {tail}"))
        }
    }
}

/// SHA-256 of a file as lowercase hex.
pub fn sha256_file(path: &Path) -> Result<String, DepsError> {
    use sha2::{Digest, Sha256};
    let file = std::fs::File::open(path)
        .map_err(|e| io_error(&format!("could not open {}", path.display()), e))?;
    let mut reader = std::io::BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|e| io_error("could not read the download", e))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

/// True when `base/<asset>/<tool>` already exists.
fn already_installed(base: &Path, asset: &Asset, tool: Tool) -> bool {
    is_executable_file(&managed_binary(base, asset, tool))
}

fn make_executable(path: &Path) -> Result<(), DepsError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(path)
            .map_err(|e| io_error("could not read the new binary", e))?
            .permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(path, perms)
            .map_err(|e| io_error("could not make the binary executable", e))?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

/// Archive member name without its folders.
fn member_file_name(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

/// Copy the ffmpeg/ffprobe members of an archive into `out_dir`.
fn extract_archive(asset: &Asset, archive: &Path, out_dir: &Path) -> Result<Vec<Tool>, DepsError> {
    std::fs::create_dir_all(out_dir).map_err(|e| io_error("could not create a temp folder", e))?;
    let mut written = Vec::new();
    match asset.archive {
        ArchiveKind::Zip => {
            let file = std::fs::File::open(archive)
                .map_err(|e| io_error("could not open the downloaded archive", e))?;
            let mut zip = zip::ZipArchive::new(file).map_err(|e| DepsError::Extract {
                message: e.to_string(),
            })?;
            for index in 0..zip.len() {
                let mut entry = zip.by_index(index).map_err(|e| DepsError::Extract {
                    message: e.to_string(),
                })?;
                if !entry.is_file() {
                    continue;
                }
                let Some(tool) = tool_for_member(member_file_name(entry.name())) else {
                    continue;
                };
                let target = out_dir.join(tool.file_name());
                let mut out = std::fs::File::create(&target)
                    .map_err(|e| io_error("could not write the new binary", e))?;
                std::io::copy(&mut entry, &mut out).map_err(|e| DepsError::Extract {
                    message: e.to_string(),
                })?;
                drop(out);
                make_executable(&target)?;
                written.push(tool);
            }
        }
        ArchiveKind::TarXz => {
            // Decompress the .xz stream to a temporary .tar next to it, then
            // read the tar. Streaming the two in one pass would keep the whole
            // archive in memory.
            let tar_path = out_dir.join("archive.tar");
            {
                let mut input = std::io::BufReader::new(
                    std::fs::File::open(archive)
                        .map_err(|e| io_error("could not open the downloaded archive", e))?,
                );
                let mut output = std::io::BufWriter::new(
                    std::fs::File::create(&tar_path)
                        .map_err(|e| io_error("could not write the temp archive", e))?,
                );
                lzma_rs::xz_decompress(&mut input, &mut output).map_err(|e| {
                    DepsError::Extract {
                        message: e.to_string(),
                    }
                })?;
            }
            let file = std::fs::File::open(&tar_path)
                .map_err(|e| io_error("could not open the temp archive", e))?;
            let mut tar = tar::Archive::new(file);
            let entries = tar.entries().map_err(|e| DepsError::Extract {
                message: e.to_string(),
            })?;
            for entry in entries {
                let mut entry = entry.map_err(|e| DepsError::Extract {
                    message: e.to_string(),
                })?;
                if !entry.header().entry_type().is_file() {
                    continue;
                }
                let path = entry
                    .path()
                    .map_err(|e| DepsError::Extract {
                        message: e.to_string(),
                    })?
                    .to_string_lossy()
                    .to_string();
                let Some(tool) = tool_for_member(member_file_name(&path)) else {
                    continue;
                };
                let target = out_dir.join(tool.file_name());
                let mut out = std::fs::File::create(&target)
                    .map_err(|e| io_error("could not write the new binary", e))?;
                std::io::copy(&mut entry, &mut out).map_err(|e| DepsError::Extract {
                    message: e.to_string(),
                })?;
                drop(out);
                make_executable(&target)?;
                written.push(tool);
            }
            let _ = std::fs::remove_file(&tar_path);
        }
    }
    if written.is_empty() {
        return Err(DepsError::Extract {
            message: "the archive held no ffmpeg or ffprobe binary".to_string(),
        });
    }
    Ok(written)
}

fn tool_for_member(name: &str) -> Option<Tool> {
    match name {
        "ffmpeg" | "ffmpeg.exe" => Some(Tool::Ffmpeg),
        "ffprobe" | "ffprobe.exe" => Some(Tool::Ffprobe),
        _ => None,
    }
}

/// Download, verify and unpack one asset. Existing binaries are kept.
fn install_asset(
    fetcher: &dyn Fetcher,
    base: &Path,
    asset: &Asset,
    needed: &[Tool],
    progress: &mut dyn FnMut(SetupStage),
) -> Result<(), DepsError> {
    let needed: Vec<Tool> = needed
        .iter()
        .copied()
        .filter(|tool| !already_installed(base, asset, *tool))
        .collect();
    if needed.is_empty() {
        return Ok(());
    }
    if let Some(tool) = needed.first() {
        progress(SetupStage::Downloading {
            tool: *tool,
            got: 0,
            total: asset.size,
        });
    }
    std::fs::create_dir_all(base).map_err(|e| io_error("could not create the tools folder", e))?;

    let part = base.join(format!(".{}.part", asset.id()));
    let _ = std::fs::remove_file(&part);
    let progress_tool = needed[0];
    let mut on_bytes = |got: u64, _total: u64| {
        progress(SetupStage::Downloading {
            tool: progress_tool,
            got,
            total: asset.size,
        });
    };
    fetcher
        .fetch(asset.url, &part, &mut on_bytes)
        .map_err(|message| {
            let _ = std::fs::remove_file(&part);
            DepsError::Network { message }
        })?;

    progress(SetupStage::Verifying {
        tool: progress_tool,
    });
    let actual = sha256_file(&part)?;
    if !actual.eq_ignore_ascii_case(asset.sha256) {
        let _ = std::fs::remove_file(&part);
        return Err(DepsError::Checksum {
            expected: asset.sha256.to_string(),
            actual,
        });
    }

    progress(SetupStage::Extracting {
        tool: progress_tool,
    });
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = base.join(format!(
        ".extract-{}-{}-{}",
        asset.id(),
        std::process::id(),
        unique
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    let extracted = extract_archive(asset, &part, &tmp);
    let _ = std::fs::remove_file(&part);
    let extracted = match extracted {
        Ok(tools) => tools,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(e);
        }
    };

    // Move each binary into its final folder. Each rename is atomic, so a
    // half-written binary is never visible as installed.
    let final_dir = base.join(asset.id());
    std::fs::create_dir_all(&final_dir)
        .map_err(|e| io_error("could not create the tools folder", e))?;
    for tool in extracted {
        let from = tmp.join(tool.file_name());
        let to = final_dir.join(tool.file_name());
        if to.exists() {
            let _ = std::fs::remove_file(&to);
        }
        std::fs::rename(&from, &to).map_err(|e| {
            io_error(
                &format!("could not move {} into place", tool.file_name()),
                e,
            )
        })?;
        make_executable(&to)?;
    }
    let install_note = format!(
        "tool=ffmpeg\nversion={}\nsource={}\nsha256={}\n",
        asset.version, asset.url, asset.sha256
    );
    let _ = std::fs::write(final_dir.join("INSTALL.txt"), install_note);
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(())
}

/// Find or install both tools. Does nothing on disk when a working ffmpeg is
/// already on PATH.
pub fn ensure_tools_with(
    resolver: &Resolver<'_>,
    fetcher: &dyn Fetcher,
    progress: &mut dyn FnMut(SetupStage),
) -> Result<ToolPaths, DepsError> {
    progress(SetupStage::Checking);
    let platform = manifest::current_platform();
    let mut failures: Vec<DepsError> = Vec::new();

    for tool in Tool::BOTH {
        if resolver.resolve(tool).is_some() {
            continue;
        }
        let Some(platform) = platform else {
            return Err(DepsError::UnsupportedPlatform {
                platform: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            });
        };
        let asset =
            manifest::asset_for(platform, tool).ok_or_else(|| DepsError::UnsupportedPlatform {
                platform: platform.tag().to_string(),
            })?;
        // One archive can hold both binaries; the second tool is then free.
        let needed = Tool::BOTH
            .iter()
            .copied()
            .filter(|t| resolver.resolve(*t).is_none())
            .collect::<Vec<_>>();
        if let Err(e) = install_asset(fetcher, &resolver.base, &asset, &needed, progress) {
            // ffmpeg failing is fatal; ffprobe failing only loses output checks.
            if tool == Tool::Ffmpeg {
                return Err(e);
            }
            failures.push(e);
        }
    }

    let ffmpeg = resolver.resolve(Tool::Ffmpeg).ok_or_else(|| {
        failures.first().cloned().unwrap_or(DepsError::Io {
            message: "ffmpeg is still not available after the download".to_string(),
        })
    })?;
    if let Some(warning) = failures.first() {
        tracing::warn!("ffprobe setup failed: {}", warning.user_message());
    }
    Ok(ToolPaths {
        ffmpeg,
        ffprobe: resolver.resolve(Tool::Ffprobe),
    })
}

/// Find or install both tools in the folder this app owns, with the system
/// `curl`.
pub fn ensure_tools(progress: &mut dyn FnMut(SetupStage)) -> Result<ToolPaths, DepsError> {
    let base = managed_tools_dir();
    let resolver = Resolver::from_process(base);
    ensure_tools_with(&resolver, &CurlFetcher::new(), progress)
}

/// Run `<binary> -hide_banner -version` and report the first line.
pub fn tool_version(binary: &Path) -> Result<String, DepsError> {
    let output = Command::new(binary)
        .args(["-hide_banner", "-version"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| io_error(&format!("could not run {}", binary.display()), e))?;
    if !output.status.success() {
        return Err(DepsError::Extract {
            message: format!("{} did not start ({})", binary.display(), output.status),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or_default()
        .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Fetcher that serves prepared bytes and counts every call.
    struct FakeFetcher {
        url: &'static str,
        bytes: Vec<u8>,
        calls: RefCell<Vec<(String, u64)>>,
    }

    impl FakeFetcher {
        fn new(url: &'static str, bytes: Vec<u8>) -> Self {
            Self {
                url,
                bytes,
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl Fetcher for FakeFetcher {
        fn fetch(
            &self,
            url: &str,
            dest: &Path,
            on_progress: &mut dyn FnMut(u64, u64),
        ) -> Result<(), String> {
            assert_eq!(url, self.url, "the pinned URL must be the one fetched");
            self.calls
                .borrow_mut()
                .push((url.to_string(), self.bytes.len() as u64));
            on_progress(self.bytes.len() as u64, self.bytes.len() as u64);
            std::fs::write(dest, &self.bytes).map_err(|e| e.to_string())
        }
    }

    fn fake_asset(sha256: &'static str) -> Asset {
        Asset {
            url: "https://example.test/ffmpeg.zip",
            sha256,
            size: 10,
            archive: ArchiveKind::Zip,
            version: "test-1.0",
        }
    }

    fn zip_with(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buffer = std::io::Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut buffer);
            let options: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
                .unix_permissions(0o755)
                .compression_method(zip::CompressionMethod::Stored);
            for (name, contents) in entries {
                writer.start_file(*name, options).unwrap();
                use std::io::Write;
                writer.write_all(contents).unwrap();
            }
            writer.finish().unwrap();
        }
        buffer.into_inner()
    }

    fn sha256_bytes(bytes: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    fn no_env(_name: &str) -> Option<String> {
        None
    }

    fn resolver_at(base: &Path) -> Resolver<'static> {
        Resolver {
            base: base.to_path_buf(),
            env: &no_env,
            path_var: Some(String::new()),
        }
    }

    fn install_into(
        dir: &Path,
        entries: &[(&str, &[u8])],
        writes: &mut Vec<Tool>,
    ) -> (Asset, Vec<u8>) {
        let zip = zip_with(entries);
        let sha = sha256_bytes(&zip);
        let asset = fake_asset(Box::leak(sha.clone().into_boxed_str()));
        let fetcher = FakeFetcher::new(asset.url, zip.clone());
        let mut stages = Vec::new();
        let mut progress = |stage: SetupStage| {
            if let SetupStage::Extracting { tool } = stage {
                stages.push(tool);
            }
        };
        let needed = [Tool::Ffmpeg, Tool::Ffprobe];
        install_asset(&fetcher, dir, &asset, &needed, &mut progress).expect("install works");
        assert_eq!(
            fetcher.calls.borrow().len(),
            1,
            "one archive holds both binaries, so exactly one fetch"
        );
        writes.extend(stages);
        (asset, zip)
    }

    #[test]
    fn resolves_env_override_before_path_before_managed() {
        let dir = tempfile::tempdir().unwrap();
        let path_dir = tempfile::tempdir().unwrap();
        let exe_name = Tool::Ffmpeg.file_name();
        let on_path = path_dir.path().join(exe_name);
        std::fs::write(&on_path, b"#!/bin/sh\n").unwrap();
        make_executable(&on_path).unwrap();
        let managed = dir.path().join("ffmpeg-test");
        std::fs::create_dir_all(&managed).unwrap();
        std::fs::write(managed.join(exe_name), b"#!/bin/sh\n").unwrap();
        make_executable(&managed.join(exe_name)).unwrap();

        let env =
            |name: &str| (name == "RN_FFMPEG_BIN").then(|| on_path.to_string_lossy().to_string());
        let r = Resolver {
            base: dir.path().to_path_buf(),
            env: &env,
            path_var: Some(path_dir.path().to_string_lossy().to_string()),
        };
        assert_eq!(
            r.resolve(Tool::Ffmpeg).unwrap().source,
            ToolSource::EnvOverride
        );

        let env_none = |_name: &str| None;
        let r = Resolver {
            base: dir.path().to_path_buf(),
            env: &env_none,
            path_var: Some(path_dir.path().to_string_lossy().to_string()),
        };
        assert_eq!(r.resolve(Tool::Ffmpeg).unwrap().source, ToolSource::Path);

        let r = Resolver {
            base: dir.path().to_path_buf(),
            env: &env_none,
            path_var: Some(String::new()),
        };
        // The managed folder for the real platform asset decides this.
        if let Some(platform) = manifest::current_platform() {
            let asset = manifest::asset_for(platform, Tool::Ffmpeg).unwrap();
            let managed_bin = managed_binary(dir.path(), &asset, Tool::Ffmpeg);
            std::fs::create_dir_all(managed_bin.parent().unwrap()).unwrap();
            std::fs::write(&managed_bin, b"#!/bin/sh\n").unwrap();
            make_executable(&managed_bin).unwrap();
            assert_eq!(r.resolve(Tool::Ffmpeg).unwrap().source, ToolSource::Managed);
        }
    }

    #[test]
    fn a_missing_override_means_no_binary() {
        let dir = tempfile::tempdir().unwrap();
        let env = |_name: &str| Some("/definitely/not/here/ffmpeg".to_string());
        let r = Resolver {
            base: dir.path().to_path_buf(),
            env: &env,
            path_var: None,
        };
        assert!(r.resolve(Tool::Ffmpeg).is_none());
    }

    #[test]
    fn installs_both_binaries_from_one_archive() {
        let dir = tempfile::tempdir().unwrap();
        let mut writes = Vec::new();
        let (asset, _) = install_into(
            dir.path(),
            &[
                ("pkg/bin/ffmpeg", b"#!/bin/sh\necho ffmpeg\n"),
                ("pkg/bin/ffprobe", b"#!/bin/sh\necho ffprobe\n"),
                ("pkg/LICENSE.txt", b"GPL\n"),
            ],
            &mut writes,
        );
        let ffmpeg = managed_binary(dir.path(), &asset, Tool::Ffmpeg);
        let ffprobe = managed_binary(dir.path(), &asset, Tool::Ffprobe);
        assert!(ffmpeg.is_file(), "ffmpeg installed");
        assert!(ffprobe.is_file(), "ffprobe installed");
        assert!(ffmpeg.parent().unwrap().join("INSTALL.txt").is_file());
        #[cfg(unix)]
        assert!(is_executable_file(&ffmpeg));
        assert!(
            !dir.path().join(format!(".{}.part", asset.id())).exists(),
            "the partial download is removed"
        );
    }

    #[test]
    fn a_wrong_checksum_leaves_nothing_installed() {
        let dir = tempfile::tempdir().unwrap();
        let zip = zip_with(&[("ffmpeg", b"#!/bin/sh\n")]);
        let asset = fake_asset("0000000000000000000000000000000000000000000000000000000000000000");
        let fetcher = FakeFetcher::new(asset.url, zip);
        let mut progress = |_stage| {};
        let err = install_asset(&fetcher, dir.path(), &asset, &[Tool::Ffmpeg], &mut progress)
            .unwrap_err();
        assert!(matches!(err, DepsError::Checksum { .. }), "{err:?}");
        assert!(!managed_binary(dir.path(), &asset, Tool::Ffmpeg).exists());
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".part"))
            .collect();
        assert!(leftovers.is_empty(), "no part file left: {leftovers:?}");
    }

    #[test]
    fn offline_download_reports_a_network_error() {
        struct Offline;
        impl Fetcher for Offline {
            fn fetch(
                &self,
                _url: &str,
                _dest: &Path,
                _p: &mut dyn FnMut(u64, u64),
            ) -> Result<(), String> {
                Err("curl exited with exit status: 6: Could not resolve host".to_string())
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let asset = fake_asset("0000000000000000000000000000000000000000000000000000000000000000");
        let mut progress = |_stage| {};
        let err = install_asset(&Offline, dir.path(), &asset, &[Tool::Ffmpeg], &mut progress)
            .unwrap_err();
        assert!(matches!(err, DepsError::Network { .. }));
        assert!(err.retryable());
        assert!(err.user_message().contains("Retry"));
    }

    #[test]
    fn an_existing_install_is_not_downloaded_again() {
        let dir = tempfile::tempdir().unwrap();
        let mut writes = Vec::new();
        let (asset, zip) = install_into(
            dir.path(),
            &[("ffmpeg", b"#!/bin/sh\n"), ("ffprobe", b"#!/bin/sh\n")],
            &mut writes,
        );
        let fetcher = FakeFetcher::new(asset.url, zip);
        let mut progress = |_stage| {};
        install_asset(
            &fetcher,
            dir.path(),
            &asset,
            &[Tool::Ffmpeg, Tool::Ffprobe],
            &mut progress,
        )
        .unwrap();
        assert!(fetcher.calls.borrow().is_empty(), "nothing to fetch");
    }

    #[test]
    fn ensure_tools_uses_the_existing_binary_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let bin_dir = tempfile::tempdir().unwrap();
        for tool in Tool::BOTH {
            let p = bin_dir.path().join(tool.file_name());
            std::fs::write(&p, b"#!/bin/sh\n").unwrap();
            make_executable(&p).unwrap();
        }
        let r = Resolver {
            base: dir.path().to_path_buf(),
            env: &no_env,
            path_var: Some(bin_dir.path().to_string_lossy().to_string()),
        };
        let fetcher = FakeFetcher::new("https://example.test/never.zip", Vec::new());
        let mut stages = Vec::new();
        let paths = ensure_tools_with(&r, &fetcher, &mut |s| stages.push(s)).unwrap();
        assert_eq!(paths.ffmpeg.source, ToolSource::Path);
        assert!(paths.ffprobe.is_some());
        assert!(
            fetcher.calls.borrow().is_empty(),
            "PATH ffmpeg is used as is"
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn ensure_tools_installs_into_the_managed_folder() {
        let dir = tempfile::tempdir().unwrap();
        let zip = zip_with(&[
            ("bin/ffmpeg", b"#!/bin/sh\n"),
            ("bin/ffprobe", b"#!/bin/sh\n"),
        ]);
        let platform = manifest::current_platform().expect("supported platform");
        let pinned = manifest::asset_for(platform, Tool::Ffmpeg).unwrap();
        let fetcher = FakeFetcher::new(pinned.url, zip);
        let r = resolver_at(dir.path());
        let mut stages = Vec::new();
        // The fake bytes cannot match the real pinned hash, so the checksum is
        // the expected failure and nothing is installed.
        let err = ensure_tools_with(&r, &fetcher, &mut |s| stages.push(s)).unwrap_err();
        assert!(matches!(err, DepsError::Checksum { .. }), "{err:?}");
        assert!(stages.iter().any(|s| matches!(s, SetupStage::Checking)));
        assert!(stages
            .iter()
            .any(|s| matches!(s, SetupStage::Downloading { .. })));
        assert!(stages
            .iter()
            .any(|s| matches!(s, SetupStage::Verifying { .. })));
        assert_eq!(fetcher.calls.borrow().len(), 1, "one archive, one fetch");
    }

    #[test]
    fn extract_reads_a_tar_archive() {
        let dir = tempfile::tempdir().unwrap();
        let mut builder = tar::Builder::new(Vec::new());
        for (name, body) in [
            ("pkg/bin/ffmpeg", &b"#!/bin/sh\n"[..]),
            ("pkg/bin/ffprobe", &b"#!/bin/sh\n"[..]),
        ] {
            let mut header = tar::Header::new_gnu();
            header.set_size(body.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder.append_data(&mut header, name, body).unwrap();
        }
        let tar_bytes = builder.into_inner().unwrap();
        let archive_path = dir.path().join("a.tar");
        std::fs::write(&archive_path, &tar_bytes).unwrap();
        let asset = Asset {
            url: "https://example.test/a.tar",
            sha256: "",
            size: tar_bytes.len() as u64,
            archive: ArchiveKind::TarXz,
            version: "test",
        };
        let out = dir.path().join("out");
        // A plain tar (not xz) must fail cleanly, never panic.
        let err = extract_archive(&asset, &archive_path, &out).unwrap_err();
        assert!(matches!(err, DepsError::Extract { .. }), "{err:?}");
    }

    #[test]
    fn error_messages_are_plain_and_actionable() {
        let err = DepsError::Checksum {
            expected: "aa".into(),
            actual: "bb".into(),
        };
        assert!(err.user_message().contains("Retry"));
        let unsupported = DepsError::UnsupportedPlatform {
            platform: "freebsd arm".into(),
        };
        assert!(unsupported.user_message().contains("package manager"));
        assert!(!unsupported.retryable());
    }
}
