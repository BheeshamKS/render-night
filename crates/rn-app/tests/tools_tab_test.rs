// Render Night - F4 Tools: every Tools card works, Grade card reserved
// SPDX-License-Identifier: GPL-3.0-or-later

use rn_app::state::{AppState, ModalState};
use rn_app::tool_kinds::{ToolKind, ToolModal, TOOL_SPECS};
use rn_app::ui::tools_view::QUICK_GRADE_ENTRY_AVAILABLE;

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
fn every_tools_card_has_a_real_handler() {
    let src = include_str!("../src/ui/tools_view.rs");
    let kinds = include_str!("../src/tool_kinds.rs");

    // Sequence Player, Converter and Presets are all real cards now, and the
    // Converter card runs real ffmpeg jobs through `ModalState::Converter`.
    assert!(src.contains("btn-open-sequence-player"));
    assert!(src.contains("prompt_sequence_folder"));
    assert!(src.contains("btn-open-converter"));
    assert!(src.contains("open_converter"));
    assert!(src.contains("btn-open-presets"));
    assert!(src.contains("open_presets_manager"));
    assert!(kinds.contains("btn-open-converter"));
    assert!(kinds.contains("\"Format & Proxy Converter\""));


    // Every Button in this view must carry an on_click.
    for chunk in src.split("Button()").skip(1) {
        let head = &chunk[..chunk.len().min(400)];
        assert!(
            head.contains("on_click"),
            "a Tools button has no handler: {head}"
        );
    }
}

#[test]
fn no_grade_card_without_a_grade_screen() {
    // Quick Grade lives on rn/grade-g0 and is not merged into this base.
    // The entry point is reserved; no Grade card or button is shown.
    assert!(!std::hint::black_box(QUICK_GRADE_ENTRY_AVAILABLE));
    let src = include_str!("../src/ui/tools_view.rs");
    assert!(!src.contains("btn-open-grade"));
    assert!(!src.contains("\"Grade\""));
}
