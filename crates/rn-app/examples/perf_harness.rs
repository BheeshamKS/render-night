// Render Night - repeatable performance harness (overhaul A4).
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Run with:
//   cargo run -p rn-app --release --example perf_harness -- [frames_1080p] [frames_4k]
//
// Measures the NEW paths (proxy-first decode, source proxy cache, staged
// pipeline, virtualized filmstrip, lazy histogram) and the OLD paths that are
// kept in the code as reference functions (`render_preview_sync`,
// `SequencePlayer::seek_and_load`, full-buffer `Histogram`), on generated
// frames in a temp folder. Nothing in the repo or the user's media is touched.

use std::io::Write as _;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rn_app::grade::preview::{
    render_preview, render_preview_sync, Histogram, PreviewRequest, PROXY_MAX,
};
use rn_app::grade::{GradeSession, SETTLE_DEBOUNCE_MS, THUMB_DEBOUNCE_MS};
use rn_app::player::SequencePlayer;
use rn_app::{FileDialogService, MockFileDialog};
use rn_core::config::{default_worker_threads, AppConfig, ViewerProxy, SPLITTERS};
use rn_core::media::{MediaPool, MonotonicClock};
use rn_grade::DevicePreference;

fn write_png_sequence(dir: &Path, count: u32, w: u32, h: u32) {
    std::fs::create_dir_all(dir).expect("create frame dir");
    for n in 1..=count {
        let mut img = image::RgbaImage::new(w, h);
        for (x, y, px) in img.enumerate_pixels_mut() {
            let r = ((x * 255 / w) + n * 3) as u8;
            let g = (y * 255 / h) as u8;
            let b = ((x + y) % 256) as u8;
            *px = image::Rgba([r, g, b, 255]);
        }
        img.save_with_format(
            dir.join(format!("frame_{n:04}.png")),
            image::ImageFormat::Png,
        )
        .expect("save frame");
    }
}

fn wait_preview(g: &mut GradeSession) -> f64 {
    let t0 = Instant::now();
    let deadline = Instant::now() + Duration::from_secs(30);
    while g.preview_pending && Instant::now() < deadline {
        g.poll_preview();
        std::thread::sleep(Duration::from_millis(2));
    }
    g.poll_preview();
    t0.elapsed().as_secs_f64() * 1000.0
}

