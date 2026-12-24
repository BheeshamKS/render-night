//! Sequence discovery for Quick Grade.
//!
//! Scans one folder for rendered frames, tolerant of gaps, odd file names and
//! non-ASCII names. Hidden files/folders (including `.rn-grade`) are ignored,
//! and non-image files are skipped. Frame numbers come from the trailing digit
//! run of the file stem; files without one are kept and sorted by name.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use crate::{GradeError, Result};

/// Image extensions Quick Grade treats as sequence frames (case-insensitive).
pub const FRAME_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "tif", "tiff", "exr"];

/// One frame file found by [`discover_sequence`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameEntry {
    /// Full path to the frame.
    pub path: PathBuf,
    /// File name including extension.
    pub file_name: String,
    /// Trailing frame number from the stem, when present.
    pub frame_number: Option<u64>,
}

/// Result of scanning a sequence folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveredSequence {
    /// Folder that was scanned.
    pub root: PathBuf,
    /// Frames in display order.
    pub frames: Vec<FrameEntry>,
    /// Missing frame-number ranges between the lowest and highest number,
    /// inclusive `(first_missing, last_missing)`.
    pub gaps: Vec<(u64, u64)>,
}

impl DiscoveredSequence {
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }
}

/// True when `path` has one of [`FRAME_EXTENSIONS`] (case-insensitive).
pub fn is_frame_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| FRAME_EXTENSIONS.iter().any(|e| ext.eq_ignore_ascii_case(e)))
}

/// Trailing digit run of `stem` as a frame number (`frame_0007` -> 7).
pub fn extract_frame_number(stem: &str) -> Option<u64> {
    let digits_start = stem
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_digit())
        .last()
        .map(|(i, _)| i)?;
    stem[digits_start..].parse::<u64>().ok()
}

/// Scan `root` for frame files. Missing folder or unreadable entries are errors;
/// gaps and odd names are not.
pub fn discover_sequence(root: &Path) -> Result<DiscoveredSequence> {
    let entries = std::fs::read_dir(root)?;
    let mut frames = Vec::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let Some(file_name) = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        if file_name.starts_with('.') {
            continue;
        }
        if !entry.file_type()?.is_file() || !is_frame_file(&path) {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(file_name.as_str());
        let frame_number = extract_frame_number(stem);
        frames.push(FrameEntry {
            path,
            file_name,
            frame_number,
        });
    }
    frames.sort_by(compare_frames);
    let gaps = find_gaps(&frames);
    Ok(DiscoveredSequence {
        root: root.to_path_buf(),
        frames,
        gaps,
    })
}

fn compare_frames(a: &FrameEntry, b: &FrameEntry) -> Ordering {
    match (a.frame_number, b.frame_number) {
        (Some(x), Some(y)) => x
            .cmp(&y)
            .then_with(|| natural_cmp(&a.file_name, &b.file_name)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => natural_cmp(&a.file_name, &b.file_name),
    }
}

fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.char_indices().peekable();
    let mut bi = b.char_indices().peekable();
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some((a_start, ac)), Some((b_start, bc))) => {
                if ac.is_ascii_digit() && bc.is_ascii_digit() {
                    let a_end = take_digits(a_start, &mut ai);
                    let b_end = take_digits(b_start, &mut bi);
                    let an = a[a_start..a_end].parse::<u128>().ok();
                    let bn = b[b_start..b_end].parse::<u128>().ok();
                    let ord = match (an, bn) {
                        (Some(x), Some(y)) => x.cmp(&y),
                        _ => a[a_start..a_end].cmp(&b[b_start..b_end]),
                    };
                    if ord != Ordering::Equal {
                        return ord;
                    }
                } else {
                    let ord = ac.to_ascii_lowercase().cmp(&bc.to_ascii_lowercase());
                    if ord != Ordering::Equal {
                        return ord;
                    }
                    ai.next();
                    bi.next();
                }
            }
        }
    }
}

fn take_digits(start: usize, iter: &mut std::iter::Peekable<std::str::CharIndices<'_>>) -> usize {
    let mut end = start;
    while let Some((i, c)) = iter.peek().copied() {
        if c.is_ascii_digit() {
            end = i + c.len_utf8();
            iter.next();
        } else {
            break;
        }
    }
    end
}

fn find_gaps(frames: &[FrameEntry]) -> Vec<(u64, u64)> {
    let mut numbers: Vec<u64> = frames.iter().filter_map(|f| f.frame_number).collect();
    numbers.sort_unstable();
    numbers.dedup();
    let mut gaps = Vec::new();
    for pair in numbers.windows(2) {
        let prev = pair[0];
        let next = pair[1];
        if next > prev.saturating_add(1) {
            gaps.push((prev + 1, next - 1));
        }
    }
    gaps
}

/// Error type helper for callers that treat an empty sequence as an error.
pub fn require_frames(sequence: &DiscoveredSequence) -> Result<&[FrameEntry]> {
    if sequence.frames.is_empty() {
        return Err(GradeError::Sequence(format!(
            "no image frames found in {}",
            sequence.root.display()
        )));
    }
    Ok(&sequence.frames)
}
