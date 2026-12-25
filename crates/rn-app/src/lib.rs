// Render Night - Desktop Application Library
// SPDX-License-Identifier: GPL-3.0-or-later

#[cfg(unix)]
pub mod automation;
pub mod decode;
pub mod file_dialog;
pub mod frame_disk;
pub mod grade;
pub mod guards;
pub mod layout_lint;
pub mod panic_hook;
pub mod player;
pub mod screenshots;
pub mod state;
pub mod tool_kinds;
pub mod tracer;
pub mod ui;
pub mod user_config;
pub mod watchdog;

#[cfg(unix)]
pub use automation::{start_automation_server, stop_automation_server};
pub use file_dialog::{
    default_dialog_service, FileDialogService, MockFileDialog, NativeFileDialog,
};
pub use guards::enforce_test_display_guard;
pub use panic_hook::install_panic_hook;
pub use player::SequencePlayer;
pub use screenshots::{capture_view, run_full_audit_suite};
pub use state::AppState;
pub use tracer::EventTracer;
pub use ui::AppView;
pub use watchdog::{is_stalled, last_ui_tick, record_ui_tick, start_watchdog, stop_watchdog};

/// Register the first readable font file as `family`. Returns true on success.
fn register_font(family: &str, candidates: &[&str]) -> bool {
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            if let Ok(fam) = std::ffi::CString::new(family) {
                unsafe {
                    blenderui_sys::BUI_text_add_font(
                        fam.as_ptr(),
                        0,
                        bytes.as_ptr() as *const _,
                        bytes.len() as i32,
                    );
                }
                return true;
            }
        }
    }
    false
}

/// Initialize system fallback fonts if available.
///
/// The only non-Latin text the UI shows is scene filenames, so the fallback is
/// best-effort: DejaVu for symbols, an Arabic/Urdu-capable face for those names.
pub fn init_fonts() {
    register_font(
        "dejavu",
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            r"C:\Windows\Fonts\seguisym.ttf",
        ],
    );
    // Mixed filenames need one face with both Arabic/Urdu and Latin glyphs:
    // Noto Sans Arabic alone has no Latin letters (e.g. ".blend" becomes tofu).
    register_font(
        "arabic",
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
            "/usr/share/fonts/noto/NotoSansArabic-Regular.ttf",
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\tahoma.ttf",
            r"C:\Windows\Fonts\arial.ttf",
        ],
    );
}