fn percentile(values: &mut [f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let idx = ((values.len() as f64 - 1.0) * p).round() as usize;
    values[idx.min(values.len() - 1)]
}

#[inline(never)]
fn old_full_histogram(rgba: &[u8]) -> u64 {
    // The pre-overhaul Histogram::from_rgba: every pixel, all four channels.
    let (mut r, mut g, mut b, mut l) = ([0u32; 256], [0u32; 256], [0u32; 256], [0u32; 256]);
    for px in rgba.as_chunks::<4>().0.iter() {
        r[px[0] as usize] += 1;
        g[px[1] as usize] += 1;
        b[px[2] as usize] += 1;
        let lum = (0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32).round()
            as usize;
        l[lum.min(255)] += 1;
    }
    (r[127] + g[127] + b[127] + l[127]) as u64
}

fn cpu_time_ms() -> f64 {
    // Linux: utime + stime from /proc/self/stat (clock ticks, usually 100 Hz).
    let Ok(stat) = std::fs::read_to_string("/proc/self/stat") else {
        return 0.0;
    };
    let Some(rest) = stat.rsplit_once(')').map(|(_, r)| r) else {
        return 0.0;
    };
    let fields: Vec<&str> = rest.split_whitespace().collect();
    // after ')': field 3 is state; utime is field 14 -> index 11, stime -> 12.
    let utime: f64 = fields.get(11).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let stime: f64 = fields.get(12).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let ticks = 100.0;
    (utime + stime) / ticks * 1000.0
}

fn flush(tag: &str, text: &str) {
    println!("[{tag}] {text}");
    let _ = std::io::stdout().flush();
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n_png: u32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(200);
    let n_4k: u32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(50);
    let scratch = std::env::temp_dir().join(format!("rn-perf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).expect("scratch dir");

    println!("== Render Night perf harness ==");
    println!(
        "cores: {}, default_worker_threads: {}",
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(0),
        default_worker_threads()
    );
    let cfg = AppConfig::default();
    println!(
        "config defaults: worker_threads={} (effective {}), ram_budget_gb={} ({} MiB), splitters={}",
        cfg.worker_threads,
        cfg.effective_worker_threads(),
        cfg.ram_cache_budget_gb,
        cfg.ram_budget_bytes() / (1024 * 1024),
        SPLITTERS.len()
    );
    let pool = MediaPool::from_config(0);
    println!("MediaPool default workers: {}", pool.workers());

    // ---- 1080p sequence ----------------------------------------------------
    flush(
        "info",
        &format!("generating {n_png} x 1920x1080 PNG frames..."),
    );
    let dir_1080 = scratch.join("seq_1080p");
    write_png_sequence(&dir_1080, n_png, 1920, 1080);

    let dialog: Arc<dyn FileDialogService> = Arc::new(MockFileDialog::new());
    let app_data = scratch.join("appdata");
    let t_open = Instant::now();
    let mut g =
        GradeSession::open(&dir_1080, &app_data, dialog.clone(), None).expect("open session");
    let first_preview_ms = wait_preview(&mut g);
    let open_ms = t_open.elapsed().as_secs_f64() * 1000.0;
    println!(
        "open_time_1080p[{n_png}]: total={:.1} ms first_preview={:.1} ms",
        open_ms, first_preview_ms
    );

    // Filmstrip virtualization: wait for the initial visible thumbnails.
    std::thread::sleep(Duration::from_millis(600));
    let thumbs_now = g
        .timeline
        .thumbnail_worker
        .thumbs
        .lock()
        .map(|m| m.len())
        .unwrap_or(0);
    println!(
        "filmstrip_thumbs_after_open: {thumbs_now} of {n_png} frames (visible window + lookahead only)"
    );
    let t_thumb = Instant::now();
    let _ = render_preview_sync(
        &dir_1080.join("frame_0001.png"),
        Some(1),
        &serde_json::to_value(rn_grade::DevelopSettings::default()).unwrap(),
        DevicePreference::Cpu,
    );
    let one_thumb_ms = t_thumb.elapsed().as_secs_f64() * 1000.0;
    println!(
        "filmstrip_old_projected_full_render: {} thumbs x {:.1} ms = {:.1} ms (projected, old code requested every frame)",
        n_png,
        one_thumb_ms,
        n_png as f64 * one_thumb_ms
    );
    println!("filmstrip_debounce_ms: thumb={THUMB_DEBOUNCE_MS} settle={SETTLE_DEBOUNCE_MS}");

    // Source cache after open: no full-res source cached for grade previews.
    println!(
        "source_cache_bytes={} graded_budget_mib={}",
        g.source_cache.bytes(),
        g.timeline
            .cache
            .lock()
            .map(|c| c.budget_bytes / (1024 * 1024))
            .unwrap_or(0)
    );

    // ---- Slider drag frame time -------------------------------------------
    // NEW: interactive drag on the proxy buffer through the worker + source
    // proxy cache + staged LightCraft pipeline.
    g.begin_slider("light.exposure");
    let _ = g.live_control("light.exposure", 0.1);
    wait_preview(&mut g);
    let mut drag_ms = Vec::new();
    for i in 0..10 {
        let v = 0.2 + i as f64 * 0.05;
        let t = Instant::now();
        let _ = g.live_control("light.exposure", v);
        let _ = wait_preview(&mut g);
        drag_ms.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    g.end_interaction();
    let drag_avg = drag_ms.iter().sum::<f64>() / drag_ms.len() as f64;

    // OLD: fresh decode + resize + PNG encode + full grade + full histogram +
    // clipping overlay on every slider tick (render_preview_sync path).
    let frame1 = dir_1080.join("frame_0001.png");
    let base_settings = serde_json::to_value(rn_grade::DevelopSettings::default()).unwrap();
    let _ = render_preview_sync(&frame1, Some(1), &base_settings, DevicePreference::Cpu);
    let mut old_drag_ms = Vec::new();
    for i in 0..5 {
        let mut s = base_settings.clone();
        s["light"]["exposure"] = serde_json::json!(0.2 + i as f64 * 0.1);
        let t = Instant::now();
        let _ = render_preview_sync(&frame1, Some(1), &s, DevicePreference::Cpu);
        old_drag_ms.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let old_drag_avg = old_drag_ms.iter().sum::<f64>() / old_drag_ms.len() as f64;
    println!(
        "slider_drag_ms: new(avg={:.1}, max={:.1}, stage_cache_decodes={}) old(avg={:.1})",
        drag_avg,
        drag_ms.iter().cloned().fold(0.0, f64::max),
        g.staged.decode_count(),
        old_drag_avg
    );

    // Proxy modes for the same frame through the source cache + staged path.
    for mode in [
        ViewerProxy::Quarter,
        ViewerProxy::Half,
        ViewerProxy::Auto,
        ViewerProxy::Full,
    ] {
        let mut times = Vec::new();
        let mut last_w = 0;
        for _ in 0..3 {
            let t = Instant::now();
            let data = render_preview(&PreviewRequest {
                id: 0,
                frame: frame1.clone(),
                frame_number: Some(1),
                frame_index: 0,
                settings: base_settings.clone(),
                device: DevicePreference::Cpu,
                proxy_max: PROXY_MAX,
                proxy_mode: mode,
                interactive: true,
                want_histogram: false,
                want_clipping: false,
                source_cache: Some(Arc::clone(&g.source_cache)),
                staged: Some(Arc::clone(&g.staged)),
            })
            .expect("preview");
            times.push(t.elapsed().as_secs_f64() * 1000.0);
            last_w = data.width;
        }
        let avg = times.iter().sum::<f64>() / times.len() as f64;
        println!(
            "preview_proxy[{}]: width={} px avg={:.1} ms (warm source+staged)",
            mode.label(),
            last_w,
            avg
        );
    }

    // ---- Histogram ---------------------------------------------------------
    let w = 640u32;
    let h = 360u32;
    let rgba = vec![128u8; (w * h * 4) as usize];
    let t = Instant::now();
    let mut acc = 0u64;
    for _ in 0..20 {
        acc += old_full_histogram(&rgba);
    }
    let old_hist_ms = t.elapsed().as_secs_f64() * 1000.0 / 20.0;
    let t = Instant::now();
    let mut sampled = 0u32;
    for _ in 0..20 {
        let hist = Histogram::from_rgba_subsampled(&rgba, w, h, 256);
        sampled = hist.sampled;
        acc += hist.sampled as u64;
    }
    let new_hist_ms = t.elapsed().as_secs_f64() * 1000.0 / 20.0;
    println!(
        "histogram_ms: old_full={:.2} new_subsampled_256={:.2} sampled_px={} (acc={})",
        old_hist_ms,
        new_hist_ms,
        sampled,
        acc & 1
    );

    // ---- Scrub latency -----------------------------------------------------
    // Each pass uses a fresh SequencePlayer (empty RAM frame cache), so the
    // only shared state between the cold and warm pass is the disk frame
    // cache under the app data folder.
    let scrub_frames: Vec<i32> = (0..12)
        .map(|i| (((i * 13 + 7) % (n_png as i32 - 1)) + 1) as i32)
        .collect();
    let scrub_pass = |label: &str| -> (f64, f64) {
        let mut player = SequencePlayer::with_limits(
            1,
            n_png as i32,
            24.0,
            ViewerProxy::Auto,
            0,
            cfg.ram_budget_bytes(),
        );
        player.load_sequence(&dir_1080, "frame_####.png", 1, n_png as i32, 24.0);
        player.set_interactive(true);
        let mut submit = Vec::new();
        let mut decode = Vec::new();
        for &target in &scrub_frames {
            let t = Instant::now();
            player.scrub_to(target);
            submit.push(t.elapsed().as_secs_f64() * 1000.0);
            let deadline = Instant::now() + Duration::from_secs(5);
            while player.pending_frame.is_some() && Instant::now() < deadline {
                player.tick(Instant::now());
                std::thread::sleep(Duration::from_millis(1));
            }
            decode.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        let d = percentile(&mut decode, 0.5);
        let p95 = percentile(&mut decode, 0.95);
        let sub = percentile(&mut submit, 0.95);
        println!(
            "scrub_{label}: n={} median={:.1} ms p95={:.1} ms ui_submit_p95={:.3} ms (1920x1080 PNG, fresh player)",
            scrub_frames.len(), d, p95, sub
        );
        (d, p95)
    };
    let cold = scrub_pass("png_cold");
    // Let the background small-frame writer finish (a real user never re-scrubs
    // within the same millisecond).
    let _ = rn_app::frame_disk::flush_pending(Duration::from_secs(30));
    let warm = scrub_pass("png_warm");
    println!(
        "scrub_repeat_speedup: median={:.1}x p95={:.1}x",
        cold.0 / warm.0.max(0.001),
        cold.1 / warm.1.max(0.001)
    );

    // ---- Playback clock (monotonic, frame drop) ---------------------------
    let t0 = Instant::now();
    let mut clock = MonotonicClock::new(1, 1000, 24.0);
    clock.set_speed(4.0);
    clock.play(t0);
    for i in 1..=100 {
        clock.tick(t0 + Duration::from_millis(i * 10));
    }
    println!(
        "playback_clock_4x: presented={} dropped={} frame={}",
        clock.presented, clock.dropped, clock.frame
    );

    // ---- Idle CPU (viewer paused, polling at 60 Hz for 2 s) ----------------
    // Let any debounced work (settled preview / thumbnails) finish first.
    let quiet = Instant::now();
    while quiet.elapsed() < Duration::from_millis(1500) {
        g.poll_preview();
        std::thread::sleep(Duration::from_millis(16));
    }
    let cpu0 = cpu_time_ms();
    let wall0 = Instant::now();
    while wall0.elapsed() < Duration::from_secs(2) {
        g.poll_preview();
        std::thread::sleep(Duration::from_millis(16));
    }
    let cpu = cpu_time_ms() - cpu0;
    let pct = cpu / 2000.0 * 100.0;
    let threads = std::fs::read_dir("/proc/self/task")
        .map(|d| d.count())
        .unwrap_or(0);
    println!(
        "idle_cpu_pct (polled 60Hz, paused): {:.2}% threads={}",
        pct, threads
    );

    // ---- 4K sequence open (cold = fresh app data, repeat = same frames) ----
    if n_4k > 0 {
        flush(
            "info",
            &format!("generating {n_4k} x 3840x2160 PNG frames..."),
        );
        let dir_4k = scratch.join("seq_4k");
        write_png_sequence(&dir_4k, n_4k, 3840, 2160);
        let app_cold = scratch.join("appdata_4k_cold");
        let t = Instant::now();
        let mut g4c =
            GradeSession::open(&dir_4k, &app_cold, dialog.clone(), None).expect("open 4k");
        let p = wait_preview(&mut g4c);
        println!(
            "open_4k_cold[{n_4k}]: total={:.1} ms first_preview={:.1} ms",
            t.elapsed().as_secs_f64() * 1000.0,
            p
        );
        let app_warm = scratch.join("appdata_4k_repeat");
        let t = Instant::now();
        let mut g4w1 =
            GradeSession::open(&dir_4k, &app_warm, dialog.clone(), None).expect("open 4k a");
        let p1 = wait_preview(&mut g4w1);
        println!(
            "open_4k_repeat_1[{n_4k}]: total={:.1} ms first_preview={:.1} ms",
            t.elapsed().as_secs_f64() * 1000.0,
            p1
        );
        let t = Instant::now();
        let mut g4w2 =
            GradeSession::open(&dir_4k, &app_warm, dialog.clone(), None).expect("open 4k b");
        let p2 = wait_preview(&mut g4w2);
        println!(
            "open_4k_repeat_2[{n_4k}]: total={:.1} ms first_preview={:.1} ms",
            t.elapsed().as_secs_f64() * 1000.0,
            p2
        );
    }

    let _ = std::fs::remove_dir_all(&scratch);
    println!("== done ==");
}
