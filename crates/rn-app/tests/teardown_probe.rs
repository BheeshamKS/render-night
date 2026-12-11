// Render Night - minimal teardown repro (experiment, not shipped)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Opens and closes N headless windows in one process, then exits. Set
// RN_TEARDOWN_WINDOWS to choose N. On Windows the process dies at exit with
// STATUS_ACCESS_VIOLATION (0xc0000005) once N is large enough.

use blenderui::geometry::{px, Bounds, Point, Size};
use blenderui::window::{Application, WindowBounds, WindowOptions};

use rn_app::init_fonts;
use rn_app::state::AppState;
use rn_app::ui::AppView;

#[test]
fn open_and_close_many_headless_windows() {
    init_fonts();
    let n: usize = std::env::var("RN_TEARDOWN_WINDOWS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(18);

    for i in 0..n {
        let state = AppState::new();
        let app = Application::headless();
        app.run(|cx| {
            let bounds = Bounds {
                origin: Point {
                    x: px(0.0),
                    y: px(0.0),
                },
                size: Size {
                    width: px(1100.0),
                    height: px(700.0),
                },
            };
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            let win = cx
                .open_window(options, |_window, cx| cx.new(|_ctx| AppView::new(state)))
                .expect("Failed to open window");
            let (w, h, _pixels) = cx.draw(win.id);
            assert!(w > 0 && h > 0, "window must draw");
            cx.close_window(win.id);
        });
        eprintln!("teardown probe: window {}/{} closed", i + 1, n);
    }
}
