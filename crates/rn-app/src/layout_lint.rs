// Render Night - Automatic layout lint (Phase F4)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Automatic layout lint over the real laid-out BUI frame.
//!
//! Rules (per screen, window size and UI scale):
//!  (a) no two interactive sibling nodes intersect;
//!  (b) every visible node paints inside its parent's bounds;
//!  (c) every text node fits its box at the measured font size, or wraps, or
//!      is ellipsized;
//!  (d) no node paints outside the window;
//!  (e) floating layers (modal, toast, popup, preview dock) do not cover or
//!      paint above a control they should not.
//!
//! Sizes below the minimum window size must show the resize hint instead of
//! the layout; that is checked too.

use std::path::{Path, PathBuf};

use blenderui::geometry::{px, Bounds, Point, Size};
use blenderui::window::{Application, WindowBounds, WindowOptions};
use blenderui::LayoutNode;
use serde::Serialize;

use crate::state::{
    AppState, ConsoleLogLine, ContextMenuState, DockTab, FrameTimeSample, HoveredTooltip,
    ModalState, NavItem,
};
use crate::ui::AppView;
use rn_core::schemas::history::{HistoryEntry, HistoryResult};

/// Minimum usable window size. Below this, the app shows a resize hint.
pub const MIN_WINDOW_WIDTH: f32 = 1000.0;
pub const MIN_WINDOW_HEIGHT: f32 = 640.0;

pub const FULL_SIZES: &[(f32, f32)] = &[
    (1100.0, 700.0),
    (1280.0, 800.0),
    (1366.0, 768.0),
    (1600.0, 900.0),
    (1920.0, 1080.0),
];

pub const REDUCED_SIZES: &[(f32, f32)] = &[
    // 1000x640 is the minimum usable window; it must stay in the matrix.
    (1000.0, 640.0),
    (1100.0, 700.0),
    (1280.0, 800.0),
    (1920.0, 1080.0),
];

pub const FULL_SCALES: &[f32] = &[1.0, 1.25, 1.5, 2.0];
pub const REDUCED_SCALES: &[f32] = &[1.0, 1.5];

