// Render Night - streamed video proxy and monitor dock console cache
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;
use std::sync::Arc;

use rn_app::grade::GradeSession;
use rn_app::state::{AppState, CONSOLE_VIEW_LINES, MAX_CONSOLE_LINES, MAX_CONSOLE_LINE_CHARS};
use rn_app::{FileDialogService, MockFileDialog};

fn write_png(path: &Path, rgb: [u8; 3]) {
    let img = image::RgbaImage::from_pixel(32, 18, image::Rgba([rgb[0], rgb[1], rgb[2], 255]));
    img.save(path).expect("save png");
}

#[test]
fn grade_session_appends_frames_that_appear_while_the_proxy_builds() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("proxy-video");
    std::fs::create_dir_all(&dir).unwrap();
    write_png(&dir.join("frame_000001.jpg.png"), [200, 10, 10]);
    write_png(&dir.join("frame_000002.jpg.png"), [10, 200, 10]);

    let dialog: Arc<dyn FileDialogService> = Arc::new(MockFileDialog::new());
    let mut g = GradeSession::open(&dir, tmp.path(), dialog, None).expect("open partial proxy");
    assert_eq!(g.frames.len(), 2, "the viewer opens on the first frames");

    write_png(&dir.join("frame_000003.jpg.png"), [10, 10, 200]);
    write_png(&dir.join("frame_000004.jpg.png"), [200, 200, 10]);
    assert!(g.refresh_sequence(), "new frames are appended");
    assert_eq!(g.frames.len(), 4);
    assert!(!g.refresh_sequence(), "no change means no rescan work");
}

#[test]
fn proxy_frames_are_appended_from_the_worker_count_without_a_rescan() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("proxy-append");
    std::fs::create_dir_all(&dir).unwrap();
    write_png(&dir.join("frame_000001.jpg.png"), [200, 10, 10]);
    write_png(&dir.join("frame_000002.jpg.png"), [10, 200, 10]);

    let dialog: Arc<dyn FileDialogService> = Arc::new(MockFileDialog::new());
    let mut g = GradeSession::open(&dir, tmp.path(), dialog, None).expect("open proxy");
    assert_eq!(g.frames.len(), 2);

    // The worker says it wrote 6 frames; the list grows by name, no scan.
    assert!(g.append_proxy_frames(6));
    assert_eq!(g.frames.len(), 6);
    assert_eq!(g.frames[5].file_name, "frame_000006.jpg");
    assert_eq!(g.frames[5].frame_number, Some(6));
    // Asking again for the same count is a no-op.
    assert!(!g.append_proxy_frames(6));
    assert_eq!(g.frames.len(), 6);
}

#[test]
fn console_snapshot_is_capped_and_rebuilt_only_when_a_line_arrives() {
    let tmp = tempfile::tempdir().unwrap();
    let mut state = AppState::new().with_app_data_dir(tmp.path().to_path_buf());
    let total = MAX_CONSOLE_LINES + 500;
    for i in 0..total {
        state.append_log("stdout", &format!("line {i}"), false);
    }
    assert_eq!(state.console_logs.len(), MAX_CONSOLE_LINES);

    let first = state.console_view();
    assert_eq!(first.len(), CONSOLE_VIEW_LINES);
    assert!(first
        .last()
        .expect("last line")
        .line
        .ends_with(&format!("line {}", total - 1)));

    // No new line: the cached Arc is reused, nothing is copied.
    let again = state.console_view();
    assert!(Arc::ptr_eq(&first, &again));

    // A new line rebuilds the snapshot once.
    state.append_log("stdout", "after", false);
    let after = state.console_view();
    assert!(!Arc::ptr_eq(&first, &after));
    assert!(after.last().expect("last line").line.ends_with("after"));

    // One runaway line is capped on append.
    state.append_log("stdout", &"x".repeat(MAX_CONSOLE_LINE_CHARS * 3), false);
    assert_eq!(
        state
            .console_logs
            .last()
            .expect("line")
            .line
            .chars()
            .count(),
        MAX_CONSOLE_LINE_CHARS
    );
}
