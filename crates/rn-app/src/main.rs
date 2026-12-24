// Render Night - Desktop Application Executable
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use blenderui::geometry::{px, Bounds, Point, Size};
use blenderui::window::{Application, TitlebarOptions, WeakEntity, WindowBounds, WindowOptions};

use rn_app::screenshots::run_full_audit_suite;
use rn_app::state::AppState;
use rn_app::ui::AppView;

/// Lets the window-closed callback reach the root view to stop a running
/// render before the process exits.
#[derive(Clone, Copy)]
struct CloseHook {
    view: WeakEntity<AppView>,
}

fn main() {
    // Quiet-mode guard: RN_TEST_MODE=1 may only draw on the private Xvfb display
    // named by RN_TEST_DISPLAY. Never touch the user's real session.
    if let Err(msg) = rn_app::enforce_test_display_guard() {
        eprintln!("{msg}");
        std::process::exit(2);
    }
    rn_app::install_panic_hook();
    rn_app::EventTracer::init();
    rn_app::trace_event!(
        "SYSTEM",
        "Render Night GUI starting - version {}",
        env!("RN_FULL_VERSION")
    );
    rn_app::init_fonts();
    let args: Vec<String> = std::env::args().collect();

    // Handle version flag
    if args
        .iter()
        .any(|a| a == "--version" || a == "-V" || a == "-v")
    {
        println!("render-night-gui {}", env!("RN_FULL_VERSION"));
        return;
    }

    // Handle system diagnostics flag
    if args.iter().any(|a| a == "--doctor") {
        let report = rn_core::diagnostics::run_diagnostics(None);
        println!("{}", report.to_markdown());
        return;
    }

    // Automatic layout lint: checks the real laid-out frames for text clipping,
    // widget overlap and floating layers over controls. See layout_lint.rs.
    if args.iter().any(|a| a == "--layout-lint") {
        let value_of = |flag: &str| -> Option<String> {
            args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
        };
        let out = value_of("--out");
        let out_path = out.as_deref().map(Path::new);
        let matrix = value_of("--matrix").unwrap_or_else(|| "reduced".to_string());
        let headless = args.iter().any(|a| a == "--headless");
        if let Some(screen) = value_of("--screen") {
            let size = value_of("--size").unwrap_or_else(|| "1280x800".to_string());
            let (w, h) = size
                .split_once('x')
                .and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?)))
                .unwrap_or((1280.0, 800.0));
            let scale = value_of("--scale")
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(1.0);
            let code = rn_app::layout_lint::run_headless_single(&screen, w, h, scale, out_path);
            std::process::exit(code);
        }
        let code = rn_app::layout_lint::run_cli(out_path, &matrix, headless);
        std::process::exit(code);
    }

    // Check for quick smoke test mode (draws 1 frame, verifies pixels, exits 0)
    if args.iter().any(|a| a == "--smoke-test") {
        println!("============================================================");
        println!("RENDER NIGHT: RUNNING SMOKE TEST (1 FRAME DRAW)");
        println!("============================================================");
        let state = AppState::new();
        let app = Application::headless();
        let mut drawn_pixels = 0;
        let mut width = 0;
        let mut height = 0;
        app.run(|cx| {
            let bounds = Bounds {
                origin: Point {
                    x: px(0.0),
                    y: px(0.0),
                },
                size: Size {
                    width: px(1280.0),
                    height: px(800.0),
                },
            };
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Render Night".into()),
                }),
                ..Default::default()
            };

            let win = cx
                .open_window(options, |_window, cx| cx.new(|_ctx| AppView::new(state)))
                .expect("Failed to open window for smoke test");

            let (w, h, pixels) = cx.draw(win.id);
            width = w;
            height = h;
            drawn_pixels = pixels.iter().filter(|&&p| (p & 0x00FFFFFF) != 0).count();
            cx.close_window(win.id);
        });
        println!(
            "Smoke test passed: rendered {}x{} viewport with {} non-zero pixels",
            width, height, drawn_pixels
        );
        assert!(width > 0 && height > 0, "Window dimension must be positive");
        assert!(drawn_pixels > 0, "Frame must have rendered non-zero pixels");
        std::process::exit(0);
    }

    // Check for headless audit / screenshot mode
    if args
        .iter()
        .any(|a| a == "--headless-audit" || a == "--screenshot")
    {
        println!("============================================================");
        println!("RENDER NIGHT: RUNNING HEADLESS UI SCREENSHOT AUDIT");
        println!("============================================================");

        let output_dir = Path::new("docs/screenshots");
        let results = run_full_audit_suite(output_dir);

        for (name, w, h, pixels) in &results {
            println!(
                "  ✓ Generated: {} ({}x{}) with {} rendered non-zero pixels",
                name, w, h, pixels
            );
        }

        println!("============================================================");
        println!(
            "SUCCESS: All {} UI screenshots captured in {}",
            results.len(),
            output_dir.display()
        );
        println!("============================================================");
        return;
    }

    // Interactive GUI mode
    let mut state = AppState::new();
    if args.iter().any(|a| a == "--demo") {
        state.load_acceptance_scenario();
    }

    // The automation socket is a Unix socket, so it exists only on Unix.
    #[cfg(unix)]
    let automation_socket = args
        .windows(2)
        .find(|w| w[0] == "--automation")
        .map(|w| std::path::PathBuf::from(&w[1]));

    // Positional path (or `--view <path>`, used by the CLI) opens the merged
    // Sequence Viewer on a folder, frame or video.
    let mut view_arg: Option<std::path::PathBuf> = None;
    let mut idx = 1;
    while idx < args.len() {
        let a = args[idx].as_str();
        if matches!(
            a,
            "--automation" | "--out" | "--matrix" | "--screen" | "--size" | "--scale"
        ) {
            idx += 2;
            continue;
        }
        if a == "--view" {
            if let Some(p) = args.get(idx + 1) {
                view_arg = Some(std::path::PathBuf::from(p));
            }
            idx += 2;
            continue;
        }
        if !a.starts_with('-') && !a.ends_with(".blend") && view_arg.is_none() {
            view_arg = Some(std::path::PathBuf::from(a));
        }
        idx += 1;
    }
    if let Some(path) = view_arg {
        state.open_viewer_path(&path);
    }

    let blend_args: Vec<std::path::PathBuf> = args
        .iter()
        .skip(1)
        .filter(|a| !a.starts_with('-') && a.ends_with(".blend"))
        .map(std::path::PathBuf::from)
        .collect();
    if !blend_args.is_empty() {
        rn_app::trace_event!(
            "INPUT",
            "CLI args specified {} .blend file(s): {:?}",
            blend_args.len(),
            blend_args
        );
        state.add_blend_files(blend_args);
    }

    let has_display = std::env::var("DISPLAY").is_ok()
        || std::env::var("WAYLAND_DISPLAY").is_ok()
        || cfg!(target_os = "windows")
        || cfg!(target_os = "macos");

    if !has_display {
        println!("Notice: No DISPLAY/Wayland session detected on host.");
        println!("Running headless screenshot suite instead (--headless-audit)...");
        let output_dir = Path::new("docs/screenshots");
        let results = run_full_audit_suite(output_dir);
        println!("Rendered {} audit screenshots successfully.", results.len());
        return;
    }

    blenderui::set_theme("dark");

    let app = Application::new();
    app.run(move |cx| {
        let ui_sender = cx.ui_sender();
        let _watchdog = rn_app::start_watchdog(Some(ui_sender.clone()));
        // The queue engine is what actually renders; without attaching it
        // Start Queue only flipped flags in the UI.
        state.init_engine(Some(ui_sender.clone()));
        // Find ffmpeg/ffprobe, or download a pinned static build into the app's
        // own data folder. No package manager, no sudo, no prompt. Test mode
        // never downloads: the e2e suites must not touch the network.
        if std::env::var("RN_TEST_MODE").is_err() {
            state.start_ffmpeg_setup_if_missing();
        }

        #[cfg(unix)]
        let auto_sock = automation_socket.clone();
        #[cfg(unix)]
        let auto_sender = ui_sender.clone();

        let bounds = Bounds {
            origin: Point {
                x: px(100.0),
                y: px(100.0),
            },
            size: Size {
                width: px(1280.0),
                height: px(800.0),
            },
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Render Night".into()),
            }),
            ..Default::default()
        };

        if let Ok(win) = cx.open_window(options, |_window, cx| {
            let entity = cx.new(|_ctx| AppView::new(state));
            #[cfg(unix)]
            if let Some(ref sock) = auto_sock {
                let _ = rn_app::start_automation_server(sock, auto_sender, entity.downgrade());
            }
            entity
        }) {
            // The automation socket reports widget bounds in this window so a
            // test driver can click real OS input on the exact coordinates the
            // app drew.
            #[cfg(unix)]
            cx.set_global(rn_app::automation::AutomationWindowId(win.id));
            cx.set_global(CloseHook {
                view: win.root().downgrade(),
            });
        }

        // Closing the window must actually quit: stop an in-flight render
        // (killing the Blender child synchronously), persist the queue and end
        // the event loop. Without this the title-bar X did nothing.
        // Losing window focus clears any tooltip that was left on screen.
        let activation_hook = cx.try_global::<CloseHook>().copied();
        cx.on_window_activation(move |_id, active, app| {
            if active {
                return;
            }
            if let Some(CloseHook { view }) = activation_hook {
                view.update(app, |view, cx| {
                    if view.state.dismiss_tooltip() {
                        cx.notify();
                    }
                });
            }
        });

        cx.on_window_closed(|_id, app| {
            let hook = app.try_global::<CloseHook>().copied();
            rn_app::trace_event!("SYSTEM", "window closed -> stopping render and quitting");
            if let Some(CloseHook { view }) = hook {
                view.update(app, |view, _cx| view.state.shutdown_blocking());
            }
            app.quit();
        });
    });
}
