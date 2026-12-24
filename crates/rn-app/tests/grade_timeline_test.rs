// Render Night - G3 timeline, graded playback and preview cache tests
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use blenderui::geometry::{point, size, Bounds};
use rn_app::file_dialog::MockFileDialog;
use rn_app::grade::GradeSession;

fn write_png_frames(dir: &Path, count: u32) {
    std::fs::create_dir_all(dir).unwrap();
    for n in 1..=count {
        let img = image::RgbImage::from_fn(64, 64, |x, y| {
            let base = (n * 30) as u8;
            image::Rgb([base.saturating_add(x as u8 * 2), y as u8 * 3, 40])
        });
        img.save(dir.join(format!("shot_{n:04}.png"))).unwrap();
    }
}

fn open_session(dir: &Path, app_data: &Path) -> GradeSession {
    GradeSession::open(dir, app_data, Arc::new(MockFileDialog::new()), None)
        .expect("open grade session")
}

fn wait_preview(g: &mut GradeSession) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while g.preview_pending && Instant::now() < deadline {
        g.poll_preview();
        std::thread::sleep(Duration::from_millis(5));
    }
    g.poll_preview();
}

fn bounds() -> Bounds<f32> {
    Bounds {
        origin: point(0.0, 0.0),
        size: size(600.0, 86.0),
    }
}

