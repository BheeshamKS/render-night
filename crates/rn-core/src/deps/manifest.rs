// Render Night - pinned static ffmpeg/ffprobe downloads
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The app fetches its own ffmpeg and ffprobe so the user never installs
// anything. Every asset below is a fixed URL with a fixed SHA-256, so a
// download either matches exactly or is rejected. Nothing here is a rolling
// "latest" link: a rolling link cannot carry a checksum.
//
// Licences: BtbN GPL builds (x264/x265 included), evermeet and martin-riedl
// static builds. See docs/LICENSES.md for the ffmpeg licence note.

/// One binary the converter needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Ffmpeg,
    Ffprobe,
}

impl Tool {
    /// File name of the binary on this platform.
    pub fn file_name(self) -> &'static str {
        #[cfg(windows)]
        {
            match self {
                Tool::Ffmpeg => "ffmpeg.exe",
                Tool::Ffprobe => "ffprobe.exe",
            }
        }
        #[cfg(not(windows))]
        {
            match self {
                Tool::Ffmpeg => "ffmpeg",
                Tool::Ffprobe => "ffprobe",
            }
        }
    }

    /// Environment variable that overrides the resolved path.
    pub fn env_var(self) -> &'static str {
        match self {
            Tool::Ffmpeg => "RN_FFMPEG_BIN",
            Tool::Ffprobe => "RN_FFPROBE_BIN",
        }
    }

    pub const BOTH: [Tool; 2] = [Tool::Ffmpeg, Tool::Ffprobe];
}

/// Platforms with a pinned static build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    LinuxX86_64,
    WindowsX86_64,
    MacosX86_64,
    MacosAarch64,
}

impl Platform {
    pub fn tag(self) -> &'static str {
        match self {
            Platform::LinuxX86_64 => "linux-x86_64",
            Platform::WindowsX86_64 => "windows-x86_64",
            Platform::MacosX86_64 => "macos-x86_64",
            Platform::MacosAarch64 => "macos-aarch64",
        }
    }
}

