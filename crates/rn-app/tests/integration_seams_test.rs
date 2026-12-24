// Render Night - Overhaul integration seams (Settings -> live pool, viewer
// viewport/filmstrip, playback preview)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};

use blenderui::geometry::Bounds;
use rn_app::grade::ViewerMode;
use rn_app::state::AppState;

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/integration_seams_scratch")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn write_frames(dir: &Path, count: usize) {
    std::fs::create_dir_all(dir).expect("frames dir");
    for f in 1..=count {
        let mut img = image::RgbImage::new(8, 8);
        for pixel in img.pixels_mut() {
            *pixel = image::Rgb([(f * 3) as u8, 90, 140]);
        }
        image::DynamicImage::ImageRgb8(img)
            .save_with_format(
                dir.join(format!("shot_{f:04}.png")),
                image::ImageFormat::Png,
            )
            .expect("write png");
    }
}

#[test]
fn perf_settings_apply_without_a_restart_and_persist_to_config_json() {
    let dir = scratch("perf");
    let data = dir.join("data");
    let mut state = AppState::new().with_app_data_dir(data.clone());

    // A live pool picks up the new worker count at once, not on restart.
    state.preview_decode_pool = Some(rn_app::player::DecodePool::new(1));
    state.set_background_thread_limit(7);
    assert_eq!(state.effective_worker_threads(), 7);
    assert_eq!(
        state.preview_decode_pool.as_ref().expect("pool").workers(),
        7,
        "the live pool changed with the setting"
    );

    state.set_ram_cache_budget_gb(2);
    assert_eq!(state.effective_worker_threads(), 7);
    assert_eq!(state.ui_config.worker_threads, 7);
    assert!(state.ui_config.ram_cache_budget_gb <= 2.0);

    state.set_viewer_default_proxy("quarter");
    assert_eq!(
        state.viewer_proxy_mode(),
        rn_app::state::ViewerProxy::Quarter
    );
    assert_eq!(state.ui_config.viewer_default_proxy.key(), "quarter");

    // config.json holds the same values (the live viewer/splitter store).
    let loaded = rn_core::config::AppConfig::load(&data);
    assert_eq!(loaded.worker_threads, 7);
    assert_eq!(loaded.viewer_default_proxy.key(), "quarter");
    assert!(loaded.ram_cache_budget_gb <= 2.0);

    // settings.json holds them too (the Settings page store).
    let mut reloaded = AppState::new().with_app_data_dir(data);
    reloaded.load_user_config();
    assert_eq!(reloaded.background_thread_limit, 7);
    assert_eq!(reloaded.memory_cache_budget_gb, 2);
    assert_eq!(reloaded.viewer_default_proxy, "quarter");
}

#[test]
fn grade_viewer_takes_its_proxy_from_the_persisted_default() {
    let dir = scratch("proxy");
    let frames = dir.join("frames");
    write_frames(&frames, 4);
    let data = dir.join("data");
    let mut state = AppState::new().with_app_data_dir(data);
    state.set_viewer_default_proxy("half");

    state.open_grade_session(&frames).expect("open viewer");
    let g = state.grade.as_ref().expect("viewer session");
    assert_eq!(g.proxy, rn_app::state::ViewerProxy::Half);
}

#[test]
fn redraw_pushes_the_viewport_edge_and_the_visible_filmstrip_window() {
    let dir = scratch("viewport");
    let frames = dir.join("frames");
    write_frames(&frames, 40);
    let data = dir.join("data");
    let mut state = AppState::new().with_app_data_dir(data);
    state.open_grade_session(&frames).expect("open viewer");

    // Simulate the painted timeline bounds the filmstrip layout uses.
    {
        let g = state.grade.as_mut().expect("viewer session");
        g.frame_index = 20;
        g.timeline.zoom = 4.0;
        g.bounds.lock().expect("bounds").insert(
            "grade-timeline".to_string(),
            Bounds {
                origin: blenderui::geometry::point(0.0, 400.0),
                size: blenderui::geometry::size(300.0, 90.0),
            },
        );
    }
    state.sync_grade_viewport(1280.0, 800.0);

    let g = state.grade.as_ref().expect("viewer session");
    assert_eq!(g.viewport_edge, 1280, "Auto proxy follows the real edge");
    assert!(
        g.filmstrip_start > 0,
        "frame 20 with a 300 px strip starts the window past 0 (start={})",
        g.filmstrip_start
    );
    assert!(
        g.filmstrip_visible > 0 && g.filmstrip_visible < g.frames.len(),
        "only the on-screen thumbnails are visible (visible={})",
        g.filmstrip_visible
    );
}

#[test]
fn the_viewer_opens_in_player_mode_and_switches_to_grade_mode() {
    let dir = scratch("mode");
    let frames = dir.join("frames");
    write_frames(&frames, 3);
    let mut state = AppState::new().with_app_data_dir(dir.join("data"));
    state.open_grade_session(&frames).expect("open viewer");
    assert_eq!(
        state.grade.as_ref().expect("session").viewer_mode,
        ViewerMode::Player,
        "VLC-first default"
    );
    state.grade.as_mut().expect("session").viewer_mode = ViewerMode::Grade;
    assert_eq!(
        state.grade.as_ref().expect("session").viewer_mode,
        ViewerMode::Grade
    );
}

#[test]
fn grade_redraw_drains_preview_results_while_playing() {
    let dir = scratch("playback");
    let frames = dir.join("frames");
    write_frames(&frames, 3);
    let mut state = AppState::new().with_app_data_dir(dir.join("data"));
    state.open_grade_session(&frames).expect("open viewer");
    if let Some(g) = state.grade.as_mut() {
        g.timeline.playing = true;
    }
    // The redraw path calls this every frame, playback included; it must not
    // depend on playback being stopped.
    state.poll_grade_preview();
    assert!(
        state.grade.as_ref().expect("session").timeline.playing,
        "playback still running after the preview drain"
    );
}
