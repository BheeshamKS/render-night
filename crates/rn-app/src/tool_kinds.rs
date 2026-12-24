// Render Night - Tool card registry for the Tools grid
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The Tools grid renders one card per entry in `TOOL_SPECS`. Each card opens a
// real handler through `AppState::open_tool(kind)`. There is one sequence tool
// (the merged Sequence Viewer: view, grade, convert and video export); the
// preset manager edits `state.presets`. Nothing here draws its own handler.

use crate::state::{AppState, ModalState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    /// Sequence Viewer: view, grade and convert a sequence in one screen.
    SequenceViewer,
    /// Render Presets Manager: create/export/import presets.
    Presets,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolModal {
    SequenceViewer,
    Presets,
}

#[derive(Debug, Clone, Copy)]
pub struct ToolSpec {
    pub kind: ToolKind,
    pub badge: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// Widget test id of the card button; e2e clicks this id.
    pub button_id: &'static str,
    pub button_label: &'static str,
    pub modal: ToolModal,
}

pub const TOOL_SPECS: [ToolSpec; 2] = [
    ToolSpec {
        kind: ToolKind::SequenceViewer,
        badge: "VIEW",
        title: "Sequence Viewer",
        description: "Open a rendered frame sequence or video: scrub the timeline, play with transport keys, grade with LightCraft, and export graded frames or a video with ffmpeg. One tool for viewing, grading and converting.",
        button_id: "btn-open-sequence",
        button_label: "Open Sequence…",
        modal: ToolModal::SequenceViewer,
    },
    ToolSpec {
        kind: ToolKind::Presets,
        badge: "PROFILES",
        title: "Render Presets Manager",
        description: "Create, export and import reusable override profiles across scenes, and copy overrides between jobs with engine compatibility checks.",
        button_id: "btn-open-presets",
        button_label: "Manage Presets",
        modal: ToolModal::Presets,
    },
];

impl AppState {
    /// Open the handler for a tool card. This is the single entry point the
    /// Tools grid calls for every card.
    pub fn open_tool(&mut self, kind: ToolKind) {
        match kind {
            ToolKind::SequenceViewer => self.prompt_sequence_folder(),
            ToolKind::Presets => self.open_presets_manager(),
        }
    }

    /// Open a tool from its `ToolModal` descriptor.
    pub fn open_tool_modal(&mut self, modal: ToolModal) {
        match modal {
            ToolModal::SequenceViewer => self.prompt_sequence_folder(),
            ToolModal::Presets => self.open_presets_manager(),
        }
    }

    /// True when the handler for this tool is open.
    pub fn tool_modal_is_open(&self, modal: ToolModal) -> bool {
        match modal {
            ToolModal::SequenceViewer => self.grade.is_some() || self.is_sequence_player_open,
            ToolModal::Presets => matches!(self.active_modal, Some(ModalState::PresetsManager)),
        }
    }
}