/// Undersized windows checked for the resize hint.
pub const TOO_SMALL_SIZES: &[(f32, f32)] = &[(900.0, 600.0), (800.0, 500.0)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LintScreen {
    QueueEmpty,
    QueueThreeJobs,
    JobEditor,
    RenderMetrics,
    DockConsole,
    DockFrameTimes,
    Settings,
    SettingsDock,
    SettingsShortcuts,
    History,
    Tools,
    ContextMenu,
    Tooltip,
    Modal,
    Viewer,
    ViewerPlayer,
    ViewerPlayerFilmstrip,
    ViewerExport,
    ViewerExportVideo,
    ViewerExportNoFfmpeg,
    Toast,
    SelectedToast,
}

impl LintScreen {
    pub const ALL: &'static [LintScreen] = &[
        LintScreen::QueueEmpty,
        LintScreen::QueueThreeJobs,
        LintScreen::JobEditor,
        LintScreen::RenderMetrics,
        LintScreen::DockConsole,
        LintScreen::DockFrameTimes,
        LintScreen::Settings,
        LintScreen::SettingsDock,
        LintScreen::SettingsShortcuts,
        LintScreen::History,
        LintScreen::Tools,
        LintScreen::ContextMenu,
        LintScreen::Tooltip,
        LintScreen::Modal,
        LintScreen::Viewer,
        LintScreen::ViewerPlayer,
        LintScreen::ViewerPlayerFilmstrip,
        LintScreen::ViewerExport,
        LintScreen::ViewerExportVideo,
        LintScreen::ViewerExportNoFfmpeg,
        LintScreen::Toast,
        LintScreen::SelectedToast,
    ];

    pub fn names() -> Vec<&'static str> {
        Self::ALL.iter().map(|s| s.name()).collect()
    }

    pub fn name(self) -> &'static str {
        match self {
            LintScreen::QueueEmpty => "queue-empty",
            LintScreen::QueueThreeJobs => "queue-3-jobs",
            LintScreen::JobEditor => "job-editor",
            LintScreen::RenderMetrics => "render-metrics",
            LintScreen::DockConsole => "dock-console",
            LintScreen::DockFrameTimes => "dock-frametimes",
            LintScreen::Settings => "settings",
            LintScreen::SettingsDock => "settings-dock",
            LintScreen::SettingsShortcuts => "settings-shortcuts",
            LintScreen::History => "history",
            LintScreen::Tools => "tools",
            LintScreen::ContextMenu => "context-menu",
            LintScreen::Tooltip => "tooltip",
            LintScreen::Modal => "modal",
            LintScreen::Viewer => "viewer",
            LintScreen::ViewerPlayer => "viewer-player",
            LintScreen::ViewerPlayerFilmstrip => "viewer-player-filmstrip",
            LintScreen::ViewerExport => "viewer-export",
            LintScreen::ViewerExportVideo => "viewer-export-video",
            LintScreen::ViewerExportNoFfmpeg => "viewer-export-no-ffmpeg",
            LintScreen::Toast => "toast",
            LintScreen::SelectedToast => "selected-toast",
        }
    }

    pub fn build(self) -> AppState {
        let mut state = AppState::new();
        match self {
            LintScreen::QueueEmpty => {}
            LintScreen::QueueThreeJobs => {
                state.load_acceptance_scenario();
            }
            LintScreen::JobEditor => {
                state.load_acceptance_scenario();
                if let Some(job) = state.queue_state.jobs.first() {
                    state.selected_job_ids.insert(job.id.clone());
                    state.editing_job_id = Some(job.id.clone());
                    state.active_job_id = Some(job.id.clone());
                }
                state.monitor_expanded = true;
                state.active_dock_tab = DockTab::Preview;
            }
            LintScreen::RenderMetrics => {
                let mut s = LintScreen::JobEditor.build();
                let job_name = s
                    .queue_state
                    .jobs
                    .first()
                    .map(|j| j.name.clone())
                    .unwrap_or_else(|| "job.blend".to_string());
                s.current_sample = Some((64, 128));
                s.current_frame = Some((12, 250));
                s.eta_seconds = Some(125);
                s.preview.job_name = Some(job_name);
                s.preview.resolution = Some((1920, 1080));
                s.preview.engine = Some("CYCLES".to_string());
                s.preview.frame = Some(12);
                s.preview.total_frames = Some(250);
                s.preview.file_name = Some("shot_0012.png".to_string());
                // A real decoded frame is larger than the canvas at the minimum
                // window height; give the lint one so the canvas and metrics
                // are checked in the same state the user sees.
                let pixels = [48u8, 72, 96, 255].repeat(16);
                if let Some(image) = blenderui::paint::Image::from_rgba(4, 4, &pixels) {
                    s.preview.image = Some(std::sync::Arc::new(image));
                }
                state = s;
            }
            LintScreen::DockConsole => {
                let mut s = LintScreen::JobEditor.build();
                s.active_dock_tab = DockTab::Console;
                s.console_logs = (0..30)
                    .map(|i| ConsoleLogLine {
                        timestamp: 1_700_000_000 + i,
                        stream: if i % 7 == 0 { "STDERR".to_string() } else { "STDOUT".to_string() },
                        line: format!("Fra:{} Mem:128M | Sample {}/128 | Time:00:00.{:02} | Remaining:00:00.50", i, i * 4, i % 60),
                        is_error: i % 7 == 0,
                    })
                    .collect();
                state = s;
            }
            LintScreen::DockFrameTimes => {
                let mut s = LintScreen::JobEditor.build();
                s.active_dock_tab = DockTab::FrameTimes;
                s.frame_times = (1..=20)
                    .map(|f| FrameTimeSample {
                        frame: f,
                        duration_secs: 0.8 + (f as f64 % 5.0) * 0.2,
                        is_failed: f == 13,
                    })
                    .collect();
                state = s;
            }
            LintScreen::Settings => {
                state.load_acceptance_scenario();
                state.active_nav_item = NavItem::Settings;
            }
            LintScreen::SettingsDock => {
                let mut s = LintScreen::Settings.build();
                s.monitor_expanded = true;
                s.active_dock_tab = DockTab::Preview;
                state = s;
            }
            LintScreen::SettingsShortcuts => {
                state.load_acceptance_scenario();
                state.active_nav_item = NavItem::Settings;
                state.active_modal = Some(ModalState::ShortcutsCheatSheet);
            }
            LintScreen::History => {
                state.load_acceptance_scenario();
                state.active_nav_item = NavItem::History;
                state.history_entries = sample_history();
            }
            LintScreen::Tools => {
                state.load_acceptance_scenario();
                state.active_nav_item = NavItem::Tools;
            }
            LintScreen::ContextMenu => {
                state.load_acceptance_scenario();
                let job_id = state
                    .queue_state
                    .jobs
                    .first()
                    .map(|j| j.id.clone())
                    .unwrap_or_default();
                state.context_menu = Some(ContextMenuState {
                    job_id,
                    x: 320.0,
                    y: 180.0,
                });
            }
            LintScreen::Tooltip => {
                state.load_acceptance_scenario();
                // Hover the toolbar overflow button; the delay has elapsed.
                state.hovered_tooltip = Some(HoveredTooltip {
                    target_id: "btn-overflow-menu".to_string(),
                    text: "Keyboard shortcuts (?)".to_string(),
                    hover_started: std::time::Instant::now() - std::time::Duration::from_secs(1),
                    target_seen: true,
                });
            }
            LintScreen::Modal => {
                state.load_acceptance_scenario();
                state.active_modal = Some(ModalState::ResumeAfterCrash {
                    job_id: "job_1_1".to_string(),
                    job_name: "production_render_shot_042_sequence_lighting_final_v098_with_compositing_passes.blend"
                        .to_string(),
                    last_frame: 114,
                });
            }
            LintScreen::Viewer => {
                let dir = grade_lint_frames_dir();
                if let Err(e) = state.open_grade_session(&dir) {
                    eprintln!("layout-lint viewer fixture failed: {e}");
                }
                // Existing `viewer` screen is the Color Grade workspace.
                if let Some(g) = state.grade.as_mut() {
                    g.viewer_mode = crate::grade::ViewerMode::Grade;
                }
            }
            LintScreen::ViewerPlayer => {
                let mut s = LintScreen::Viewer.build();
                if let Some(g) = s.grade.as_mut() {
                    g.viewer_mode = crate::grade::ViewerMode::Player;
                    g.filmstrip_open = false;
                }
                state = s;
            }
            LintScreen::ViewerPlayerFilmstrip => {
                let mut s = LintScreen::ViewerPlayer.build();
                if let Some(g) = s.grade.as_mut() {
                    g.viewer_mode = crate::grade::ViewerMode::Player;
                    g.filmstrip_open = true;
                }
                state = s;
            }
            LintScreen::ViewerExport => {
                let mut s = LintScreen::Viewer.build();
                s.open_grade_export();
                s.converter_ffmpeg_ok = true;
                state = s;
            }
            LintScreen::ViewerExportVideo => {
                let mut s = LintScreen::Viewer.build();
                s.open_grade_export();
                s.converter_ffmpeg_ok = true;
                s.grade_export.video_only = true;
                s.grade_export.also_video = true;
                state = s;
            }
            LintScreen::ViewerExportNoFfmpeg => {
                let mut s = LintScreen::Viewer.build();
                s.open_grade_export();
                s.converter_ffmpeg_ok = false;
                s.grade_export.also_video = true;
                state = s;
            }
            LintScreen::Toast => {
                state.load_acceptance_scenario();
                state.add_toast("Added 1 .blend file(s) to queue", None);
            }
            LintScreen::SelectedToast => {
                state.load_acceptance_scenario();
                if let Some(job) = state.queue_state.jobs.first() {
                    state.selected_job_ids.insert(job.id.clone());
                }
                state.add_toast("Removed 1 job. Undo available", None);
            }
        }
        state
    }
}

/// A tiny 8x8 PNG frame used by the `grade` lint screen. Written to a temp
/// folder (never the repo), two frames so the session sees a sequence.
const LINT_FRAME_PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 8, 0, 0, 0, 8, 8, 2, 0,
    0, 0, 75, 109, 41, 220, 0, 0, 0, 17, 73, 68, 65, 84, 120, 156, 99, 56, 81, 161, 129, 21, 49,
    12, 45, 9, 0, 82, 213, 90, 1, 95, 22, 225, 4, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

fn grade_lint_frames_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rn-layout-grade-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    for i in 1..=2 {
        let _ = std::fs::write(dir.join(format!("frame_{i:04}.png")), LINT_FRAME_PNG);
    }
    dir
}

fn sample_history() -> Vec<HistoryEntry> {
    let names = [
        "archviz_living_room_cycles.blend",
        "production_render_shot_042_sequence_lighting_final_v098_with_compositing_passes.blend",
        "shot_03.blend",
    ];
    (0..3)
        .map(|i| HistoryEntry {
            id: format!("hist_{}", i),
            job_id: format!("job_{}", i),
            file_path: format!("/scenes/{}", names[i]),
            file_name: names[i].to_string(),
            project: Some("Render Night".to_string()),
            scene: "Scene".to_string(),
            camera: "Camera".to_string(),
            frame_count: 250,
            total_time_seconds: 288.0,
            average_frame_time_seconds: 1.15,
            engine: "CYCLES".to_string(),
            device: "GPU · OptiX".to_string(),
            result: if i == 1 {
                HistoryResult::Failed
            } else {
                HistoryResult::Completed
            },
            failed_frames: vec![],
            output_path: "//render/shot_####.png".to_string(),
            timestamp: 1_700_000_000 + i as u64,
        })
        .collect()
}

