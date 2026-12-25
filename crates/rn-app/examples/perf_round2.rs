// Render Night - round 2 performance harness (video proxy + monitor dock)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Run with:
//   cargo run -p rn-app --release --example perf_round2
//
// Measures the two round 2 paths on this machine:
//   1. Monitor dock console: the old per-frame full-log clone vs the cached
//      snapshot, with a full retained log (MAX_CONSOLE_LINES).
//   2. Video proxy: time to the first frames the viewer can show vs the time
//      until the whole clip is extracted. Uses real ffmpeg; skipped when it is
//      missing. Nothing in the user's media or real app data is touched.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rn_app::grade::GradeSession;
use rn_app::state::AppState;
use rn_app::{FileDialogService, MockFileDialog};
use rn_core::media::VideoProxyTask;

fn write_jpeg(path: &Path, rgb: [u8; 3]) {
    // JPEG has no alpha channel; save RGB.
    let img = image::RgbImage::from_pixel(32, 18, image::Rgb(rgb));
    img.save(path).expect("save jpeg");
}

fn flush(tag: &str, text: &str) {
    println!("[{tag}] {text}");
}

fn avg_ms<F: FnMut()>(frames: usize, mut step: F) -> f64 {
    let t = Instant::now();
    for _ in 0..frames {
        step();
    }
    t.elapsed().as_secs_f64() * 1000.0 / frames as f64
}

