// Render Night - F4 Tools: every Tools card works; one merged Sequence Viewer
// SPDX-License-Identifier: GPL-3.0-or-later

use rn_app::state::{AppState, ModalState};
use rn_app::tool_kinds::{ToolKind, ToolModal, TOOL_SPECS};
use rn_app::MockFileDialog;

fn write_frame(dir: &std::path::Path) {
    std::fs::create_dir_all(dir).unwrap();
    let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([40, 80, 120, 255]));
    img.save_with_format(dir.join("shot_0001.png"), image::ImageFormat::Png)
        .unwrap();
}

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
fn every_tool_card_opens_its_handler_through_the_registry() {
    let tmp = tempfile::tempdir().unwrap();
    let frames = tmp.path().join("frames");
    write_frame(&frames);
    for spec in TOOL_SPECS {
        let mut state = AppState::new().with_app_data_dir(tmp.path().join("data"));
        if spec.kind == ToolKind::SequenceViewer {
            let dialog = std::sync::Arc::new(MockFileDialog::new());
            dialog.set_frame_folder(Some(frames.clone()));
            state = state.with_file_dialog(dialog);
        }
        state.open_tool(spec.kind);
        state.wait_for_file_picker();
        assert!(
            state.tool_modal_is_open(spec.modal),
            "card {} opened the wrong handler",
            spec.button_id
        );
    }
    assert!(TOOL_SPECS
        .iter()
        .any(|s| s.kind == ToolKind::SequenceViewer));
    assert_eq!(TOOL_SPECS.len(), 2, "Tools must show one sequence tool");
}

#[test]
fn every_tools_card_has_a_real_handler() {
    let src = include_str!("../src/ui/tools_view.rs");
    let kinds = include_str!("../src/tool_kinds.rs");

    // One Sequence Viewer card (view + grade + convert) and Presets.
    assert!(src.contains("btn-open-sequence"));
    assert!(src.contains("prompt_sequence_folder"));
    assert!(src.contains("btn-open-presets"));
    assert!(src.contains("open_presets_manager"));
    assert!(!src.contains("btn-open-converter"));
    assert!(!src.contains("btn-open-sequence-player"));
    assert!(!src.contains("btn-open-grade"));
    assert!(kinds.contains("btn-open-sequence"));
    assert!(kinds.contains("\"Sequence Viewer\""));
    assert!(!kinds.contains("Converter"));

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
fn sequence_viewer_card_uses_the_native_folder_picker() {
    let tmp = tempfile::tempdir().unwrap();
    let frames = tmp.path().join("frames");
    write_frame(&frames);
    let dialog = std::sync::Arc::new(MockFileDialog::new());
    dialog.set_frame_folder(Some(frames.clone()));
    let mut state = AppState::new()
        .with_app_data_dir(tmp.path().join("data"))
        .with_file_dialog(dialog);
    state.open_tool(ToolKind::SequenceViewer);
    state.wait_for_file_picker();
    let g = state.grade.as_ref().expect("Sequence Viewer opened");
    assert_eq!(g.sequence_dir.as_path(), frames.as_path());
    assert_eq!(g.frames.len(), 1);
    assert!(state.tool_modal_is_open(ToolModal::SequenceViewer));
}