/// The platform this build runs on, or None when no static build is pinned.
pub fn current_platform() -> Option<Platform> {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        Some(Platform::LinuxX86_64)
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        Some(Platform::WindowsX86_64)
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        Some(Platform::MacosX86_64)
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        Some(Platform::MacosAarch64)
    }
    #[cfg(not(any(
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "macos", target_arch = "aarch64"),
    )))]
    {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveKind {
    TarXz,
    Zip,
}

/// One pinned archive.
#[derive(Debug, Clone, Copy)]
pub struct Asset {
    /// Fixed https URL of the archive.
    pub url: &'static str,
    /// Lowercase hex SHA-256 of the archive bytes.
    pub sha256: &'static str,
    /// Exact size in bytes, used for the progress bar.
    pub size: u64,
    pub archive: ArchiveKind,
    /// Version label shown in the UI and written to the install record.
    pub version: &'static str,
}

impl Asset {
    /// Folder name inside the managed tools directory.
    pub fn id(&self) -> String {
        format!("ffmpeg-{}", self.version)
    }
}

/// BtbN FFmpeg-Builds GPL static build (ffmpeg + ffprobe in one archive).
const BTBN_LINUX_URL: &str = "https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-12-23-12-40/ffmpeg-N-130592-g2f9b44c128-linux64-gpl.tar.xz";
const BTBN_WIN_URL: &str = "https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-12-23-12-40/ffmpeg-N-130592-g2f9b44c128-win64-gpl.zip";

const LINUX_X86_64: Asset = Asset {
    url: BTBN_LINUX_URL,
    sha256: "c3715cd9214e88902dc2eaedf8de000401eb9eeca73891dd08b99d14447ff393",
    size: 65_121_252,
    archive: ArchiveKind::TarXz,
    version: "linux-x86_64-n130592",
};

const WINDOWS_X86_64: Asset = Asset {
    url: BTBN_WIN_URL,
    sha256: "c45ec71589370e7a531e5159f77fc46a260ce4538cdd6e89d3133304a1fef8d1",
    size: 206_369_270,
    archive: ArchiveKind::Zip,
    version: "windows-x86_64-n130592",
};

/// evermeet.cx ships one binary per zip on macOS x86_64.
const MACOS_X86_64_FFMPEG: Asset = Asset {
    url: "https://evermeet.cx/ffmpeg/ffmpeg-9.1.zip",
    sha256: "9962f7b3c01af9ac89673c91df9ef998343a280ac0857c295e2d2a301820598a",
    size: 25_438_013,
    archive: ArchiveKind::Zip,
    version: "macos-x86_64-9.1",
};

const MACOS_X86_64_FFPROBE: Asset = Asset {
    url: "https://evermeet.cx/ffmpeg/ffprobe-9.1.zip",
    sha256: "fe81b028c213d6387a5c6b315692b3ceddcd31eb6dae55bbcae257a862573918",
    size: 26_451_133,
    archive: ArchiveKind::Zip,
    version: "macos-x86_64-9.1",
};

/// martin-riedl.de ships native arm64 macOS builds, one binary per zip.
const MACOS_AARCH64_FFMPEG: Asset = Asset {
    url: "https://ffmpeg.martin-riedl.de/download/macos/arm64/1795207104_9.1/ffmpeg.zip",
    sha256: "1f66e9a690a7f1c9e60b012379f8869c11818d1797f45b21dbb2f2564ba61ae1",
    size: 28_623_086,
    archive: ArchiveKind::Zip,
    version: "macos-aarch64-9.1",
};

const MACOS_AARCH64_FFPROBE: Asset = Asset {
    url: "https://ffmpeg.martin-riedl.de/download/macos/arm64/1795207104_9.1/ffprobe.zip",
    sha256: "6ef2df5f575042923a28537ab37adf936f28bf3e7b85de23a1447ed447ec1dbd",
    size: 28_541_295,
    archive: ArchiveKind::Zip,
    version: "macos-aarch64-9.1",
};

/// The pinned archive that provides `tool` on `platform`.
///
/// On Linux and Windows one archive holds both binaries, so the ffprobe entry
/// points at the same asset and a second download never happens.
pub fn asset_for(platform: Platform, tool: Tool) -> Option<Asset> {
    match (platform, tool) {
        (Platform::LinuxX86_64, _) => Some(LINUX_X86_64),
        (Platform::WindowsX86_64, _) => Some(WINDOWS_X86_64),
        (Platform::MacosX86_64, Tool::Ffmpeg) => Some(MACOS_X86_64_FFMPEG),
        (Platform::MacosX86_64, Tool::Ffprobe) => Some(MACOS_X86_64_FFPROBE),
        (Platform::MacosAarch64, Tool::Ffmpeg) => Some(MACOS_AARCH64_FFMPEG),
        (Platform::MacosAarch64, Tool::Ffprobe) => Some(MACOS_AARCH64_FFPROBE),
    }
}

/// Every pinned asset, for the table test and the docs check.
pub fn all_assets() -> Vec<(Platform, Tool, Asset)> {
    let mut out = Vec::new();
    for platform in [
        Platform::LinuxX86_64,
        Platform::WindowsX86_64,
        Platform::MacosX86_64,
        Platform::MacosAarch64,
    ] {
        for tool in Tool::BOTH {
            if let Some(asset) = asset_for(platform, tool) {
                out.push((platform, tool, asset));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_platform_has_a_pinned_https_asset_with_a_sha256() {
        let assets = all_assets();
        assert_eq!(assets.len(), 8, "two tools on four platforms");
        for (platform, tool, asset) in assets {
            assert!(
                asset.url.starts_with("https://"),
                "{platform:?} {tool:?} must be https: {}",
                asset.url
            );
            assert_eq!(
                asset.sha256.len(),
                64,
                "{platform:?} {tool:?} sha256 must be 64 hex chars: {}",
                asset.sha256
            );
            assert!(
                asset.sha256.chars().all(|c| c.is_ascii_hexdigit()),
                "{platform:?} {tool:?} sha256 must be hex: {}",
                asset.sha256
            );
            assert!(asset.size > 1_000_000, "a real binary is never tiny");
            assert!(asset.version.contains(platform.tag()));
        }
    }

    #[test]
    fn linux_and_windows_share_one_archive_for_both_tools() {
        for platform in [Platform::LinuxX86_64, Platform::WindowsX86_64] {
            let f = asset_for(platform, Tool::Ffmpeg).unwrap();
            let p = asset_for(platform, Tool::Ffprobe).unwrap();
            assert_eq!(f.url, p.url);
            assert_eq!(f.sha256, p.sha256);
        }
    }

    #[test]
    fn this_platform_is_known_or_explicitly_unsupported() {
        // CI runs on all three OS families, so on those this must resolve.
        if cfg!(any(
            all(target_os = "linux", target_arch = "x86_64"),
            all(target_os = "windows", target_arch = "x86_64"),
            all(target_os = "macos", target_arch = "x86_64"),
            all(target_os = "macos", target_arch = "aarch64"),
        )) {
            let platform = current_platform().expect("supported platform");
            assert!(asset_for(platform, Tool::Ffmpeg).is_some());
            assert!(asset_for(platform, Tool::Ffprobe).is_some());
        }
    }
}
