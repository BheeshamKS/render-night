// Render Night - Phase R4 Sequence Player Verification Suite
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rn_app::player::clock::{LoopMode, PlaybackClock, PlaybackMode};
use rn_app::player::decoder::FrameDecoder;
use rn_app::player::lru_cache::{DecodedFrame, FrameCache};
use rn_app::player::proxy::ProxyManager;
use rn_app::player::ring_buffer::{ReadAheadConfig, ReadAheadRingBuffer};
use rn_app::player::SequencePlayer;

#[test]
fn test_clock_math_monotonic_and_modes() {
    let mut clock = PlaybackClock::new(1, 100, 24.0);
    assert_eq!(clock.current_frame, 1);
    assert!(!clock.is_playing);

    clock.play();
    assert!(clock.is_playing);

    let t0 = Instant::now();

    // After 0.5s at 24 fps = 12 frames elapsed -> frame should be 1 + 12 = 13
    let (f, changed) = clock.update(t0 + Duration::from_millis(500), true);
    assert!(changed);
    assert_eq!(f, 13);

    // After 1.0s at 24 fps = 24 frames elapsed -> frame should be 1 + 24 = 25
    let (f2, _) = clock.update(t0 + Duration::from_millis(1000), true);
    assert_eq!(f2, 25);

    // Test EveryFrame mode (pauses clock if frame not ready)
    clock.mode = PlaybackMode::EveryFrame;
    let (f3, changed3) = clock.update(t0 + Duration::from_millis(2000), false);
    assert!(!changed3);
    assert_eq!(
        f3, 25,
        "Clock must not advance in EveryFrame mode if frame is not ready"
    );

    // Advance when ready
    let (f4, changed4) = clock.update(t0 + Duration::from_millis(2000), true);
    assert!(changed4);
    assert_eq!(f4, 26);
}

#[test]
fn test_shuttle_controls_and_in_out_markers() {
    let mut clock = PlaybackClock::new(1, 200, 24.0);

    // Shuttle Forward: 1x -> 2x -> 4x -> 8x
    assert_eq!(clock.shuttle_speed, 1);
    clock.shuttle_forward();
    assert_eq!(clock.shuttle_speed, 2);
    clock.shuttle_forward();
    assert_eq!(clock.shuttle_speed, 4);
    clock.shuttle_forward();
    assert_eq!(clock.shuttle_speed, 8);
    clock.shuttle_forward();
    assert_eq!(clock.shuttle_speed, 8, "Capped at 8x");

    // Shuttle Reverse: -1x -> -2x -> -4x -> -8x
    clock.set_shuttle(-1);
    assert_eq!(clock.shuttle_speed, -1);
    clock.shuttle_reverse();
    assert_eq!(clock.shuttle_speed, -2);
    clock.shuttle_reverse();
    assert_eq!(clock.shuttle_speed, -4);
    clock.shuttle_reverse();
    assert_eq!(clock.shuttle_speed, -8);

    // In / Out range markers
    clock.seek(50);
    clock.set_in_marker(50);
    assert_eq!(clock.effective_start(), 50);

    clock.seek(150);
    clock.set_out_marker(150);
    assert_eq!(clock.effective_end(), 150);

    // Clear markers
    clock.clear_markers();
    assert_eq!(clock.effective_start(), 1);
    assert_eq!(clock.effective_end(), 200);

    // Ping-pong loop mode
    clock.loop_mode = LoopMode::PingPong;
    clock.set_shuttle(1);
    clock.seek(199);
    let t0 = Instant::now();
    let (f_end, _) = clock.update(t0 + Duration::from_millis(100), true);
    assert_eq!(f_end, 200);
}

