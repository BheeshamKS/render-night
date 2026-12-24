// Render Night - Format & Proxy Converter contracts
// SPDX-License-Identifier: GPL-3.0-or-later

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Output preset for the Format & Proxy Converter.
///
/// Each preset maps to one real ffmpeg encoder. A preset is offered only when
/// `ffmpeg -encoders` lists its encoder, so the UI never shows a format the
/// installed ffmpeg cannot write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConvertPreset {
    /// MP4 with H.264 (libx264).
    #[default]
    Mp4H264,
    /// MP4 with H.265 (libx265).
    Mp4H265,
    /// Apple ProRes 422 HQ in a .mov container (prores_ks).
    ProRes,
    /// WebM with VP9 (libvpx-vp9).
    WebM,
    /// Proxy: max 1280 px wide, H.264 intra-only (GOP 1), MP4.
    Proxy,
}

impl ConvertPreset {
    pub const ALL: [ConvertPreset; 5] = [
        ConvertPreset::Mp4H264,
        ConvertPreset::Mp4H265,
        ConvertPreset::ProRes,
        ConvertPreset::WebM,
        ConvertPreset::Proxy,
    ];

    /// ffmpeg encoder name this preset needs.
    pub fn encoder(self) -> &'static str {
        match self {
            ConvertPreset::Mp4H264 => "libx264",
            ConvertPreset::Mp4H265 => "libx265",
            ConvertPreset::ProRes => "prores_ks",
            ConvertPreset::WebM => "libvpx-vp9",
            ConvertPreset::Proxy => "libx264",
        }
    }

    /// Human label for the dropdown.
    pub fn label(self) -> &'static str {
        match self {
            ConvertPreset::Mp4H264 => "MP4 · H.264",
            ConvertPreset::Mp4H265 => "MP4 · H.265 (HEVC)",
            ConvertPreset::ProRes => "ProRes 422 HQ (.mov)",
            ConvertPreset::WebM => "WebM · VP9",
            ConvertPreset::Proxy => "Proxy · 1280 px H.264 intra-only",
        }
    }

    /// File extension of the output container (without the dot).
    pub fn extension(self) -> &'static str {
        match self {
            ConvertPreset::ProRes => "mov",
            ConvertPreset::WebM => "webm",
            _ => "mp4",
        }
    }

    /// Stable identifier used in history entries and logs.
    pub fn id(self) -> &'static str {
        match self {
            ConvertPreset::Mp4H264 => "mp4_h264",
            ConvertPreset::Mp4H265 => "mp4_h265",
            ConvertPreset::ProRes => "prores",
            ConvertPreset::WebM => "webm",
            ConvertPreset::Proxy => "proxy",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }
}

fn default_start_number() -> i32 {
    1
}

fn default_fps() -> f64 {
    24.0
}

fn default_quality() -> u32 {
    18
}

/// Saved diff-free configuration of one converter job.
///
/// `input_pattern` is an ffmpeg printf pattern (for example `frame_%04d.png`)
/// inside `input_dir`. `output_path` is the full path of the video to write.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConvertJobConfig {
    pub input_dir: String,
    pub input_pattern: String,
    #[serde(default = "default_start_number")]
    pub start_number: i32,
    /// Number of input frames, used for progress and ETA.
    #[serde(default)]
    pub frame_count: u32,
    #[serde(default = "default_fps")]
    pub fps: f64,
    #[serde(default)]
    pub preset: ConvertPreset,
    /// CRF / quality value (lower is better, 0-51 for the x264/x265 presets).
    #[serde(default = "default_quality")]
    pub quality: u32,
    pub output_path: String,
}

impl ConvertJobConfig {
    /// The input pattern as an absolute path ffmpeg can open.
    pub fn input_arg(&self) -> String {
        let base = std::path::Path::new(&self.input_dir);
        base.join(&self.input_pattern).to_string_lossy().to_string()
    }

    /// Output container extension implied by the preset, or from the path.
    pub fn output_extension(&self) -> String {
        std::path::Path::new(&self.output_path)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_string())
            .unwrap_or_else(|| self.preset.extension().to_string())
    }
}
