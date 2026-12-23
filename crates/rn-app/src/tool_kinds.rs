// Render Night - Tool card registry and job-kind interface for the Tools grid
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The Tools grid renders one card per entry in `TOOL_SPECS`. Each card opens a
// real modal through `AppState::open_tool(kind)`. The converter modal adds real
// `JobKind::Convert` entries to the queue engine (`rn_core::convert`); the
// presets modal edits `state.presets`. Nothing here draws its own handler.

use crate::state::{AppState, ModalState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    /// Format & Proxy Converter: real ffmpeg jobs (`JobKind::Convert`).
    Converter,
    /// Render Presets Manager: create/export/import presets.
    Presets,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolModal {
    Converter,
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
        kind: ToolKind::Converter,
        badge: "MEDIA",
        title: "Format & Proxy Converter",
        description: "Convert an image sequence to MP4 (H.264/H.265), ProRes, WebM or a 1280 px H.264 proxy with real ffmpeg. Jobs run in the queue with progress, ETA, cancel and history.",
        button_id: "btn-open-converter",
        button_label: "Open Converter",
        modal: ToolModal::Converter,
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
    /// Open the modal for a tool card. This is the single entry point the
    /// Tools grid calls for every card.
    pub fn open_tool(&mut self, kind: ToolKind) {
        match kind {
            ToolKind::Converter => self.open_converter(),
            ToolKind::Presets => self.open_presets_manager(),
        }
    }

    /// Open a tool modal from its `ToolModal` descriptor.
    pub fn open_tool_modal(&mut self, modal: ToolModal) {
        match modal {
            ToolModal::Converter => self.open_converter(),
            ToolModal::Presets => self.open_presets_manager(),
        }
    }

    /// True when the modal for this tool is open.
    pub fn tool_modal_is_open(&self, modal: ToolModal) -> bool {
        matches!(
            (&self.active_modal, modal),
            (Some(ModalState::Converter), ToolModal::Converter)
                | (Some(ModalState::PresetsManager), ToolModal::Presets)
        )
    }
}