#[test]
fn test_lru_cache_memory_budget_and_eviction() {
    // 10 MB budget for testing
    let budget = 10 * 1024 * 1024;
    let mut cache = FrameCache::new(budget);

    // Frame of 1000x1000 RGBA = 4,000,000 bytes (~3.81 MB)
    let make_frame = |f: i32| -> DecodedFrame {
        let rgba = vec![0u8; 4_000_000];
        DecodedFrame::new(f, 1000, 1000, rgba, false, 2.5)
    };

    // Insert Frame 1 and Frame 2 (~7.62 MB total <= 10 MB)
    cache.insert(make_frame(1));
    cache.insert(make_frame(2));
    assert!(cache.contains(1));
    assert!(cache.contains(2));
    assert_eq!(cache.cached_frames().len(), 2);

    // Insert Frame 3 (~11.44 MB > 10 MB budget)
    // Frame 1 should be evicted (least recently used)
    cache.insert(make_frame(3));
    assert!(
        !cache.contains(1),
        "Frame 1 must be evicted to stay within memory budget"
    );
    assert!(cache.contains(2));
    assert!(cache.contains(3));

    // Access Frame 2 to mark it recently used
    let f2 = cache.get(2);
    assert!(f2.is_some());

    // Insert Frame 4 -> Frame 3 should now be evicted before Frame 2!
    cache.insert(make_frame(4));
    assert!(
        !cache.contains(3),
        "Frame 3 must be evicted instead of recently accessed Frame 2"
    );
    assert!(cache.contains(2));
    assert!(cache.contains(4));

    // Hit rate verification
    assert_eq!(cache.hits, 1);
    let miss = cache.get(999);
    assert!(miss.is_none());
    assert_eq!(cache.misses, 1);
    assert_eq!(cache.hit_rate_pct(), 50.0);
}

#[test]
fn test_read_ahead_priority_and_scrub_cancellation() {
    let mut ring = ReadAheadRingBuffer::new(ReadAheadConfig {
        read_ahead_seconds: 1.0, // 24 frames ahead at 24fps
        max_in_flight: 4,
    });

    let cached = vec![1];

    // Priority when playing forward from frame 1
    ring.update_priority(1, 1, 100, 24.0, true, true, &cached);
    assert!(ring.queue_len() > 0);
    assert_eq!(ring.pop_next_to_decode(), Some(2));
    assert_eq!(ring.pop_next_to_decode(), Some(3));

    // Simulate playhead jump (scrubbing from 3 to 50)
    // Must immediately cancel stale items for frames 4..25
    ring.update_priority(50, 1, 100, 24.0, false, true, &[]);
    assert_eq!(
        ring.pop_next_to_decode(),
        Some(50),
        "Nearest playhead frame 50 must be prioritized immediately on scrub"
    );
}

#[test]
fn test_proxy_manager_triggers_and_cache_key() {
    let mut proxy = ProxyManager::new();
    let now = Instant::now();

    // Heavy EXR trigger: immediate
    assert!(proxy.should_trigger_proxy(now, 0.0, true));

    // Normal footage with 2% drop rate: should NOT trigger
    let mut proxy2 = ProxyManager::new();
    assert!(!proxy2.should_trigger_proxy(now, 2.0, false));

    // High drop rate (8%) for < 2.0 seconds: should NOT trigger yet
    assert!(!proxy2.should_trigger_proxy(now, 8.0, false));
    assert!(!proxy2.should_trigger_proxy(now + Duration::from_millis(1500), 8.0, false));

    // High drop rate (> 5%) for >= 2.0 seconds: MUST trigger
    assert!(proxy2.should_trigger_proxy(now + Duration::from_millis(2100), 8.0, false));

    // Deterministic cache key test
    let dir = Path::new("/renders/shot_01");
    let key1 = ProxyManager::compute_cache_key(dir, 1, 250, 1732300000);
    let key2 = ProxyManager::compute_cache_key(dir, 1, 250, 1732300000);
    let key3 = ProxyManager::compute_cache_key(dir, 1, 250, 1732305000);
    assert_eq!(key1, key2);
    assert_ne!(key1, key3);

    // ffmpeg CLI args validation
    let out_file = Path::new("/renders/shot_01/proxy.mp4");
    let args = ProxyManager::build_ffmpeg_args("/renders/shot_01/f_%04d.exr", 1, 24.0, out_file);
    assert!(args.contains(&"-g".to_string()));
    assert!(
        args.contains(&"1".to_string()),
        "GOP 1 intra-frame must be configured"
    );
    assert!(
        args.iter().any(|a| a.contains("tonemap=")),
        "sRGB tone-mapping filter must be configured"
    );
}

