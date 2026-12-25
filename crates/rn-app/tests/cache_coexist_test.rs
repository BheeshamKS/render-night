// Render Night - disk frame cache and video proxy cache live in one session
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Integration test for the round 2 merge: the scaled preview decode path
// (crates/rn-app/src/decode.rs + frame_disk.rs, branch rn/oh-perf2-decode) and
// the streamed video proxy (rn_core::media::video, branch rn/oh-perf2-video)
// must share one app data folder, serve repeat preview reads from disk, keep
// streaming while a preview is read, and both be cleaned on exit.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rn_app::decode::decode_file_scaled;
use rn_app::frame_disk;
use rn_app::grade::GradeSession;
use rn_app::state::AppState;
use rn_app::{FileDialogService, MockFileDialog};
use rn_core::media::video::VideoProxyTask;

fn write_png(path: &Path, rgb: [u8; 3]) {
    let img = image::RgbaImage::from_pixel(32, 18, image::Rgba([rgb[0], rgb[1], rgb[2], 255]));
    img.save(path).expect("save png");
}

fn make_video(path: &Path) -> bool {
    let ok = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi"])
        .args(["-i", "testsrc2=size=1920x1080:rate=24", "-frames:v", "240"])
        .args(["-pix_fmt", "yuv420p"])
        .arg(path)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    ok && path.is_file()
}

#[test]
fn frame_cache_and_video_proxy_live_together() {
    let tmp = tempfile::tempdir().unwrap();
    let app_data = tmp.path().to_path_buf();

    // 1. A grade session opens the app data folder and claims the disk frame
    //    cache plus the video cache root under it.
    let seq = app_data.join("seq");
    std::fs::create_dir_all(&seq).unwrap();
    write_png(&seq.join("frame_000001.png"), [200, 10, 10]);
    write_png(&seq.join("frame_000002.png"), [10, 200, 10]);
    write_png(&seq.join("frame_000003.png"), [10, 10, 200]);
    let dialog: Arc<dyn FileDialogService> = Arc::new(MockFileDialog::new());
    let g = GradeSession::open(&seq, &app_data, dialog, None).expect("open sequence");
    assert_eq!(g.frames.len(), 3);

    let cache_root = app_data.join("viewer").join("frame-cache");
    assert_eq!(
        frame_disk::cache_dir().as_deref(),
        Some(cache_root.as_path()),
        "the frame disk cache lives in the session app data folder"
    );
    assert!(frame_disk::cap_bytes().is_some(), "cache cap is set");

    // 2. The app state initialises against the same folder, so the two caches
    //    share one `viewer/` dir instead of fighting over it.
    let mut state = AppState::new().with_app_data_dir(app_data.clone());

    // 3. A cold preview read decodes and queues a small cached frame; the
    //    repeat read is served from disk.
    let frame = seq.join("frame_000001.png");
    let cold = decode_file_scaled(&frame, Some(640)).expect("cold decode");
    assert!(!cold.disk_hit, "first read misses the disk cache");
    assert!(frame_disk::flush_pending(Duration::from_secs(10)));
    let warm = decode_file_scaled(&frame, Some(640)).expect("warm decode");
    assert!(warm.disk_hit, "repeat read hits the disk frame cache");
    assert_eq!(warm.decoder, "disk-jpeg");
    assert!(frame_disk::entry_count() >= 1);

    // 4. A video still streams its proxy into the same app data folder; the
    //    preview read keeps hitting the frame cache while it builds.
    let video = app_data.join("clip.mp4");
    if !make_video(&video) {
        eprintln!("ffmpeg missing or failed: video proxy half of the test skipped");
        return;
    }
    let task = VideoProxyTask::start(&app_data, &video);
    assert!(
        task.out_dir.starts_with(app_data.join("viewer")),
        "the proxy dir sits next to the frame cache"
    );
    assert_ne!(task.out_dir, cache_root);

    let deadline = Instant::now() + Duration::from_secs(60);
    while task.extracted_frames() == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        task.extracted_frames() >= 1,
        "the proxy wrote its first frame"
    );
    let during = decode_file_scaled(&frame, Some(640)).expect("decode during proxy build");
    assert!(
        during.disk_hit,
        "the frame cache still answers while the video streams"
    );

    let deadline = Instant::now() + Duration::from_secs(120);
    while !task.is_finished() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(40));
    }
    assert!(task.is_finished(), "proxy extraction finished");
    assert_eq!(task.extracted_frames(), 240);
    let proxy_dir = task.out_dir.clone();
    assert!(proxy_dir.join(".complete").is_file());

    // 5. Exit clears both caches' leftovers: an incomplete proxy folder from a
    //    crashed run and an orphan frame-cache marker.
    let stale_proxy = app_data.join("viewer").join("proxy-deadbeef-stale");
    std::fs::create_dir_all(&stale_proxy).unwrap();
    std::fs::write(stale_proxy.join("frame_000001.jpg"), b"junk").unwrap();
    let orphan_marker = cache_root.join("0000deadbeef0000-640.complete");
    std::fs::write(&orphan_marker, b"ok").unwrap();

    state.confirm_quit();

    assert!(
        !stale_proxy.exists(),
        "incomplete video proxy removed on exit"
    );
    assert!(
        !orphan_marker.exists(),
        "orphan frame entry removed on exit"
    );
    assert!(
        proxy_dir.join(".complete").is_file(),
        "a finished video proxy is not deleted on exit"
    );
    assert!(
        decode_file_scaled(&frame, Some(640))
            .expect("read after exit")
            .disk_hit,
        "completed frame cache entries survive the exit cleanup"
    );
}
