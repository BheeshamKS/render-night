// Render Night - Frame Folder Sequence Detection
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The Sequence Player is opened with a folder (native folder picker, History
// row, finished job row, Preview dock, or completion toast). This module turns
// the folder's image files into a frame pattern plus a frame range so the
// existing decode pool, read-ahead ring buffer and LRU cache get a real
// sequence to work with.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A sequence detected in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedSequence {
    pub dir: PathBuf,
    /// Pattern with one run of `#` for the frame number, e.g. `shot_####.png`.
    pub pattern: String,
    pub start: i32,
    pub end: i32,
    pub frame_count: usize,
}

const IMAGE_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "exr", "tif", "tiff", "dpx"];

/// Split a file name into (prefix, frame number, digit width, suffix, ext).
fn parse_frame_name(name: &str) -> Option<(String, i32, usize, String, String)> {
    let (stem, ext) = name.rsplit_once('.')?;
    if ext.is_empty() || !IMAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) {
        return None;
    }
    // Digits must be the last digit run in the stem, so `shot2_0001.png`
    // keeps `shot2_` as prefix and `0001` as the frame number.
    let bytes = stem.as_bytes();
    let mut end = bytes.len();
    while end > 0 && !bytes[end - 1].is_ascii_digit() {
        end -= 1;
    }
    if end == 0 {
        return None;
    }
    let mut start = end;
    while start > 0 && bytes[start - 1].is_ascii_digit() {
        start -= 1;
    }
    let digits = &stem[start..end];
    let frame: i32 = digits.parse().ok()?;
    Some((
        stem[..start].to_string(),
        frame,
        digits.len(),
        stem[end..].to_string(),
        ext.to_string(),
    ))
}

/// Build a pattern from its parts.
fn make_pattern(prefix: &str, width: usize, suffix: &str, ext: &str) -> String {
    format!("{prefix}{}{suffix}.{ext}", "#".repeat(width.max(1)))
}

/// Expand the `#` run in a pattern for one frame number.
///
/// `####` becomes `0007` for frame 7. A pattern without `#` is returned as is.
pub fn expand_frame_pattern(pattern: &str, frame: i32) -> String {
    let bytes = pattern.as_bytes();
    let Some(start) = bytes.iter().position(|&b| b == b'#') else {
        return pattern.to_string();
    };
    let mut end = start;
    while end < bytes.len() && bytes[end] == b'#' {
        end += 1;
    }
    let width = end - start;
    let number = format!("{:0width$}", frame.max(0), width = width);
    format!("{}{}{}", &pattern[..start], number, &pattern[end..])
}

/// Find the biggest image sequence in `dir`.
///
/// Files are grouped by their frame pattern (prefix, digit width, suffix and
/// extension). The group with the most frames wins; ties go to the name that
/// sorts first, so the result is deterministic.
pub fn detect_sequence(dir: &Path) -> Option<DetectedSequence> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut groups: BTreeMap<String, Vec<i32>> = BTreeMap::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some((prefix, frame, width, suffix, ext)) = parse_frame_name(name) else {
            continue;
        };
        if frame < 0 {
            continue;
        }
        let pattern = make_pattern(&prefix, width, &suffix, &ext);
        let frames = groups.entry(pattern).or_default();
        if !frames.contains(&frame) {
            frames.push(frame);
        }
    }

    let (pattern, frames) = groups.into_iter().max_by(|(pa, fa), (pb, fb)| {
        fa.len()
            .cmp(&fb.len())
            .then_with(|| pb.cmp(pa))
            .then_with(|| fb.len().cmp(&fa.len()))
    })?;
    let start = *frames.iter().min()?;
    let end = *frames.iter().max()?;
    Some(DetectedSequence {
        dir: dir.to_path_buf(),
        pattern,
        start,
        end,
        frame_count: (end - start + 1) as usize,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_frame_name_with_prefix_and_suffix() {
        let (p, f, w, s, e) = parse_frame_name("shot_0007.png").unwrap();
        assert_eq!(
            (p.as_str(), f, w, s.as_str(), e.as_str()),
            ("shot_", 7, 4, "", "png")
        );
        let (p, f, w, s, e) = parse_frame_name("shot2_00012_beauty.exr").unwrap();
        assert_eq!(
            (p.as_str(), f, w, s.as_str(), e.as_str()),
            ("shot2_", 12, 5, "_beauty", "exr")
        );
        assert!(parse_frame_name("notes.txt").is_none());
        assert!(parse_frame_name("no_digits.png").is_none());
    }

    #[test]
    fn expands_hash_runs_of_any_width() {
        assert_eq!(expand_frame_pattern("shot_####.png", 7), "shot_0007.png");
        assert_eq!(expand_frame_pattern("shot_#####.png", 7), "shot_00007.png");
        assert_eq!(expand_frame_pattern("single.png", 7), "single.png");
    }

    #[test]
    fn detects_the_largest_sequence_in_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        for n in [1, 2, 3, 5] {
            std::fs::write(dir.path().join(format!("shot_000{}.png", n)), b"x").unwrap();
        }
        // A single unrelated still must not win over the sequence.
        std::fs::write(dir.path().join("cover.png"), b"x").unwrap();

        let seq = detect_sequence(dir.path()).unwrap();
        assert_eq!(seq.pattern, "shot_####.png");
        assert_eq!((seq.start, seq.end, seq.frame_count), (1, 5, 5));
    }

    #[test]
    fn returns_none_for_a_folder_without_images() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("readme.txt"), b"x").unwrap();
        assert!(detect_sequence(dir.path()).is_none());
    }
}