#[test]
fn test_downscale_algorithm() {
    // 4x4 RGBA downscaled to 2x2
    let mut src = Vec::new();
    for _ in 0..16 {
        src.extend_from_slice(&[200, 100, 50, 255]);
    }

    let (w, h, out) = FrameDecoder::downscale_rgba(4, 4, &src, 2, 2);
    assert_eq!(w, 2);
    assert_eq!(h, 2);
    assert_eq!(out.len(), 16);
    assert_eq!(out[0], 200);
    assert_eq!(out[1], 100);
    assert_eq!(out[2], 50);
    assert_eq!(out[3], 255);
}

#[test]
fn test_benchmarks_zero_dropped_frames_and_sub_100ms_scrub() {
    let mut player = SequencePlayer::new(1, 250, 24.0);

    // Pre-seed cache with 250 simulated 1080p decoded frames
    let frame_rgba = vec![128u8; 1920 * 1080 * 4];
    for f in 1..=250 {
        let dec = DecodedFrame::new(f, 1920, 1080, frame_rgba.clone(), false, 1.2);
        player.cache.insert(dec);
    }

    // Benchmark 1: Realtime playback over 250 frames at 24 fps
    player.clock.play();
    let start_time = Instant::now();
    let frame_duration = Duration::from_micros((1_000_000.0 / 24.0) as u64);

    for i in 0..250 {
        let now = start_time + frame_duration * i;
        player.tick(now);
    }

    assert_eq!(
        player.clock.dropped_frames, 0,
        "Zero dropped frames required for cached 1080p 24fps sequence playback"
    );

    // Benchmark 2: Scrub Latency < 100 ms
    let mut total_scrub_ms = 0.0;
    let scrub_targets = [1, 50, 120, 240, 15, 88, 200, 30, 180, 5];

    for &target in &scrub_targets {
        let t0 = Instant::now();
        player.seek_and_load(target);
        let elapsed_ms = (Instant::now() - t0).as_secs_f64() * 1000.0;
        assert!(
            elapsed_ms < 100.0,
            "Scrub latency to frame {} must be under 100 ms (actual: {:.2} ms)",
            target,
            elapsed_ms
        );
        total_scrub_ms += elapsed_ms;
    }

    let avg_scrub = total_scrub_ms / scrub_targets.len() as f64;
    assert!(
        avg_scrub < 10.0,
        "Average cached scrub latency must be well under 10 ms (actual: {:.2} ms)",
        avg_scrub
    );

    // Benchmark 3: Performance HUD statistics
    let stats = player.get_hud_stats();
    assert_eq!(stats.dropped_frames, 0);
    assert_eq!(stats.drop_rate_pct, 0.0);
    assert!(stats.cached_count > 0);
    assert!(stats.ram_usage_mb > 0.0);
}

