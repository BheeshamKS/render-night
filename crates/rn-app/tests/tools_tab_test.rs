// Render Night - F3-6 / F4: every Tools item works or is gone
// SPDX-License-Identifier: GPL-3.0-or-later

use rn_app::state::{AppState, ModalState};
use rn_app::tool_kinds::{ToolKind, ToolModal, TOOL_SPECS};

#[test]
fn presets_tool_opens_the_presets_manager() {
    let mut state = AppState::new();
    state.open_presets_manager();
    assert!(matches!(
        state.active_modal,
        Some(ModalState::PresetsManager)
    ));
    assert!(state.tool_modal_is_open(ToolModal::Presets));
}

#[test]
fn converter_tool_opens_the_converter() {
    let mut state = AppState::new();
    state.open_converter();
    assert!(matches!(state.active_modal, Some(ModalState::Converter)));
    assert!(state.tool_modal_is_open(ToolModal::Converter));
}

#[test]
fn every_tool_card_opens_its_modal_through_the_registry() {
    for spec in TOOL_SPECS {
        let mut state = AppState::new();
        state.open_tool(spec.kind);
        assert!(
            state.tool_modal_is_open(spec.modal),
            "card {} opened the wrong modal",
            spec.button_id
        );
    }
    assert!(TOOL_SPECS.iter().any(|s| s.kind == ToolKind::Converter));
}

#[test]
fn no_tool_card_ships_without_a_handler() {
    let src = include_str!("../src/ui/tools_view.rs");
    let kinds = include_str!("../src/tool_kinds.rs");

    // The converter card is back because it now runs real ffmpeg jobs.
    assert!(kinds.contains("btn-open-converter"));
    assert!(kinds.contains("open_converter"));
    assert!(kinds.contains("\"Format & Proxy Converter\""));
    assert!(src.contains("TOOL_SPECS"));
    assert!(src.contains("open_tool"));

    // The sequence player card is still gone: it has no frame source yet.
    assert!(!kinds.contains("\"High-Speed Sequence Player\""));
    assert!(!kinds.contains("Launch Sequence Player"));
    assert!(!src.contains("\"High-Speed Sequence Player\""));

    // Every Button in this view must carry an on_click.
    for chunk in src.split("Button()").skip(1) {
        let head = &chunk[..chunk.len().min(300)];
        assert!(
            head.contains("on_click"),
            "a Tools button has no handler: {head}"
        );
    }
}
