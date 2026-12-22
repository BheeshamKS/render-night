// Render Night - F3-6: every Tools item works or is gone
// SPDX-License-Identifier: GPL-3.0-or-later

use rn_app::state::{AppState, ModalState};

#[test]
fn presets_tool_opens_the_presets_manager() {
    let mut state = AppState::new();
    state.open_presets_manager();
    assert!(matches!(
        state.active_modal,
        Some(ModalState::PresetsManager)
    ));
}

#[test]
fn no_tool_card_ships_without_a_handler() {
    let src = include_str!("../src/ui/tools_view.rs");

    // The only card left is the presets manager, and it has a real handler.
    assert!(src.contains("btn-open-presets"));
    assert!(src.contains("open_presets_manager"));

    // The two dead cards are gone from the UI.
    assert!(!src.contains("\"Format & Proxy Converter\""));
    assert!(!src.contains("\"High-Speed Sequence Player\""));
    assert!(!src.contains("Open Converter"));
    assert!(!src.contains("Launch Sequence Player"));

    // Every Button in this view must carry an on_click.
    for chunk in src.split("Button()").skip(1) {
        let head = &chunk[..chunk.len().min(300)];
        assert!(
            head.contains("on_click"),
            "a Tools button has no handler: {head}"
        );
    }
}