fn wait_cache(g: &mut GradeSession) -> (usize, usize, usize, usize) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let (building, progress, total, bytes, entries) = {
            let c = g.timeline.cache.lock().unwrap();
            (c.building, c.progress, c.total, c.bytes, c.entries.len())
        };
        if !building && progress == total {
            return (progress, total, bytes, entries);
        }
        if Instant::now() > deadline {
            panic!("cache did not finish: building={building} progress={progress} total={total}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn scrub_maps_x_to_frame_and_in_out_bounds_stepping() {
    let tmp = tempfile::tempdir().unwrap();
    let frames = tmp.path().join("frames");
    write_png_frames(&frames, 8);
    let app_data = tmp.path().join("appdata");
    let mut g = open_session(&frames, &app_data);
    wait_preview(&mut g);

    // zoom 1.0: 600px / 8 frames = 75px per cell.
    g.set_frame_from_timeline_x(450.0, bounds());
    assert_eq!(g.frame_index, 6);
    g.set_frame_from_timeline_x(10.0, bounds());
    assert_eq!(g.frame_index, 0);

    g.set_frame_index(2);
    g.set_in_marker();
    g.set_frame_index(6);
    g.set_out_marker();
    assert_eq!(g.frame_range(), (2, 6));
    g.step_frame(1);
    assert_eq!(g.frame_index, 6, "stepping stops at Out");
    g.set_frame_index(2);
    g.step_frame(-1);
    assert_eq!(g.frame_index, 2, "stepping stops at In");

    // Scrubbing stops playback and clamps inside the frame list.
    g.start_playback(1.0);
    assert!(g.timeline.playing);
    g.set_frame_from_timeline_x(599.0, bounds());
    assert_eq!(g.frame_index, 7);
    g.step_frame(1);
    assert_eq!(g.frame_index, 6, "Out marker still bounds stepping");
    g.clear_markers();
    assert_eq!(g.frame_range(), (0, 7));
    g.step_frame(50);
    assert_eq!(g.frame_index, 7, "clamped to last frame");
    g.stop_playback();
    assert!(!g.timeline.playing);
}

#[test]
fn playback_advances_frames_and_reports_presented_frames() {
    let tmp = tempfile::tempdir().unwrap();
    let frames = tmp.path().join("frames");
    write_png_frames(&frames, 10);
    let mut g = open_session(&frames, &tmp.path().join("appdata"));
    wait_preview(&mut g);
    g.set_in_marker();
    g.set_frame_index(5);
    g.set_out_marker();
    g.set_frame_index(0);
    g.start_playback(1.0);
    let t0 = g.timeline.next_due;
    let step = Duration::from_secs_f64(1.0 / 24.0);
    let before_presented = g.timeline.presented;
    for i in 1..=12u32 {
        g.tick_playback(t0 + step * i);
        wait_preview(&mut g);
    }
    assert!(g.frame_index <= 5, "frame={}", g.frame_index);
    assert!(g.timeline.presented > before_presented);
    assert!(g.timeline.measured_fps > 0.0);
    // J/K/L shuttle keys.
    g.shuttle("l");
    assert_eq!(g.timeline.speed, 2.0);
    g.shuttle("l");
    assert_eq!(g.timeline.speed, 4.0);
    g.shuttle("j");
    assert_eq!(g.timeline.speed, -1.0);
    g.shuttle("j");
    assert_eq!(g.timeline.speed, -2.0);
    g.shuttle("k");
    assert!(!g.timeline.playing);
    assert_eq!(g.timeline.speed, 1.0);
}

#[test]
fn slider_change_during_playback_invalidates_the_cache() {
    let tmp = tempfile::tempdir().unwrap();
    let frames = tmp.path().join("frames");
    write_png_frames(&frames, 6);
    let mut g = open_session(&frames, &tmp.path().join("appdata"));
    wait_preview(&mut g);
    g.toggle_cache_graded_preview();
    let (progress, total, bytes, entries) = wait_cache(&mut g);
    assert_eq!(progress, total);
    assert_eq!(entries, total);
    assert!(bytes > 0);

    g.start_playback(1.0);
    let gen_before = g.timeline.generation;
    let old_hash = g.timeline.settings_hash;
    // Simulate a slider being dragged while playback runs.
    g.begin_slider("light.exposure");
    g.live_control("light.exposure", 1.5);
    g.end_interaction();
    g.request_preview();
    wait_preview(&mut g);
    let c = g.timeline.cache.lock().unwrap();
    assert_eq!(g.timeline.generation, gen_before + 1);
    assert_ne!(g.timeline.settings_hash, old_hash);
    assert!(
        c.entries.is_empty(),
        "cache must be cleared on settings change"
    );
    assert_eq!(c.generation, g.timeline.generation);
    assert!(!c.building, "cache must not keep building stale settings");
    drop(c);

    // A cached frame after the change is served from the new cache.
    g.toggle_cache_graded_preview();
    let (progress, total, _, _) = wait_cache(&mut g);
    assert_eq!(progress, total);
    g.stop_playback();
    g.set_frame_index(2);
    wait_preview(&mut g);
    assert!(g.graded.is_some());
    assert!(!g.preview_pending);
}

#[test]
fn five_caching_loops_keep_memory_within_budget() {
    let tmp = tempfile::tempdir().unwrap();
    let frames = tmp.path().join("frames");
    write_png_frames(&frames, 8);
    let mut g = open_session(&frames, &tmp.path().join("appdata"));
    wait_preview(&mut g);
    g.toggle_cache_graded_preview();
    let (progress, total, bytes, entries) = wait_cache(&mut g);
    assert_eq!(progress, total);
    assert_eq!(entries, 8);
    let per_frame = bytes / entries.max(1);
    // Budget for 3 frames only, so the 8-frame loops must evict.
    let budget = per_frame * 3;
    {
        let mut c = g.timeline.cache.lock().unwrap();
        c.budget_bytes = budget;
        c.enforce_budget(g.frame_index);
        assert!(c.bytes <= budget);
    }
    for loop_no in 0..5 {
        for idx in 0..8 {
            g.set_frame_index(idx);
            wait_preview(&mut g);
        }
        g.toggle_cache_graded_preview();
        let (progress, total, bytes, entries) = wait_cache(&mut g);
        assert_eq!(progress, total, "loop {loop_no}");
        assert!(bytes <= budget, "loop {loop_no}: {bytes} > {budget}");
        assert!(entries <= 3, "loop {loop_no}: {entries} entries");
        let thumbs = g.timeline.thumbnail_worker.thumbs.lock().unwrap().len();
        assert!(thumbs <= 8, "thumbnails are bounded to the sequence");
    }
    let _: usize = total.max(0);
}

#[test]
fn timeline_and_versions_survive_reopening_the_session() {
    let tmp = tempfile::tempdir().unwrap();
    let frames = tmp.path().join("frames");
    write_png_frames(&frames, 5);
    let app_data = tmp.path().join("appdata");
    {
        let mut g = open_session(&frames, &app_data);
        wait_preview(&mut g);
        g.set_control("light.exposure", 0.75);
        g.persist();
        g.new_version();
        g.set_control("light.exposure", -0.5);
        g.persist();
    }
    let mut g2 = open_session(&frames, &app_data);
    wait_preview(&mut g2);
    assert!(
        g2.versions.len() >= 2,
        "versions persisted: {:?}",
        g2.versions
    );
    // Selecting a frame, A/B "before" and the graded/original timeline toggle.
    g2.set_frame_index(3);
    assert_eq!(g2.frame_index, 3);
    g2.show_original = true;
    g2.timeline.graded = false;
    assert!(g2.has_original_after_preview_placeholder_or_true());
    g2.timeline.graded = true;
    g2.show_original = false;
    assert!(g2.frames.len() == 5);
}

trait OriginalPlaceholder {
    fn has_original_after_preview_placeholder_or_true(&self) -> bool;
}
impl OriginalPlaceholder for GradeSession {
    fn has_original_after_preview_placeholder_or_true(&self) -> bool {
        self.original.is_some()
    }
}