fn main() {
    let scratch = std::env::temp_dir().join(format!("rn-perf2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).expect("scratch");
    // Keep the app state away from the operator's real config/data folders.
    std::env::set_var("XDG_DATA_HOME", scratch.join("xdg-data"));
    std::env::set_var("XDG_CONFIG_HOME", scratch.join("xdg-config"));
    std::env::set_var("XDG_CACHE_HOME", scratch.join("xdg-cache"));

    println!("== Render Night round 2 harness ==");
    println!(
        "cores: {}",
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(0)
    );

    // ---- Monitor dock console snapshot -----------------------------------
    let app_data = scratch.join("app-data");
    std::fs::create_dir_all(&app_data).expect("app data");
    let mut state = AppState::new().with_app_data_dir(app_data.clone());
    for i in 0..rn_app::state::MAX_CONSOLE_LINES {
        state.append_log(
            "stdout",
            &format!("frame {i:05} rendered in 41.2 ms · /render/shot_{i:04}.png"),
            false,
        );
    }
    let old = avg_ms(200, || {
        // What the dock used to do on every UI frame.
        let copy = state.console_logs.clone();
        std::hint::black_box(copy.len());
    });
    let _ = state.console_view();
    let new = avg_ms(200, || {
        let view = state.console_view();
        std::hint::black_box(view.len());
    });
    // Worst case for the new path: one new line every frame.
    let mut i = 0;
    let new_with_line = avg_ms(200, || {
        i += 1;
        state.append_log("stdout", &format!("streamed line {i}"), false);
        let view = state.console_view();
        std::hint::black_box(view.len());
    });
    println!(
        "monitor_dock_console_ms: old_clone={old:.3} new_cached={new:.3} new_cached_plus_new_line={new_with_line:.3} retained={} copied={}",
        state.console_logs.len(),
        state.console_view().len()
    );

    // ---- Grade settings hash per playback frame --------------------------
    let seq = scratch.join("seq_small");
    std::fs::create_dir_all(&seq).expect("small sequence");
    for i in 1..=8u32 {
        write_jpeg(
            &seq.join(format!("shot_{i:04}.png")),
            [i as u8 * 20, 40, 90],
        );
    }
    let dialog: Arc<dyn FileDialogService> = Arc::new(MockFileDialog::new());
    let mut g = GradeSession::open(&seq, &app_data, dialog.clone(), None).expect("grade session");
    // Old per-frame work: clone the whole settings JSON, serialize it and hash
    // it (what `preview_settings_and_hash` did on every presented frame).
    let old_hash = avg_ms(200, || {
        use std::hash::{Hash, Hasher};
        let v = g.settings.clone();
        let bytes = serde_json::to_vec(&v).expect("settings json");
        let mut h = std::collections::hash_map::DefaultHasher::new();
        bytes.hash(&mut h);
        std::hint::black_box(h.finish());
    });
    // New path: cached hash, no JSON work while the grade is unchanged.
    let new_hash = avg_ms(200, || {
        std::hint::black_box(g.preview_hash());
    });
    println!("playback_settings_hash_ms: old_clone_serialize_hash={old_hash:.4} new_cached={new_hash:.4}");

    // ---- Frame list growth while a proxy builds --------------------------
    let proxy = scratch.join("proxy_measure");
    std::fs::create_dir_all(&proxy).expect("proxy dir");
    write_jpeg(&proxy.join("frame_000001.jpg"), [10, 10, 10]);
    write_jpeg(&proxy.join("frame_000002.jpg"), [20, 20, 20]);
    let mut gp =
        GradeSession::open(&proxy, &app_data, dialog.clone(), None).expect("proxy session");
    for i in 3..=240u32 {
        write_jpeg(
            &proxy.join(format!("frame_{i:06}.jpg")),
            [(i % 200) as u8, 30, 60],
        );
    }
    // Old: rescan the folder (called every 150 ms while building).
    let t = Instant::now();
    for _ in 0..10 {
        gp.refresh_sequence();
    }
    let rescan_ms = t.elapsed().as_secs_f64() * 1000.0 / 10.0;
    // New: append the frames the worker already counted (one call).
    let proxy2 = scratch.join("proxy_measure2");
    std::fs::create_dir_all(&proxy2).expect("proxy dir 2");
    write_jpeg(&proxy2.join("frame_000001.jpg"), [10, 10, 10]);
    write_jpeg(&proxy2.join("frame_000002.jpg"), [20, 20, 20]);
    let mut ga = GradeSession::open(&proxy2, &app_data, dialog.clone(), None).expect("proxy 2");
    for i in 3..=240u32 {
        write_jpeg(
            &proxy2.join(format!("frame_{i:06}.jpg")),
            [(i % 200) as u8, 30, 60],
        );
    }
    let t = Instant::now();
    ga.append_proxy_frames(240);
    let append_ms = t.elapsed().as_secs_f64() * 1000.0;
    println!(
        "proxy_refresh_ms: old_rescan={rescan_ms:.3} new_append={append_ms:.3} frames_after={} rescans_per_second={:.1}",
        ga.frames.len(),
        1000.0 / 150.0
    );

    // ---- Video proxy: first frame vs full extraction ---------------------
    if !rn_core::convert::ffmpeg_available() {
        println!("video_proxy: SKIP (ffmpeg missing)");
        let _ = std::fs::remove_dir_all(&scratch);
        return;
    }
    let ffmpeg = rn_core::convert::ffmpeg_bin();
    let video = scratch.join("clip_4k.mp4");
    flush(
        "info",
        "generating a 240 frame 3840x2160 test clip with ffmpeg...",
    );
    let gen = Command::new(&ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=3840x2160:rate=24",
            "-t",
            "10",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&video)
        .status();
    if !matches!(gen, Ok(s) if s.success()) {
        println!("video_proxy: SKIP (could not generate the test clip)");
        let _ = std::fs::remove_dir_all(&scratch);
        return;
    }

    let t0 = Instant::now();
    let mut task = VideoProxyTask::start(&app_data, &video);
    let mut first = None;
    let mut total = None;
    while t0.elapsed() < Duration::from_secs(180) {
        if first.is_none() && task.extracted_frames() >= 2 {
            first = Some(t0.elapsed().as_secs_f64() * 1000.0);
        }
        if let Some(res) = task.poll() {
            total = Some((t0.elapsed().as_secs_f64() * 1000.0, res.is_ok()));
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    match (first, total) {
        (Some(f), Some((done, ok))) => println!(
            "video_proxy_ms: first_frames={f:.1} full_extraction={done:.1} ok={ok} frames={}",
            task.extracted_frames()
        ),
        _ => println!("video_proxy_ms: did not finish (first={first:?} total={total:?})"),
    }

    let _ = std::fs::remove_dir_all(&scratch);
    println!("== done ==");
}