#[test]
fn test_clock_loop_wrap_does_not_drop_frames() {
    let mut clock = PlaybackClock::new(1, 10, 24.0);
    clock.seek(10);
    clock.play();

    let t0 = Instant::now();

    // After 50ms at 24fps = 1.2 frames -> frame advances from 10 to 1
    let (f, changed) = clock.update(t0 + Duration::from_millis(50), true);
    assert!(changed);
    assert_eq!(f, 1, "Frame 10 must wrap seamlessly to frame 1");
    assert_eq!(
        clock.dropped_frames, 0,
        "Seamless loop wrap must NOT increment dropped_frames"
    );

    // After 170ms at 24fps = 4.08 frames -> advances from 1 to 4 (skipping frames 2 and 3)
    let (f2, _) = clock.update(t0 + Duration::from_millis(170), true);
    assert_eq!(f2, 4);
    assert_eq!(
        clock.dropped_frames, 2,
        "Skipping frames 2 and 3 must increment dropped_frames by exactly 2"
    );

    // Test reverse loop wrap (25ms at 24fps = 0.6 frames backward -> wraps from frame 1 to frame 10)
    let mut rev_clock = PlaybackClock::new(1, 10, 24.0);
    rev_clock.seek(1);
    rev_clock.set_shuttle(-1);
    rev_clock.play();

    let (rf, r_changed) = rev_clock.update(t0 + Duration::from_millis(25), true);
    assert!(r_changed);
    assert_eq!(
        rf, 10,
        "Frame 1 must wrap seamlessly to frame 10 in reverse"
    );
    assert_eq!(
        rev_clock.dropped_frames, 0,
        "Reverse loop wrap must NOT increment dropped_frames"
    );
}

#[test]
fn test_ring_buffer_loop_wrap_read_ahead() {
    let mut ring = ReadAheadRingBuffer::new(ReadAheadConfig {
        read_ahead_seconds: 0.5, // 12 frames at 24fps
        max_in_flight: 8,
    });

    // Playing near the end of a 1..100 sequence at frame 96
    ring.update_priority(96, 1, 100, 24.0, true, true, &[]);

    // Must queue: [96 (if not cached), 97, 98, 99, 100, 1, 2, 3, ...]
    let mut queued = Vec::new();
    while let Some(f) = ring.pop_next_to_decode() {
        queued.push(f);
    }

    assert!(queued.contains(&97));
    assert!(queued.contains(&100));
    assert!(
        queued.contains(&1),
        "Ring buffer must wrap around into frame 1 for seamless looping"
    );
    assert!(
        queued.contains(&2),
        "Ring buffer must read ahead into frame 2 across loop boundary"
    );
}

#[test]
fn test_proxy_ffmpeg_hashes_and_thread_safe_status() {
    // Verify #### is converted to %04d for ffmpeg
    let args = ProxyManager::build_ffmpeg_args(
        "/renders/shot/frame_####.exr",
        1,
        24.0,
        Path::new("/renders/proxy.mp4"),
    );
    let input_idx = args
        .iter()
        .position(|a| a == "-i")
        .expect("-i flag missing");
    assert_eq!(args[input_idx + 1], "/renders/shot/frame_%04d.exr");

    // Verify ##### is converted to %05d
    let args5 = ProxyManager::build_ffmpeg_args(
        "/renders/shot/f_#####.png",
        1,
        24.0,
        Path::new("/renders/proxy.mp4"),
    );
    let input_idx5 = args5
        .iter()
        .position(|a| a == "-i")
        .expect("-i flag missing");
    assert_eq!(args5[input_idx5 + 1], "/renders/shot/f_%05d.png");

    // Verify ProxyManager thread-safe status
    let proxy = ProxyManager::new();
    assert_eq!(proxy.status(), rn_app::player::proxy::ProxyStatus::Inactive);
    assert!(!proxy.is_ready());

    proxy.set_status(rn_app::player::proxy::ProxyStatus::Ready(PathBuf::from(
        "/renders/proxy.mp4",
    )));
    assert!(proxy.is_ready());
    assert_eq!(
        proxy.status(),
        rn_app::player::proxy::ProxyStatus::Ready(PathBuf::from("/renders/proxy.mp4"))
    );
}