/// One lint finding.
#[derive(Debug, Clone, Serialize)]
pub struct LintIssue {
    pub rule: &'static str,
    pub detail: String,
    pub node: String,
    pub other: Option<String>,
    pub bounds: [f32; 4],
}

fn rect(b: [f32; 4]) -> (f32, f32, f32, f32) {
    (b[0], b[1], b[2], b[3])
}

fn intersect(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    let x0 = a.0.max(b.0);
    let y0 = a.1.max(b.1);
    let x1 = (a.0 + a.2).min(b.0 + b.2);
    let y1 = (a.1 + a.3).min(b.1 + b.3);
    (x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

fn node_label(n: &LayoutNode) -> String {
    let mut s = format!("#{} {}", n.index, n.kind);
    if let Some(tag) = n.tag.strip_prefix("::") {
        s.push_str(&format!(" <::{}>", tag));
    } else if !n.tag.is_empty() {
        s.push_str(&format!(" <{}>", n.tag));
    }
    if let Some(id) = &n.id {
        s.push_str(&format!(" id={}", id));
    }
    if let Some(w) = n.widget_kind {
        s.push_str(&format!(" widget={}", w));
    }
    if let Some(t) = &n.text {
        let t: String = t.chars().take(40).collect();
        s.push_str(&format!(" text={:?}", t));
    }
    s
}

/// Visible rectangle of a node after its ancestor clips, but before the
/// window edge is applied. Rule (d) uses it to see painting outside the window.
fn clipped_rect(n: &LayoutNode) -> Option<(f32, f32, f32, f32)> {
    if !n.visible {
        return None;
    }
    let mut r = rect(n.bounds);
    if let Some(c) = n.clip {
        r = intersect(r, rect(c));
    }
    if r.2 <= 0.5 || r.3 <= 0.5 {
        return None;
    }
    Some(r)
}

/// Clipped visible rectangle of a node inside the window, or None when nothing
/// is painted on screen.
fn painted_rect(n: &LayoutNode, viewport: (f32, f32)) -> Option<(f32, f32, f32, f32)> {
    let r = clipped_rect(n)?;
    let r = intersect(r, (0.0, 0.0, viewport.0, viewport.1));
    if r.2 <= 0.5 || r.3 <= 0.5 {
        return None;
    }
    Some(r)
}

/// Rule (f): a window below the minimum size must show the resize hint.
pub fn missing_resize_hint(nodes: &[LayoutNode], width: f32, height: f32) -> Option<LintIssue> {
    let hint = nodes
        .iter()
        .any(|n| n.id.as_deref() == Some("layer-resize-hint") && n.visible);
    if hint {
        return None;
    }
    if width + 0.5 >= MIN_WINDOW_WIDTH && height + 0.5 >= MIN_WINDOW_HEIGHT {
        return None;
    }
    Some(LintIssue {
        rule: "f:missing-resize-hint",
        detail: format!(
            "window {:.0}x{:.0} is below the minimum {:.0}x{:.0} but shows no resize hint",
            width, height, MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT
        ),
        node: "root".to_string(),
        other: None,
        bounds: [0.0; 4],
    })
}

/// Run rules (a)-(e) over one screen snapshot.
pub fn lint_nodes(nodes: &[LayoutNode], viewport: (f32, f32), screen: &str) -> Vec<LintIssue> {
    let mut issues = Vec::new();
    let eps = 1.0f32;

    // Topmost floating layer that contains node i (or None for the page layer).
    let layer_of = |mut i: usize| -> Option<&'static str> {
        loop {
            if let Some(id) = nodes[i].id.as_deref() {
                match id {
                    "layer-modal" => return Some("layer-modal"),
                    "layer-toast" => return Some("layer-toast"),
                    "context-menu" => return Some("context-menu"),
                    "tooltip-overlay" => return Some("layer-tooltip"),
                    _ => {}
                }
            }
            i = nodes[i].parent?;
        }
    };
    let is_ancestor = |a: usize, mut b: usize| -> bool {
        loop {
            if a == b {
                return true;
            }
            match nodes[b].parent {
                Some(p) => b = p,
                None => return false,
            }
        }
    };
    let find_layer = |id: &str| -> Option<usize> {
        nodes
            .iter()
            .position(|n| n.id.as_deref() == Some(id) && n.visible)
    };

    // --- rule (b): inside parent, and (d): inside window ---
    for n in nodes {
        if n.kind == "folded" {
            continue;
        }
        let Some(dr) = clipped_rect(n) else { continue };
        if dr.0 + dr.2 > viewport.0 + eps
            || dr.1 + dr.3 > viewport.1 + eps
            || dr.0 < -eps
            || dr.1 < -eps
        {
            issues.push(LintIssue {
                rule: "d:outside-window",
                detail: format!(
                    "{} paints at ({:.0},{:.0} {:.0}x{:.0}) outside the {:.0}x{:.0} window",
                    node_label(n),
                    dr.0,
                    dr.1,
                    dr.2,
                    dr.3,
                    viewport.0,
                    viewport.1
                ),
                node: node_label(n),
                other: None,
                bounds: n.bounds,
            });
        }
        let Some(pr) = painted_rect(n, viewport) else {
            continue;
        };
        if let Some(pi) = n.parent {
            let p = &nodes[pi];
            if p.visible && n.kind != "anon" && n.kind != "break" {
                let pb = rect(p.bounds);
                let mut parent_visible = pb;
                if let Some(c) = p.clip {
                    parent_visible = intersect(parent_visible, rect(c));
                }
                // A child clipped by an ancestor may extend past the parent's
                // box only where the clip hides it; check the painted part.
                let inside = pr.0 >= parent_visible.0 - eps
                    && pr.1 >= parent_visible.1 - eps
                    && pr.0 + pr.2 <= parent_visible.0 + parent_visible.2 + eps
                    && pr.1 + pr.3 <= parent_visible.1 + parent_visible.3 + eps;
                if !inside {
                    issues.push(LintIssue {
                        rule: "b:outside-parent",
                        detail: format!(
                            "{} paints at ({:.0},{:.0} {:.0}x{:.0}) outside parent {} ({:.0},{:.0} {:.0}x{:.0})",
                            node_label(n),
                            pr.0,
                            pr.1,
                            pr.2,
                            pr.3,
                            node_label(p),
                            parent_visible.0,
                            parent_visible.1,
                            parent_visible.2,
                            parent_visible.3
                        ),
                        node: node_label(n),
                        other: Some(node_label(p)),
                        bounds: n.bounds,
                    });
                }
            }
        }
    }

    // --- rule (a): interactive controls must not intersect ---
    // Any two painted interactive controls in the same layer must not overlap,
    // not only siblings: the bulk bar controls and the drawer buttons live in
    // different subtrees, and that overlap was the manual-test clipping bug.
    // Floating layers are checked separately against each other and the page.
    let mut by_layer: std::collections::HashMap<Option<&'static str>, Vec<usize>> =
        std::collections::HashMap::new();
    for (i, n) in nodes.iter().enumerate() {
        // The root body carries the key/click handlers (context-menu dismiss);
        // it is a container, not a control.
        if n.id.as_deref() == Some("app-root") {
            continue;
        }
        if n.interactive && painted_rect(n, viewport).is_some() && n.kind != "folder" {
            by_layer.entry(layer_of(i)).or_default().push(i);
        }
    }
    for members in by_layer.values() {
        for a in 0..members.len() {
            for b in (a + 1)..members.len() {
                let ia = members[a];
                let ib = members[b];
                if is_ancestor(ia, ib) || is_ancestor(ib, ia) {
                    continue;
                }
                let na = &nodes[ia];
                let nb = &nodes[ib];
                let ra = painted_rect(na, viewport).unwrap();
                let rb = painted_rect(nb, viewport).unwrap();
                let inter = intersect(ra, rb);
                if inter.2 > 1.0 && inter.3 > 1.0 {
                    issues.push(LintIssue {
                        rule: "a:interactive-overlap",
                        detail: format!(
                            "{} and {} overlap by {:.0}x{:.0}",
                            node_label(na),
                            node_label(nb),
                            inter.2,
                            inter.3
                        ),
                        node: node_label(na),
                        other: Some(node_label(nb)),
                        bounds: [inter.0, inter.1, inter.2, inter.3],
                    });
                }
            }
        }
    }

    // --- rule (c): text fits, wraps, or is ellipsized ---
    // Checked for every laid-out text node, including the parts of a scroll
    // view that are currently scrolled out of sight: a too-narrow label in a
    // settings section below the fold is still a layout bug.
    for n in nodes {
        if n.kind == "folded" || n.kind == "widget" || n.kind == "replaced" {
            continue;
        }
        let Some(tw) = n.text_width else { continue };
        let Some(th) = n.text_height else { continue };
        if !n.visible || n.bounds[2] <= 1.0 || n.bounds[3] <= 1.0 {
            continue;
        }
        let (cw, ch) = if n.kind == "word" {
            (n.bounds[2], n.bounds[3])
        } else {
            (n.content_width, n.content_height)
        };
        if cw <= 0.0 || ch <= 0.0 {
            continue;
        }
        let fits = tw <= cw + 0.75;
        let wrapped = !n.nowrap && th <= ch + 0.75;
        let elided = n.nowrap && n.ellipsis;
        if !fits && !wrapped && !elided {
            issues.push(LintIssue {
                rule: "c:text-overflow",
                detail: format!(
                    "{} text needs {:.0}x{:.0} but the box gives {:.0}x{:.0} (nowrap={}, ellipsis={})",
                    node_label(n),
                    tw,
                    th,
                    cw,
                    ch,
                    n.nowrap,
                    n.ellipsis
                ),
                node: node_label(n),
                other: None,
                bounds: n.bounds,
            });
        }
    }

    // --- rule (e): floating layers vs controls ---
    let inline = |mut i: usize, root: usize| -> bool {
        loop {
            if i == root {
                return true;
            }
            match nodes[i].parent {
                Some(p) => i = p,
                None => return false,
            }
        }
    };
    // Modal layer: allowed to cover the page, but no page control may paint
    // above it. Kit controls covered by the overlay are hidden by the widget
    // placement pass, so any control that is still painted here is a real
    // custom-drawn control fighting the modal (the manual-test bug).
    if let Some(li) = find_layer("layer-modal") {
        let layer_z = nodes[li].paint_order;
        let lr = painted_rect(&nodes[li], viewport);
        for (i, n) in nodes.iter().enumerate() {
            if inline(i, li) || !n.interactive || layer_of(i).is_some() {
                continue;
            }
            let Some(nr) = painted_rect(n, viewport) else {
                continue;
            };
            let covered = lr
                .map(|l| intersect(l, nr))
                .is_some_and(|r| r.2 > 1.0 && r.3 > 1.0);
            if covered && n.paint_order > layer_z {
                issues.push(LintIssue {
                    rule: "e:control-above-modal",
                    detail: format!(
                        "{} paints above the modal layer (order {} > {})",
                        node_label(n),
                        n.paint_order,
                        layer_z
                    ),
                    node: node_label(n),
                    other: Some("layer-modal".to_string()),
                    bounds: n.bounds,
                });
            }
        }
    }
    // Toast: transient, so it may cover queue rows, but never the toolbar,
    // nav rail, editor, dock or any other fixed control.
    if let Some(li) = find_layer("layer-toast") {
        if let Some(lr) = painted_rect(&nodes[li], viewport) {
            let queue_list = find_layer("queue-jobs-list");
            for (i, n) in nodes.iter().enumerate() {
                if !n.interactive
                    || inline(i, li)
                    || layer_of(i).is_some()
                    || n.id.as_deref() == Some("app-root")
                {
                    continue;
                }
                if let Some(qi) = queue_list {
                    if inline(i, qi) {
                        continue;
                    }
                }
                let Some(nr) = painted_rect(n, viewport) else {
                    continue;
                };
                let inter = intersect(lr, nr);
                if inter.2 > 1.0 && inter.3 > 1.0 {
                    issues.push(LintIssue {
                        rule: "e:toast-covers-control",
                        detail: format!(
                            "{} is covered by the toast by {:.0}x{:.0}",
                            node_label(n),
                            inter.2,
                            inter.3
                        ),
                        node: node_label(n),
                        other: Some("layer-toast".to_string()),
                        bounds: [inter.0, inter.1, inter.2, inter.3],
                    });
                }
            }
        }
        // Toast must never cover the preview dock.
        if let Some(di) = nodes
            .iter()
            .position(|n| n.id.as_deref() == Some("layer-preview-dock") && n.visible)
        {
            if let (Some(lr), Some(dr)) = (
                painted_rect(&nodes[li], viewport),
                painted_rect(&nodes[di], viewport),
            ) {
                let inter = intersect(lr, dr);
                if inter.2 > 1.0 && inter.3 > 1.0 {
                    issues.push(LintIssue {
                        rule: "e:toast-covers-dock",
                        detail: format!(
                            "toast covers the preview dock by {:.0}x{:.0}",
                            inter.2, inter.3
                        ),
                        node: "layer-toast".to_string(),
                        other: Some("layer-preview-dock".to_string()),
                        bounds: [inter.0, inter.1, inter.2, inter.3],
                    });
                }
            }
        }
    }
    // Tooltip overlay (rn/f4-menus): must stay inside the window (rule d) and
    // must not cover any interactive control, including its own target.
    if let Some(ti) = nodes
        .iter()
        .position(|n| n.id.as_deref() == Some("tooltip-overlay") && n.visible)
    {
        if let Some(tr) = painted_rect(&nodes[ti], viewport) {
            for (i, n) in nodes.iter().enumerate() {
                if !n.interactive
                    || i == ti
                    || layer_of(i).is_some()
                    || n.id.as_deref() == Some("app-root")
                {
                    continue;
                }
                let Some(nr) = painted_rect(n, viewport) else {
                    continue;
                };
                let inter = intersect(tr, nr);
                if inter.2 > 1.0 && inter.3 > 1.0 {
                    issues.push(LintIssue {
                        rule: "e:tooltip-covers-control",
                        detail: format!(
                            "tooltip covers {} by {:.0}x{:.0}",
                            node_label(n),
                            inter.2,
                            inter.3
                        ),
                        node: "tooltip-overlay".to_string(),
                        other: Some(node_label(n)),
                        bounds: [inter.0, inter.1, inter.2, inter.3],
                    });
                }
            }
        }
    }
    // Context menu (rn/f4-menus): a popup must paint below modals and inside
    // the window. Rule (d) covers the window; this covers layer order.
    if let (Some(ci), Some(mi)) = (find_layer("context-menu"), find_layer("layer-modal")) {
        if nodes[ci].paint_order > nodes[mi].paint_order {
            issues.push(LintIssue {
                rule: "e:menu-above-modal",
                detail: format!(
                    "context menu paints above the modal layer (order {} > {})",
                    nodes[ci].paint_order, nodes[mi].paint_order
                ),
                node: "context-menu".to_string(),
                other: Some("layer-modal".to_string()),
                bounds: nodes[ci].bounds,
            });
        }
    }
    let _ = screen;
    issues
}

/// Result for one (screen, size, scale) run.
#[derive(Debug, Clone, Serialize)]
pub struct LintRun {
    pub screen: String,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub nodes: usize,
    pub issues: Vec<LintIssue>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LintReport {
    pub mode: String,
    pub matrix: String,
    pub platform: String,
    pub screens: Vec<String>,
    pub sizes: Vec<[f32; 2]>,
    pub scales: Vec<f32>,
    pub runs: Vec<LintRun>,
    pub too_small: Vec<LintRun>,
    pub total_issues: usize,
    pub passed: bool,
}

impl LintReport {
    fn finish(mut self) -> Self {
        self.total_issues = self
            .runs
            .iter()
            .map(|r| r.issues.len())
            .chain(self.too_small.iter().map(|r| r.issues.len()))
            .sum();
        self.passed = self.total_issues == 0;
        self
    }
}

/// Headless matrix: opens off-screen windows at every size and scale.
/// `scale_override` forces one scale (real-window mode); None runs the list.
pub fn run_headless_matrix(matrix: &str, scale_override: Option<f32>) -> LintReport {
    let full = matrix == "full";
    let sizes: &[(f32, f32)] = if full { FULL_SIZES } else { REDUCED_SIZES };
    let scales: Vec<f32> = match scale_override {
        Some(s) => vec![s],
        None => {
            if full {
                FULL_SCALES.to_vec()
            } else {
                REDUCED_SCALES.to_vec()
            }
        }
    };
    crate::init_fonts();
    let mut report = LintReport {
        mode: if cfg!(unix)
            && std::env::var("DISPLAY").is_ok()
            && std::env::var("RN_LAYOUT_LINT_REAL").is_ok()
        {
            "real-window".to_string()
        } else {
            "headless".to_string()
        },
        matrix: matrix.to_string(),
        platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        screens: LintScreen::ALL
            .iter()
            .map(|s| s.name().to_string())
            .collect(),
        sizes: sizes.iter().map(|s| [s.0, s.1]).collect(),
        scales: scales.clone(),
        runs: Vec::new(),
        too_small: Vec::new(),
        total_issues: 0,
        passed: true,
    };
    // One Application for the whole matrix: each window is closed and dropped
    // before the next opens, so memory stays flat even at 1920x1080 @ 2.0.
    let mut cases: Vec<(LintScreen, f32, f32, f32, bool)> = Vec::new();
    for &scale in &scales {
        for &(w, h) in sizes {
            for screen in LintScreen::ALL {
                cases.push((*screen, w, h, scale, true));
            }
        }
        for &(w, h) in TOO_SMALL_SIZES {
            cases.push((LintScreen::QueueThreeJobs, w, h, scale, false));
        }
    }
    let app = Application::headless();
    let report_out = &mut report;
    app.run(move |cx| {
        for (screen, width, height, scale, expect_layout) in cases {
            let state = screen.build();
            // SAFETY: the kit's UI scale is a plain global float; headless
            // windows read it when they are created, one window at a time.
            unsafe { blenderui::sys::BK_set_scale(scale) };
            let bounds = Bounds {
                origin: Point {
                    x: px(0.0),
                    y: px(0.0),
                },
                size: Size {
                    width: px(width),
                    height: px(height),
                },
            };
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            let handle = cx
                .open_window(options, |_window, cx| cx.new(|_ctx| AppView::new(state)))
                .expect("open headless lint window");
            cx.draw(handle.id);
            let nodes = cx.layout_nodes(handle.id);
            let name = if expect_layout {
                screen.name().to_string()
            } else {
                format!("{}@too-small", screen.name())
            };
            let mut issues = lint_nodes(&nodes, (width, height), &name);
            if expect_layout {
                if nodes.is_empty() {
                    issues.push(LintIssue {
                        rule: "z:empty-frame",
                        detail: "no layout nodes produced".to_string(),
                        node: "root".to_string(),
                        other: None,
                        bounds: [0.0; 4],
                    });
                }
                report_out.runs.push(LintRun {
                    screen: name,
                    width,
                    height,
                    scale,
                    nodes: nodes.len(),
                    issues,
                });
            } else {
                issues.extend(missing_resize_hint(&nodes, width, height));
                report_out.too_small.push(LintRun {
                    screen: name,
                    width,
                    height,
                    scale,
                    nodes: nodes.len(),
                    issues,
                });
            }
            cx.close_window(handle.id);
        }
    });
    report.finish()
}

/// Headless batch: one window per screen for one size and scale.
/// `screen_name` is a screen name, `<name>@too-small`, or `all`.
pub fn run_headless_single(
    screen_name: &str,
    width: f32,
    height: f32,
    scale: f32,
    out: Option<&Path>,
) -> i32 {
    crate::init_fonts();
    let names: Vec<String> = if screen_name == "all" {
        LintScreen::ALL
            .iter()
            .map(|s| s.name().to_string())
            .collect()
    } else if screen_name == "list" {
        for name in LintScreen::names() {
            println!("{name}");
        }
        return 0;
    } else {
        vec![screen_name.to_string()]
    };
    let names_list = names.clone();
    let mut runs: Vec<LintRun> = Vec::new();
    let mut too_small: Vec<LintRun> = Vec::new();
    let app = Application::headless();
    let runs_out = &mut runs;
    let too_small_out = &mut too_small;
    app.run(move |cx| {
        for name in &names {
            let expect_layout = !name.ends_with("@too-small");
            let base = name.strip_suffix("@too-small").unwrap_or(name);
            let screen = LintScreen::ALL
                .iter()
                .copied()
                .find(|s| s.name() == base)
                .unwrap_or(LintScreen::QueueThreeJobs);
            let state = screen.build();
            // SAFETY: the kit's UI scale is a plain global float; headless
            // windows read it when they are created, one window at a time.
            unsafe { blenderui::sys::BK_set_scale(scale) };
            let bounds = Bounds {
                origin: Point {
                    x: px(0.0),
                    y: px(0.0),
                },
                size: Size {
                    width: px(width),
                    height: px(height),
                },
            };
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            let handle = cx
                .open_window(options, |_window, cx| cx.new(|_ctx| AppView::new(state)))
                .expect("open headless lint window");
            cx.draw(handle.id);
            let nodes = cx.layout_nodes(handle.id);
            let mut issues = lint_nodes(&nodes, (width, height), name);
            if expect_layout {
                if nodes.is_empty() {
                    issues.push(LintIssue {
                        rule: "z:empty-frame",
                        detail: "no layout nodes produced".to_string(),
                        node: "root".to_string(),
                        other: None,
                        bounds: [0.0; 4],
                    });
                }
                runs_out.push(LintRun {
                    screen: name.clone(),
                    width,
                    height,
                    scale,
                    nodes: nodes.len(),
                    issues,
                });
            } else {
                issues.extend(missing_resize_hint(&nodes, width, height));
                too_small_out.push(LintRun {
                    screen: name.clone(),
                    width,
                    height,
                    scale,
                    nodes: nodes.len(),
                    issues,
                });
            }
            cx.close_window(handle.id);
        }
    });
    let report = LintReport {
        mode: "headless".to_string(),
        matrix: "single".to_string(),
        platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        screens: names_list,
        sizes: vec![[width, height]],
        scales: vec![scale],
        runs: runs.clone(),
        too_small: too_small.clone(),
        total_issues: 0,
        passed: true,
    }
    .finish();
    if let Some(out) = out {
        if let Some(parent) = out.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let json = serde_json::to_string_pretty(&report).unwrap_or_default();
        let _ = std::fs::write(out, json);
    }
    for run in runs.iter().chain(too_small.iter()) {
        for issue in &run.issues {
            eprintln!(
                "  [{}] {:.0}x{:.0} @{:.2}: {} — {} ({})",
                run.screen, width, height, scale, issue.rule, issue.detail, issue.node
            );
        }
    }
    if report.passed {
        0
    } else {
        1
    }
}

/// CLI entry point for `--layout-lint --out <path> [--matrix reduced|full] [--headless]`.
/// Returns the process exit code (real-window mode exits on its own).
pub fn run_cli(out: Option<&Path>, matrix: &str, headless: bool) -> i32 {
    let out = out.unwrap_or(Path::new("layout-lint-report.json"));
    let has_display = std::env::var("DISPLAY").is_ok() || std::env::var("WAYLAND_DISPLAY").is_ok();
    if headless || !has_display {
        let report = run_headless_matrix(matrix, None);
        if let Some(parent) = out.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let json = serde_json::to_string_pretty(&report).unwrap_or_default();
        if let Err(e) = std::fs::write(out, json) {
            eprintln!("layout-lint: cannot write {}: {e}", out.display());
            return 2;
        }
        eprintln!(
            "layout-lint: {} runs, {} too-small checks, {} issue(s) -> {}",
            report.runs.len(),
            report.too_small.len(),
            report.total_issues,
            out.display()
        );
        for run in report.runs.iter().chain(report.too_small.iter()) {
            for issue in &run.issues {
                eprintln!(
                    "  [{}] {:.0}x{:.0} @{:.2}: {} — {} ({})",
                    run.screen,
                    run.width,
                    run.height,
                    run.scale,
                    issue.rule,
                    issue.detail,
                    issue.node
                );
            }
        }
        if report.passed {
            0
        } else {
            1
        }
    } else {
        run_real_window(out, matrix);
    }
}

/// Real-window runner: opens the normal window on the current session, then
/// switches screen and size programmatically and lints the result.
pub fn run_real_window(out: &Path, matrix: &str) -> ! {
    use blenderui::window::WindowId;
    use std::sync::mpsc;

    let full = matrix == "full";
    let sizes: Vec<(f32, f32)> = if full {
        FULL_SIZES.to_vec()
    } else {
        REDUCED_SIZES.to_vec()
    };
    crate::init_fonts();
    let mut report = LintReport {
        mode: "real-window".to_string(),
        matrix: matrix.to_string(),
        platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        screens: LintScreen::ALL
            .iter()
            .map(|s| s.name().to_string())
            .collect(),
        sizes: sizes.iter().map(|s| [s.0, s.1]).collect(),
        scales: Vec::new(),
        runs: Vec::new(),
        too_small: Vec::new(),
        total_issues: 0,
        passed: true,
    };
    let (done_tx, done_rx) = mpsc::channel::<(LintReport, f32)>();
    let out_path = out.to_path_buf();
    let app = Application::new();
    app.run(move |cx| {
        let sender = cx.ui_sender();
        let bounds = Bounds {
            origin: Point {
                x: px(40.0),
                y: px(40.0),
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
        let handle = cx
            .open_window(options, |_window, cx| {
                cx.new(|_ctx| {
                    let mut view = AppView::new(AppState::new());
                    view.state.active_nav_item = NavItem::Queue;
                    view
                })
            })
            .expect("open real window");
        let win_id: WindowId = handle.id;
        let weak = handle.root().downgrade();
        let sender_bg = sender.clone();
        std::thread::spawn(move || {
            // Give the first native frame time to map.
            std::thread::sleep(std::time::Duration::from_millis(600));
            let mut runs = Vec::new();
            let mut too_small = Vec::new();
            let mut scale_seen = 1.0f32;
            let mut sizes = sizes.clone();
            sizes.sort_by_key(|s| (s.0 as i32, s.1 as i32));
            // Smallest first so later windows grow instead of being clamped.
            for &(w, h) in &sizes {
                for screen in LintScreen::ALL {
                    let (tx, rx) = mpsc::channel();
                    let state = screen.build();
                    let ok = sender_bg.send(move |app| {
                        weak.update(app, |view, cx| {
                            view.state = state;
                            cx.notify();
                        });
                        if let Some(win) = app.window_mut(win_id) {
                            win.set_size(w, h);
                            scale_seen = win.scale_factor();
                        }
                        app.render_now(win_id);
                        let nodes = app
                            .window_mut(win_id)
                            .map(|win| win.layout_nodes())
                            .unwrap_or_default();
                        let issues = lint_nodes(&nodes, (w, h), screen.name());
                        let _ = tx.send(LintRun {
                            screen: screen.name().to_string(),
                            width: w,
                            height: h,
                            scale: scale_seen,
                            nodes: nodes.len(),
                            issues,
                        });
                    });
                    if !ok {
                        break;
                    }
                    // A large real window takes several seconds to lay out and
                    // raster in debug builds; 60 s leaves room on slow hosts.
                    let run = match rx.recv_timeout(std::time::Duration::from_secs(60)) {
                        Ok(run) => run,
                        Err(_) => LintRun {
                            screen: screen.name().to_string(),
                            width: w,
                            height: h,
                            scale: scale_seen,
                            nodes: 0,
                            issues: vec![LintIssue {
                                rule: "z:no-frame",
                                detail: format!(
                                    "{} at {:.0}x{:.0} did not render in 60 s",
                                    screen.name(),
                                    w,
                                    h
                                ),
                                node: "root".to_string(),
                                other: None,
                                bounds: [0.0; 4],
                            }],
                        },
                    };
                    runs.push(run);
                }
            }
            for &(w, h) in TOO_SMALL_SIZES {
                let (tx, rx) = mpsc::channel();
                let state = LintScreen::QueueThreeJobs.build();
                let ok = sender_bg.send(move |app| {
                    weak.update(app, |view, cx| {
                        view.state = state;
                        cx.notify();
                    });
                    if let Some(win) = app.window_mut(win_id) {
                        win.set_size(w, h);
                        scale_seen = win.scale_factor();
                    }
                    app.render_now(win_id);
                    let nodes = app
                        .window_mut(win_id)
                        .map(|win| win.layout_nodes())
                        .unwrap_or_default();
                    let mut issues = lint_nodes(&nodes, (w, h), "too-small");
                    issues.extend(missing_resize_hint(&nodes, w, h));
                    let _ = tx.send(LintRun {
                        screen: "queue-3-jobs@too-small".to_string(),
                        width: w,
                        height: h,
                        scale: scale_seen,
                        nodes: nodes.len(),
                        issues,
                    });
                });
                if !ok {
                    break;
                }
                if let Ok(run) = rx.recv_timeout(std::time::Duration::from_secs(60)) {
                    too_small.push(run);
                }
            }
            report.runs = runs;
            report.too_small = too_small;
            report.scales = vec![scale_seen];
            let report = report.finish();
            if let Some(parent) = out_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let json = serde_json::to_string_pretty(&report).unwrap_or_default();
            let write = std::fs::write(&out_path, json);
            let _ = done_tx.send((report, scale_seen));
            let _ = write;
            sender_bg.send(|app| {
                app.quit();
            });
        });
    });
    match done_rx.recv() {
        Ok((report, _scale)) => {
            eprintln!(
                "layout-lint: {} runs, {} too-small checks, {} issue(s) -> {}",
                report.runs.len(),
                report.too_small.len(),
                report.total_issues,
                out.display()
            );
            std::process::exit(if report.passed { 0 } else { 1 });
        }
        Err(_) => {
            eprintln!("layout-lint: no report produced");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(
        index: usize,
        parent: Option<usize>,
        id: Option<&str>,
        kind: &'static str,
        bounds: [f32; 4],
    ) -> LayoutNode {
        LayoutNode {
            index,
            parent,
            id: id.map(str::to_string),
            tag: String::new(),
            bounds,
            clip: None,
            visible: true,
            z_index: None,
            paint_order: index,
            kind,
            widget_kind: None,
            text: None,
            interactive: false,
            disabled: false,
            font_size: 13.0,
            line_height: 17.0,
            ellipsis: false,
            nowrap: false,
            text_width: None,
            text_height: None,
            content_width: bounds[2],
            content_height: bounds[3],
            has_background: false,
            clips_children: false,
            position_absolute: false,
        }
    }

    fn root() -> LayoutNode {
        node(
            0,
            None,
            Some("app-root"),
            "element",
            [0.0, 0.0, 1280.0, 800.0],
        )
    }

    fn rules(issues: &[LintIssue]) -> Vec<&'static str> {
        issues.iter().map(|i| i.rule).collect()
    }

    #[test]
    fn rule_a_flags_overlapping_controls_only() {
        let mut nodes = vec![
            root(),
            node(
                1,
                Some(0),
                Some("btn-a"),
                "element",
                [100.0, 100.0, 80.0, 30.0],
            ),
            node(
                2,
                Some(0),
                Some("btn-b"),
                "element",
                [140.0, 110.0, 80.0, 30.0],
            ),
        ];
        nodes[1].interactive = true;
        nodes[2].interactive = true;
        let issues = lint_nodes(&nodes, (1280.0, 800.0), "test");
        assert!(
            rules(&issues).contains(&"a:interactive-overlap"),
            "{issues:?}"
        );

        nodes[2].bounds = [300.0, 100.0, 80.0, 30.0];
        let issues = lint_nodes(&nodes, (1280.0, 800.0), "test");
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn rule_b_flags_child_outside_parent() {
        let mut nodes = vec![
            root(),
            node(
                1,
                Some(0),
                Some("panel"),
                "element",
                [10.0, 10.0, 100.0, 100.0],
            ),
            node(2, Some(1), None, "element", [80.0, 80.0, 60.0, 20.0]),
        ];
        let issues = lint_nodes(&nodes, (1280.0, 800.0), "test");
        assert!(rules(&issues).contains(&"b:outside-parent"), "{issues:?}");

        nodes[2].bounds = [20.0, 20.0, 60.0, 20.0];
        let issues = lint_nodes(&nodes, (1280.0, 800.0), "test");
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn rule_c_flags_text_overflow_unless_wrapped_or_elided() {
        let text = |nowrap: bool, ellipsis: bool, th: f32, ch: f32| {
            let mut n = node(1, Some(0), None, "text", [10.0, 10.0, 100.0, ch]);
            n.text_width = Some(200.0);
            n.text_height = Some(th);
            n.content_width = 100.0;
            n.content_height = ch;
            n.nowrap = nowrap;
            n.ellipsis = ellipsis;
            n
        };
        // 200 px of text in a 100 px nowrap box with no ellipsis.
        let nodes = vec![root(), text(true, false, 17.0, 17.0)];
        let issues = lint_nodes(&nodes, (1280.0, 800.0), "test");
        assert!(rules(&issues).contains(&"c:text-overflow"), "{issues:?}");
        // Same text, ellipsized: allowed.
        let nodes = vec![root(), text(true, true, 17.0, 17.0)];
        assert!(lint_nodes(&nodes, (1280.0, 800.0), "test").is_empty());
        // Wrapping text that fits in two lines: allowed.
        let nodes = vec![root(), text(false, false, 34.0, 60.0)];
        assert!(lint_nodes(&nodes, (1280.0, 800.0), "test").is_empty());
        // Wrapping text that needs more lines than the box gives: flagged.
        let nodes = vec![root(), text(false, false, 68.0, 34.0)];
        let issues = lint_nodes(&nodes, (1280.0, 800.0), "test");
        assert!(rules(&issues).contains(&"c:text-overflow"), "{issues:?}");
    }

    #[test]
    fn rule_d_flags_painting_outside_window() {
        let mut nodes = vec![
            root(),
            node(1, Some(0), None, "element", [-20.0, 10.0, 50.0, 20.0]),
        ];
        let issues = lint_nodes(&nodes, (1280.0, 800.0), "test");
        assert!(rules(&issues).contains(&"d:outside-window"), "{issues:?}");

        nodes[1].bounds = [10.0, 10.0, 50.0, 20.0];
        assert!(lint_nodes(&nodes, (1280.0, 800.0), "test").is_empty());
    }

    #[test]
    fn rule_e_flags_control_painting_above_modal() {
        let mut nodes = vec![
            root(),
            node(
                1,
                Some(0),
                Some("layer-modal"),
                "element",
                [0.0, 0.0, 1280.0, 800.0],
            ),
            node(
                2,
                Some(0),
                Some("btn-page"),
                "element",
                [100.0, 100.0, 80.0, 30.0],
            ),
        ];
        nodes[1].paint_order = 1;
        nodes[2].interactive = true;
        nodes[2].paint_order = 3;
        let issues = lint_nodes(&nodes, (1280.0, 800.0), "test");
        assert!(
            rules(&issues).contains(&"e:control-above-modal"),
            "{issues:?}"
        );

        // A control that paints under the modal layer is hidden correctly.
        nodes[2].paint_order = 0;
        let issues = lint_nodes(&nodes, (1280.0, 800.0), "test");
        assert!(
            !rules(&issues).contains(&"e:control-above-modal"),
            "{issues:?}"
        );
    }

    #[test]
    fn rule_e_toast_may_cover_queue_rows_but_not_dock() {
        let mut nodes = vec![
            root(),
            node(
                1,
                Some(0),
                Some("queue-jobs-list"),
                "element",
                [0.0, 600.0, 1280.0, 300.0],
            ),
            node(
                2,
                Some(1),
                Some("btn-row"),
                "element",
                [450.0, 750.0, 100.0, 20.0],
            ),
            node(
                3,
                Some(0),
                Some("layer-preview-dock"),
                "element",
                [0.0, 760.0, 1280.0, 40.0],
            ),
        ];
        nodes[2].interactive = true;
        let mut toast = node(
            4,
            Some(0),
            Some("layer-toast"),
            "element",
            [400.0, 740.0, 420.0, 54.0],
        );
        toast.paint_order = 40;
        nodes.push(toast);
        let issues = lint_nodes(&nodes, (1280.0, 800.0), "test");
        assert!(
            rules(&issues).contains(&"e:toast-covers-dock"),
            "{issues:?}"
        );
        assert!(
            !rules(&issues).contains(&"e:toast-covers-control"),
            "{issues:?}"
        );

        // Move the toast above the dock: dock overlap is gone.
        nodes[4].bounds = [400.0, 560.0, 420.0, 54.0];
        let issues = lint_nodes(&nodes, (1280.0, 800.0), "test");
        assert!(
            !rules(&issues).contains(&"e:toast-covers-dock"),
            "{issues:?}"
        );
    }

    #[test]
    fn rule_e_tooltip_must_not_cover_a_control() {
        let mut nodes = vec![
            root(),
            node(
                1,
                Some(0),
                Some("btn-target"),
                "element",
                [100.0, 100.0, 40.0, 28.0],
            ),
            node(
                2,
                Some(0),
                Some("tooltip-overlay"),
                "element",
                [100.0, 100.0, 100.0, 22.0],
            ),
        ];
        nodes[1].interactive = true;
        nodes[2].z_index = Some(60);
        let issues = lint_nodes(&nodes, (1280.0, 800.0), "test");
        assert!(
            rules(&issues).contains(&"e:tooltip-covers-control"),
            "{issues:?}"
        );
        // Placed below the control: no finding.
        nodes[2].bounds = [100.0, 134.0, 100.0, 22.0];
        let issues = lint_nodes(&nodes, (1280.0, 800.0), "test");
        assert!(
            !rules(&issues).contains(&"e:tooltip-covers-control"),
            "{issues:?}"
        );
    }

    #[test]
    fn rule_f_requires_resize_hint_below_minimum() {
        // Too small and no hint: flagged.
        let issue = missing_resize_hint(&[root()], 900.0, 600.0);
        assert!(issue.is_some());
        assert_eq!(issue.unwrap().rule, "f:missing-resize-hint");
        // Too small with the hint: pass.
        let nodes = vec![
            root(),
            node(
                1,
                Some(0),
                Some("layer-resize-hint"),
                "element",
                [0.0, 0.0, 900.0, 600.0],
            ),
        ];
        assert!(missing_resize_hint(&nodes, 900.0, 600.0).is_none());
        // Hint present but hidden: flagged.
        let mut hidden = nodes;
        hidden[1].visible = false;
        assert!(missing_resize_hint(&hidden, 900.0, 600.0).is_some());
        // At or above the minimum: pass without a hint.
        assert!(missing_resize_hint(&[root()], 1000.0, 640.0).is_none());
        assert!(missing_resize_hint(&[root()], 1280.0, 800.0).is_none());
        // One dimension below the minimum is enough to need the hint.
        assert!(missing_resize_hint(&[root()], 1280.0, 600.0).is_some());
        assert!(missing_resize_hint(&[root()], 900.0, 800.0).is_some());
    }

    #[test]
    fn splitter_bounds_cover_every_overhaul_divider() {
        // Defaults, min and max from the shared contract table.
        let cases: &[(&str, f32, f32, f32)] = &[
            ("monitor_dock_h", 240.0, 140.0, 0.6 * 800.0),
            ("job_drawer_w", 380.0, 320.0, 560.0),
            ("viewer_presets_w", 240.0, 160.0, 360.0),
            ("viewer_edit_w", 356.0, 280.0, 520.0),
            ("viewer_histogram_h", 150.0, 64.0, 200.0),
            ("viewer_filmstrip_h", 100.0, 64.0, 220.0),
            ("preview_metrics_h", 140.0, 80.0, 300.0),
        ];
        let cfg = rn_core::config::AppConfig::default();
        for &(key, def, min, max) in cases {
            let spec = rn_core::config::splitter_def(key).expect(key);
            assert_eq!(spec.default, def, "{key} default");
            assert_eq!(spec.min, min, "{key} min");
            assert_eq!(cfg.splitter(key), def, "{key} default from config");
            assert_eq!(
                rn_core::config::clamp_splitter(key, 0.0, 800.0),
                min,
                "{key} clamps up to min"
            );
            assert_eq!(
                rn_core::config::clamp_splitter(key, 99999.0, 800.0),
                max,
                "{key} clamps down to max"
            );
        }
        // Monitor dock max follows the window height (60% of 640 = 384).
        assert_eq!(
            rn_core::config::clamp_splitter("monitor_dock_h", 500.0, 640.0),
            384.0
        );
        assert_eq!(
            rn_core::config::clamp_splitter("monitor_dock_h", 50.0, 640.0),
            140.0
        );
    }
}