#[test]
fn test_real_frames_sequence_scrubbing_benchmark() {
    let mut scratch = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    scratch.pop(); // crates/
    scratch.pop(); // root/
    scratch.push("target");
    scratch.push("bench_scratch_frames");
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).expect("create bench scratch");

    // Write 10 real 1080p PNG frames to disk
    println!("Writing 10 real 1080p PNG frames to disk for benchmark...");
    for f in 1..=10 {
        let frame_path = scratch.join(format!("frame_{:04}.png", f));
        let mut img = image::RgbaImage::new(1920, 1080);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            let r = ((f * 25) % 256) as u8;
            let g = (x % 256) as u8;
            let b = (y % 256) as u8;
            *pixel = image::Rgba([r, g, b, 255]);
        }
        img.save_with_format(&frame_path, image::ImageFormat::Png)
            .expect("save real test frame");
    }

    let mut player = SequencePlayer::new(1, 10, 24.0);
    player.load_sequence(&scratch, "frame_####.png", 1, 10, 24.0);

    // 1. Cold uncached scrub latency across all 10 real frames
    let mut uncached_latencies = Vec::new();
    for f in 1..=10 {
        let t0 = Instant::now();
        player.seek_and_load(f);
        let elapsed_ms = (Instant::now() - t0).as_secs_f64() * 1000.0;
        uncached_latencies.push(elapsed_ms);
    }
    let avg_uncached_ms = uncached_latencies.iter().sum::<f64>() / uncached_latencies.len() as f64;
    println!(
        "  ✓ Real 1080p PNG Uncached Scrub Latency: avg={:.2} ms (max={:.2} ms, min={:.2} ms)",
        avg_uncached_ms,
        uncached_latencies
            .iter()
            .cloned()
            .fold(f64::NEG_INFINITY, f64::max),
        uncached_latencies
            .iter()
            .cloned()
            .fold(f64::INFINITY, f64::min),
    );

    // 2. Warm cached scrub latency across 100 rapid scrub seeks (timeline dragging)
    let scrub_pattern = [1, 5, 8, 2, 10, 3, 7, 4, 9, 6];
    let mut cached_latencies = Vec::new();
    let warm_bench_start = Instant::now();
    for _ in 0..10 {
        for &target in &scrub_pattern {
            let t0 = Instant::now();
            player.seek_and_load(target);
            let elapsed_ms = (Instant::now() - t0).as_secs_f64() * 1000.0;
            cached_latencies.push(elapsed_ms);
        }
    }
    let total_warm_time_secs = (Instant::now() - warm_bench_start).as_secs_f64();
    let scrubbing_fps = 100.0 / total_warm_time_secs;
    let avg_cached_ms = cached_latencies.iter().sum::<f64>() / cached_latencies.len() as f64;
    println!(
        "  ✓ Real 1080p PNG Warm Scrub Latency: avg={:.3} ms, Scrubbing FPS={:.1}",
        avg_cached_ms, scrubbing_fps
    );

    // 3. Realtime playback benchmark
    player.clock.play();
    let t_play = Instant::now();
    let frame_dur = Duration::from_micros((1_000_000.0 / 24.0) as u64);
    for i in 0..10 {
        player.tick(t_play + frame_dur * i);
    }

    let stats = player.get_hud_stats();
    println!(
        "  ✓ Real Frame HUD Stats: dropped={}, drop_rate={:.1}%, cached={}, ram_usage={:.2} MB",
        stats.dropped_frames, stats.drop_rate_pct, stats.cached_count, stats.ram_usage_mb
    );

    assert_eq!(
        stats.dropped_frames, 0,
        "Real frame playback must not drop frames"
    );
    assert_eq!(stats.drop_rate_pct, 0.0);
    assert_eq!(
        stats.cached_count, 10,
        "All 10 frames should reside in cache"
    );
    assert!(
        stats.ram_usage_mb > 10.0,
        "10 proxy-first 1080p frames (Auto proxy capped at 1280 px) still occupy tens of MB RAM"
    );
    assert!(
        avg_cached_ms < 5.0,
        "Cached scrub latency must be under 5 ms"
    );
}
