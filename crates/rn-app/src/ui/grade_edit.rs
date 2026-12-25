// Render Night - Quick Grade Edit panel view (G2)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The panel is data-driven from upstream LightCraft controls: every range,
// default, step, decimals, label and track comes from
// `rn_grade::controls::CONTROLS` (the same list as docs/lightcraft-controls.json).
// Only the section order, grouping and custom-widget layout is written here.

use blenderui::color::Rgba;
use blenderui::components::*;
use blenderui::element::{canvas, canvas_with};
use blenderui::events::{
    ChangeEvent, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ScrollWheelEvent,
};
use blenderui::geometry::{point, px, size, Bounds};
use blenderui::html::*;
use blenderui::window::{Context, Window};
use blenderui::{ParentElement, Styled};

use super::controls::{toggle_button, toggle_button_tip};
use super::splitter::{horizontal_divider, vertical_divider};
use super::theme;
use crate::grade::{
    display_spec, read_control, snap_value, CompareMode, ControlSpec, DragKind, GradeGroup,
    GradeSession, ViewerMode, CURVE_PARAM_CONTROLS, DETAIL_NR_CONTROLS, DETAIL_SHARPEN_CONTROLS,
    EFFECTS_CONTROLS, GRADING_WHEELS, GRAIN_CONTROLS, LIGHT_CONTROLS, MIXER_BANDS, MIXER_BAND_KEYS,
    VIGNETTE_CONTROLS,
};
use crate::state::{AppState, NavItem};
use crate::AppView;
use rn_core::config::ViewerProxy;
use rn_grade::controls::Track;
use rn_grade::DevicePreference;
use std::sync::{Arc, Mutex};

const BAND_COLORS: [u32; 8] = [
    0xd23c3c, 0xe6862f, 0xe6c93c, 0x4cb85a, 0x3cc8c8, 0x3c78d2, 0x8a52c8, 0xc84c9c,
];

fn c(hex: u32) -> Rgba {
    theme::hex_rgb(hex)
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> Rgba {
    Rgba { r, g, b, a }
}

fn hue_color(h: f32) -> Rgba {
    let h = h.rem_euclid(360.0) / 60.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    rgba(r, g, b, 1.0)
}

fn fmt_value(v: f64, decimals: u8) -> String {
    format!("{:.*}", decimals as usize, v)
}

fn control_title(id: &str) -> String {
    let sp = display_spec(id);
    format!(
        "{}: {} to {}, default {} (double-click resets, Shift-drag is fine)",
        sp.label,
        fmt_value(sp.min, sp.decimals),
        fmt_value(sp.max, sp.decimals),
        fmt_value(sp.default, sp.decimals)
    )
}

pub fn render_grade_view(
    state: &AppState,
    cx: &Context<AppView>,
    viewport_w: f32,
    viewport_h: f32,
) -> blenderui::element::Div {
    let Some(g) = state.grade.as_ref() else {
        return div();
    };
    hydrate_control_helpers(g);
    RENDER_WEAK.with(|cell| *cell.borrow_mut() = Some(cx.weak_entity()));
    let view = build_grade_view(state, g, cx, viewport_w, viewport_h);
    RENDER_WEAK.with(|cell| *cell.borrow_mut() = None);
    clear_control_helpers();
    view
}

// Hover tooltips need the view entity to store hover state; keep it next to
// the control snapshot for the duration of one render.
thread_local! {
    static RENDER_WEAK: std::cell::RefCell<Option<blenderui::window::WeakEntity<AppView>>> =
        const { std::cell::RefCell::new(None) };
}

fn attach_grade_tooltip(
    el: blenderui::element::Div,
    id: String,
    text: String,
) -> blenderui::element::Div {
    let weak = RENDER_WEAK.with(|cell| *cell.borrow());
    match weak {
        Some(weak) => crate::ui::tooltip::attach_tooltip(el, weak, id, text),
        None => el,
    }
}

fn build_grade_view(
    state: &AppState,
    g: &GradeSession,
    cx: &Context<AppView>,
    viewport_w: f32,
    viewport_h: f32,
) -> blenderui::element::Div {
    let weak = cx.weak_entity();
    let root = div()
        .styled()
        .id("grade-root")
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .bg(theme::BG_WINDOW)
        .flex()
        .flex_col()
        .overflow_hidden()
        .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, window, cx| {
            let mut changed = crate::ui::splitter::root_mouse_move(&mut this.state, e, window);
            if let Some(g) = this.state.grade.as_mut() {
                if handle_pointer_move(g, window, e.position.x.0, e.position.y.0, e.modifiers) {
                    changed = true;
                }
            }
            if changed {
                cx.notify();
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _e: &MouseUpEvent, _w, cx| {
                let mut changed = crate::ui::splitter::root_mouse_up(&mut this.state);
                if let Some(g) = this.state.grade.as_mut() {
                    g.end_interaction();
                    changed = true;
                }
                if changed {
                    cx.notify();
                }
            }),
        )
        .child(render_viewer_header(state, g, cx))
        .child(if g.viewer_mode == ViewerMode::Grade {
            render_grade_body(state, g, weak, cx, viewport_w, viewport_h)
        } else {
            render_player_body(state, g, weak, cx, viewport_h)
        });
    // Floating group copy/paste popup.
    if let Some(popup) = g.group_popup.as_ref() {
        let mut panel = div()
            .styled()
            .w(px(340.0))
            .bg(theme::BG_PANEL)
            .rounded_md()
            .border_2()
            .border_color(theme::BORDER_FOCUS)
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .text_sm()
                    .font_bold()
                    .text_color(theme::TEXT_PRIMARY)
                    .child(if popup.paste {
                        "Paste Settings"
                    } else {
                        "Copy Settings"
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme::TEXT_MUTED)
                    .child(if popup.paste {
                        "Paste only the chosen groups from the copied settings."
                    } else {
                        "Choose the groups to copy to the clipboard."
                    }),
            );
        for group in GradeGroup::ALL {
            let key = group.key();
            let checked = popup.selected.contains(key);
            let label = format!("{} {}", if checked { "[x]" } else { "[ ]" }, group.label());
            panel = panel.child(
                div()
                    .id(format!("grade-group-{key}"))
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded_xs()
                    .bg(if checked {
                        theme::BG_SELECTED
                    } else {
                        theme::BG_INPUT
                    })
                    .text_xs()
                    .text_color(theme::TEXT_PRIMARY)
                    .cursor_pointer()
                    .child(label)
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        if let Some(g) = this.state.grade.as_mut() {
                            g.toggle_group_selection(key);
                        }
                        cx.notify();
                    })),
            );
        }
        panel = panel.child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(px(8.0))
                .child(
                    Button()
                        .id("grade-group-cancel")
                        .child("Cancel")
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            if let Some(g) = this.state.grade.as_mut() {
                                g.group_popup = None;
                            }
                            cx.notify();
                        })),
                )
                .child(
                    Button()
                        .id("grade-group-confirm")
                        .child(if popup.paste { "Paste" } else { "Copy" })
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            if let Some(g) = this.state.grade.as_mut() {
                                g.confirm_group_popup();
                            }
                            cx.notify();
                        })),
                ),
        );
        return root.child(
            div()
                .styled()
                .absolute()
                .inset(px(0.0))
                .w_full()
                .h_full()
                .bg(theme::OVERLAY_DIM)
                .flex()
                .items_center()
                .justify_center()
                .child(panel),
        );
    }
    root
}

/// Slim viewer header shared by Player and Grade mode.
fn render_viewer_header(
    state: &AppState,
    g: &GradeSession,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    let dir_name = g
        .sequence_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("sequence")
        .to_string();
    let meta = if g.gaps.is_empty() {
        format!("{} frames", g.frames.len())
    } else {
        format!("{} frames · {} gaps", g.frames.len(), g.gaps.len())
    };
    let is_grade = g.viewer_mode == ViewerMode::Grade;

    let running_job = state.active_job_id.as_ref().and_then(|id| {
        state
            .queue_state
            .jobs
            .iter()
            .position(|j| &j.id == id)
            .map(|i| {
                let total = state.queue_state.jobs.len();
                let pct = state
                    .queue_state
                    .jobs
                    .get(i)
                    .map(|j| j.progress.clamp(0.0, 100.0))
                    .unwrap_or(0.0);
                (i, total, pct)
            })
    });
    let is_running = state.queue_status == rn_core::queue::QueueStatus::Running;
    let is_paused = state.queue_status == rn_core::queue::QueueStatus::Paused;

    let mut row = div()
        .styled()
        .w_full()
        .h(px(40.0))
        .flex_none()
        .bg(theme::BG_HEADER)
        .border_b_1()
        .border_color(theme::BORDER)
        .px(px(10.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .child(
            Button()
                .id("grade-close")
                .child("← Back")
                .on_click(cx.listener(|this, _e, _w, cx| {
                    this.state.close_grade_session();
                    cx.notify();
                })),
        )
        .child(
            Button()
                .id("btn-viewer-open")
                .child("Open…")
                .on_click(cx.listener(|this, _e, _w, cx| {
                    this.state.prompt_sequence_folder();
                    cx.notify();
                })),
        )
        .child(
            span()
                .id("viewer-title")
                .text_sm()
                .font_bold()
                .text_color(theme::TEXT_PRIMARY)
                .max_w(px(220.0))
                .truncate()
                .child(dir_name),
        )
        .child(
            span()
                .id("viewer-meta")
                .text_xs()
                .text_color(theme::TEXT_MUTED)
                .whitespace_nowrap()
                .child(meta),
        )
        .child(div().flex_1().min_w(px(4.0)));
    // Video proxy still extracting: the viewer already shows the first frames.
    if let Some((frames, total)) = state.video_build_progress {
        let label = match total.filter(|t| *t > 0) {
            Some(t) => format!("Building video proxy… {}/{} frames", frames.min(t), t),
            None => format!("Building video proxy… {frames} frames"),
        };
        row = row.child(
            span()
                .id("viewer-proxy-progress")
                .text_xs()
                .text_color(theme::ACCENT_BLUE)
                .whitespace_nowrap()
                .child(label),
        );
    }
    if is_running || is_paused {
        if let Some((idx, total, pct)) = running_job {
            row = row.child(
                div()
                    .id("viewer-queue-pill")
                    .flex()
                    .flex_none()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded_full()
                    .bg(theme::STATUS_ACTIVE_BG)
                    .border_1()
                    .border_color(theme::ACCENT_GREEN)
                    .text_xs()
                    .whitespace_nowrap()
                    .text_color(theme::STATUS_ACTIVE_TEXT)
                    .cursor_pointer()
                    .child(if is_paused {
                        format!("● Paused job {}/{} · {:.0}%", idx + 1, total, pct)
                    } else {
                        format!("● Rendering job {}/{} · {:.0}%", idx + 1, total, pct)
                    })
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        this.state.set_nav_item(NavItem::Queue);
                        this.state.close_grade_session();
                        cx.notify();
                    })),
            );
        }
    }
    // Proxy dropdown: changes the viewer proxy mode and persists the default.
    let current_proxy = g.proxy;
    let mut proxy_dd = Dropdown().id("viewer-proxy-mode").on_change(cx.listener(
        |this, e: &ChangeEvent, _w, cx| {
            let proxy = ViewerProxy::from_key(e.value.as_str());
            this.state.ui_config.viewer_default_proxy = proxy;
            if let Some(g) = this.state.grade.as_mut() {
                g.proxy = proxy;
            }
            crate::ui::proxy_adapter::apply_viewer_proxy(&mut this.state, proxy);
            cx.notify();
        },
    ));
    for p in ViewerProxy::ALL {
        proxy_dd = proxy_dd.child(
            option()
                .value(p.key())
                .selected(p == current_proxy)
                .child(format!("Proxy: {}", p.label())),
        );
    }
    row.child(proxy_dd)
        .child(toggle_button_tip(
            cx,
            "viewer-mode-grade",
            "Color Grade",
            "Toggle the Color Grade workspace",
            is_grade,
            |s| {
                if let Some(g) = s.grade.as_mut() {
                    g.viewer_mode = if g.viewer_mode == ViewerMode::Grade {
                        ViewerMode::Player
                    } else {
                        ViewerMode::Grade
                    };
                }
            },
        ))
        .child(
            Button()
                .id("grade-export-open")
                .child("Export…")
                .on_click(cx.listener(|this, _e, _w, cx| {
                    this.state.open_grade_export();
                    cx.notify();
                })),
        )
}

/// VLC-style player body: full viewport, optional filmstrip drawer, transport.
fn render_player_body(
    state: &AppState,
    g: &GradeSession,
    weak: blenderui::window::WeakEntity<AppView>,
    cx: &Context<AppView>,
    viewport_h: f32,
) -> blenderui::element::Div {
    let mut col = div()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(render_viewport_area(g, weak, cx, true));
    if g.filmstrip_open {
        let h = state
            .ui_config
            .splitter("viewer_filmstrip_h")
            .min((viewport_h * 0.35).max(64.0));
        col = col
            .child(horizontal_divider(
                "splitter-viewer-filmstrip",
                "viewer_filmstrip_h",
                -1.0,
                cx,
            ))
            .child(render_filmstrip(g, weak, cx, h));
    }
    col.child(render_transport_bar(g, weak, cx, false, true, true))
}

/// Color Grade workspace: secondary grade bar + Presets | Viewport | Edit.
fn render_grade_body(
    state: &AppState,
    g: &GradeSession,
    weak: blenderui::window::WeakEntity<AppView>,
    cx: &Context<AppView>,
    viewport_w: f32,
    viewport_h: f32,
) -> blenderui::element::Div {
    let presets_collapsed = g.open_sections.contains("ui:presets-collapsed");
    let edit_collapsed = g.open_sections.contains("ui:edit-collapsed");
    let base_p = state.ui_config.splitter("viewer_presets_w");
    let base_e = state.ui_config.splitter("viewer_edit_w");
    let max_cols = (viewport_w - 260.0).max(360.0);
    let (mut pw, mut ew) = (base_p, base_e);
    if pw + ew > max_cols {
        let over = pw + ew - max_cols;
        let cut_e = over.min((ew - 280.0).max(0.0));
        ew -= cut_e;
        pw = (pw - (over - cut_e)).max(160.0);
    }
    if presets_collapsed {
        pw = 104.0;
    }
    if edit_collapsed {
        ew = ew.min(160.0);
    }
    let film_h = state
        .ui_config
        .splitter("viewer_filmstrip_h")
        .min((viewport_h * 0.3).max(64.0));

    let mut viewer_col = div()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(render_viewport_area(g, weak, cx, false));
    if g.filmstrip_open {
        viewer_col = viewer_col
            .child(horizontal_divider(
                "splitter-viewer-filmstrip",
                "viewer_filmstrip_h",
                -1.0,
                cx,
            ))
            .child(render_filmstrip(g, weak, cx, film_h));
    }
    let column_w = viewport_w - pw - ew - 10.0;
    viewer_col = viewer_col.child(render_transport_bar(
        g,
        weak,
        cx,
        column_w < 720.0,
        false,
        false,
    ));

    div()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(render_grade_bar(g, cx))
        .child(
            div()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .flex()
                .flex_row()
                .overflow_hidden()
                .child(render_presets_column(g, cx, pw))
                .child(vertical_divider(
                    "splitter-viewer-presets",
                    "viewer_presets_w",
                    1.0,
                    cx,
                ))
                .child(viewer_col)
                .child(vertical_divider(
                    "splitter-viewer-edit",
                    "viewer_edit_w",
                    -1.0,
                    cx,
                ))
                .child(render_edit_panel(state, g, weak, cx, ew, viewport_h)),
        )
}

/// Secondary grade bar, shown only in Color Grade mode.
fn render_grade_bar(g: &GradeSession, cx: &Context<AppView>) -> blenderui::element::Div {
    let mut versions_row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(3.0))
        .flex_none();
    for v in &g.versions {
        let name = v.clone();
        let active = *v == g.version_name;
        let btn = Button()
            .id(format!("grade-version-{v}"))
            .child(format!(
                "{}{}",
                v,
                if active {
                    if g.slot == rn_grade::AbSlot::A {
                        " A"
                    } else {
                        " B"
                    }
                } else {
                    ""
                }
            ))
            .on_click(cx.listener(move |this, _e, _w, cx| {
                if let Some(g) = this.state.grade.as_mut() {
                    g.switch_version(&name);
                }
                cx.notify();
            }));
        versions_row = versions_row.child(btn);
    }
    let device = match g.device_pref {
        DevicePreference::Auto => "auto",
        DevicePreference::Gpu => "gpu",
        DevicePreference::Cpu => "cpu",
    };
    let row1 =
        div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(4.0))
            .child(
                span()
                    .text_xs()
                    .text_color(theme::TEXT_MUTED)
                    .child("Versions"),
            )
            .child(versions_row)
            .child(
                Button()
                    .id("grade-version-new")
                    .child("+ Version")
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        if let Some(g) = this.state.grade.as_mut() {
                            g.new_version();
                        }
                        cx.notify();
                    })),
            )
            .child(Button().id("grade-slot-a").child("A").on_click(cx.listener(
                |this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.switch_slot(rn_grade::AbSlot::A);
                    }
                    cx.notify();
                },
            )))
            .child(Button().id("grade-slot-b").child("B").on_click(cx.listener(
                |this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.switch_slot(rn_grade::AbSlot::B);
                    }
                    cx.notify();
                },
            )))
            .child(div().flex_1().min_w(px(4.0)))
            .child(
                span()
                    .text_xs()
                    .text_color(theme::TEXT_MUTED)
                    .whitespace_nowrap()
                    .child(if g.applying_visible() {
                        "Applying…"
                    } else {
                        ""
                    }),
            )
            .child(
                span()
                    .text_xs()
                    .text_color(theme::TEXT_SECONDARY)
                    .whitespace_nowrap()
                    .child(if g.preview_device.is_empty() {
                        "preview".to_string()
                    } else {
                        g.preview_device.clone()
                    }),
            )
            .child(
                Dropdown()
                    .id("grade-device")
                    .on_change(cx.listener(|this, e: &ChangeEvent, _w, cx| {
                        if let Some(g) = this.state.grade.as_mut() {
                            g.device_pref = match e.value.as_str() {
                                "gpu" => DevicePreference::Gpu,
                                "cpu" => DevicePreference::Cpu,
                                _ => DevicePreference::Auto,
                            };
                            g.request_preview();
                        }
                        cx.notify();
                    }))
                    .child(
                        option()
                            .value("auto")
                            .selected(device == "auto")
                            .child("Auto"),
                    )
                    .child(option().value("gpu").selected(device == "gpu").child("GPU"))
                    .child(option().value("cpu").selected(device == "cpu").child("CPU")),
            );

    let show_orig = g.show_original;
    let side = g.compare == CompareMode::SideBySide;
    let split = g.compare == CompareMode::Split;
    let clip = g.show_clipping;
    let fit = g.fit;
    let bw = g.is_bw();

    let row2 = div()
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(4.0))
        .child(toggle_button(
            cx,
            "grade-before-after",
            "Original",
            show_orig,
            |s| {
                if let Some(g) = s.grade.as_mut() {
                    g.show_original = !g.show_original;
                }
            },
        ))
        .child(toggle_button(
            cx,
            "grade-compare-y",
            "Side by Side",
            side,
            |s| {
                if let Some(g) = s.grade.as_mut() {
                    g.show_original = false;
                    g.compare = if g.compare == CompareMode::SideBySide {
                        CompareMode::Off
                    } else {
                        CompareMode::SideBySide
                    };
                }
            },
        ))
        .child(toggle_button(
            cx,
            "grade-compare-split",
            "Split",
            split,
            |s| {
                if let Some(g) = s.grade.as_mut() {
                    g.compare = if g.compare == CompareMode::Split {
                        CompareMode::Off
                    } else {
                        CompareMode::Split
                    };
                }
            },
        ))
        .child(toggle_button(cx, "grade-clipping", "Clipping", clip, |s| {
            if let Some(g) = s.grade.as_mut() {
                g.show_clipping = !g.show_clipping;
            }
        }))
        .child(toggle_button(
            cx,
            "grade-histogram-toggle",
            "Histogram",
            g.show_histogram,
            |s| {
                if let Some(g) = s.grade.as_mut() {
                    g.show_histogram = !g.show_histogram;
                }
            },
        ))
        .child(toggle_button(cx, "grade-zoom-fit", "Fit", fit, |s| {
            if let Some(g) = s.grade.as_mut() {
                g.fit = true;
                g.zoom = 1.0;
                g.pan_x = 0.0;
                g.pan_y = 0.0;
            }
        }))
        .child(
            Button()
                .id("grade-zoom-100")
                .child("100%")
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.fit = false;
                        g.zoom = 1.0;
                        g.pan_x = 0.0;
                        g.pan_y = 0.0;
                    }
                    cx.notify();
                })),
        )
        .child(
            span()
                .text_xs()
                .text_color(theme::TEXT_MUTED)
                .whitespace_nowrap()
                .child(if fit {
                    "Fit".to_string()
                } else {
                    format!("{:.0}%", g.zoom * 100.0)
                }),
        )
        .child(
            div()
                .h(px(16.0))
                .w(px(1.0))
                .bg(theme::BORDER_LIGHT)
                .mx(px(2.0)),
        )
        .child(
            Button()
                .id("grade-auto")
                .child("Auto Tone")
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.apply_auto();
                    }
                    cx.notify();
                })),
        )
        .child(toggle_button(cx, "grade-bw", "B&W", bw, |s| {
            if let Some(g) = s.grade.as_mut() {
                g.toggle_treatment();
            }
        }))
        .child(
            Button()
                .id("grade-undo")
                .child("Undo")
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.undo();
                    }
                    cx.notify();
                })),
        )
        .child(
            Button()
                .id("grade-redo")
                .child("Redo")
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.redo();
                    }
                    cx.notify();
                })),
        )
        .child(
            Button()
                .id("grade-copy-open")
                .child("Copy…")
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.open_group_popup(false);
                    }
                    cx.notify();
                })),
        )
        .child(
            Button()
                .id("grade-paste-open")
                .child("Paste…")
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.open_group_popup(true);
                    }
                    cx.notify();
                })),
        )
        .child(
            Button()
                .id("grade-reset")
                .child("Reset All")
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.reset_all();
                    }
                    cx.notify();
                })),
        )
        .child(toggle_button_tip(
            cx,
            "viewer-filmstrip",
            "Filmstrip",
            "Show or hide the filmstrip",
            g.filmstrip_open,
            |s| {
                if let Some(g) = s.grade.as_mut() {
                    g.filmstrip_open = !g.filmstrip_open;
                }
            },
        ))
        .child(
            span()
                .text_xs()
                .text_color(theme::TEXT_MUTED)
                .max_w(px(140.0))
                .truncate()
                .child(g.status_message.clone().unwrap_or_default()),
        );

    div()
        .flex_none()
        .w_full()
        .bg(theme::BG_HEADER)
        .border_b_1()
        .border_color(theme::BORDER)
        .px(px(8.0))
        .py(px(4.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(row1)
        .child(row2)
}

fn render_presets_column(
    g: &GradeSession,
    cx: &Context<AppView>,
    width: f32,
) -> blenderui::element::Div {
    let collapsed = g.open_sections.contains("ui:presets-collapsed");
    let mut col = div()
        .styled()
        .flex_none()
        .w(px(width))
        .h_full()
        .bg(theme::BG_PANEL)
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(
            div()
                .id("grade-presets-collapse")
                .w_full()
                .px(px(8.0))
                .py(px(6.0))
                .border_b_1()
                .border_color(theme::BORDER)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .cursor_pointer()
                .child(
                    span()
                        .text_xs()
                        .text_color(theme::TEXT_SECONDARY)
                        .child(if collapsed { ">" } else { "v" }),
                )
                .child(
                    div()
                        .text_xs()
                        .font_bold()
                        .text_color(theme::TEXT_PRIMARY)
                        .child("PRESETS"),
                )
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        if !g.open_sections.remove("ui:presets-collapsed") {
                            g.open_sections.insert("ui:presets-collapsed".to_string());
                        }
                    }
                    cx.notify();
                })),
        );
    if collapsed {
        return col;
    }
    col = col.child(
        div()
            .w_full()
            .px(px(8.0))
            .py(px(4.0))
            .border_b_1()
            .border_color(theme::BORDER)
            .flex()
            .flex_row()
            .gap(px(3.0))
            .child(
                Button()
                    .id("grade-preset-save")
                    .child("Save")
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        if let Some(g) = this.state.grade.as_mut() {
                            g.save_current_as_preset();
                        }
                        cx.notify();
                    })),
            )
            .child(
                Button()
                    .id("grade-preset-import")
                    .child("Import")
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        if let Some(g) = this.state.grade.as_mut() {
                            g.import_presets_dialog();
                        }
                        cx.notify();
                    })),
            )
            .child(
                Button()
                    .id("grade-preset-export")
                    .child("Export")
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        if let Some(g) = this.state.grade.as_mut() {
                            g.export_current_preset_dialog();
                        }
                        cx.notify();
                    })),
            ),
    );
    let mut list = div()
        .id("grade-presets-list")
        .flex()
        .flex_col()
        .gap(px(2.0))
        .p(px(6.0))
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .on_scroll_wheel(cx.listener(|_, _e: &ScrollWheelEvent, _w, cx| cx.notify()));

    let mut groups: Vec<String> = Vec::new();
    for p in &g.presets {
        if p.builtin && !groups.contains(&p.group) {
            groups.push(p.group.clone());
        }
    }
    // Favourites first.
    let fav_indices: Vec<usize> = g
        .presets
        .iter()
        .enumerate()
        .filter(|(_, p)| g.favorites.contains(&p.id))
        .map(|(i, _)| i)
        .collect();
    if !fav_indices.is_empty() {
        list = list.child(group_header("Favourites"));
        for idx in fav_indices {
            list = list.child(preset_row(g, cx, idx));
        }
    }
    let user_indices: Vec<usize> = g
        .presets
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.builtin)
        .map(|(i, _)| i)
        .collect();
    if !user_indices.is_empty() {
        list = list.child(group_header("User Presets"));
        for idx in user_indices {
            list = list.child(preset_row(g, cx, idx));
        }
    }
    for group in groups {
        list = list.child(group_header(&group));
        for (idx, p) in g.presets.iter().enumerate() {
            if p.builtin && p.group == group {
                list = list.child(preset_row(g, cx, idx));
            }
        }
    }
    col = col.child(list).child(
        div()
            .px(px(8.0))
            .py(px(4.0))
            .border_t_1()
            .border_color(theme::BORDER)
            .text_xs()
            .text_color(theme::TEXT_MUTED)
            .child(format!(
                "{} built-in · {} user",
                g.presets.iter().filter(|p| p.builtin).count(),
                user_indices_len(g)
            )),
    );
    col
}

fn user_indices_len(g: &GradeSession) -> usize {
    g.presets.iter().filter(|p| !p.builtin).count()
}

fn group_header(name: &str) -> blenderui::element::Div {
    div()
        .mt(px(4.0))
        .px(px(2.0))
        .text_xs()
        .font_bold()
        .text_color(theme::TEXT_MUTED)
        .child(name.to_string())
}

fn preset_row(g: &GradeSession, cx: &Context<AppView>, idx: usize) -> blenderui::element::Div {
    let p = &g.presets[idx];
    let id = p.id.clone();
    let id_fav = id.clone();
    let id_del = id.clone();
    let name = p.name.clone();
    let is_fav = g.favorites.contains(&id);
    let row_id = format!("grade-preset-{}", id);
    let fav_id = format!("grade-preset-fav-{}", id);
    let del_id = format!("grade-preset-delete-{}", id);
    let active = g.last_preset.as_ref().map(|(i, _)| *i) == Some(idx);
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .child(
            div()
                .id(row_id)
                .flex_1()
                .px(px(5.0))
                .py(px(3.0))
                .rounded_xs()
                .bg(if active {
                    theme::BG_SELECTED
                } else {
                    Rgba::TRANSPARENT
                })
                .border_1()
                .border_color(if active {
                    theme::BORDER_FOCUS
                } else {
                    Rgba::TRANSPARENT
                })
                .text_xs()
                .text_color(theme::TEXT_PRIMARY)
                .truncate()
                .child(name)
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.apply_preset_at(idx, 100.0);
                    }
                    cx.notify();
                })),
        )
        .child(
            Button()
                .id(fav_id)
                .child(if is_fav { "*" } else { "-" })
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.toggle_favorite(&id_fav);
                    }
                    cx.notify();
                })),
        );
    if !p.builtin {
        row = row.child(Button().id(del_id).child("x").on_click(cx.listener(
            move |this, _e, _w, cx| {
                if let Some(g) = this.state.grade.as_mut() {
                    g.delete_user_preset(&id_del);
                }
                cx.notify();
            },
        )));
    }
    row
}

fn timeline_cell_rect(b: Bounds<f32>, cell_w: f32, offset: usize) -> Bounds<f32> {
    Bounds {
        origin: point(b.origin.x + offset as f32 * cell_w, b.origin.y),
        size: size(cell_w, b.size.height),
    }
}

fn draw_timeline(b: Bounds<f32>, p: &mut blenderui::paint::Painter, g: &GradeSession) {
    p.fill(b, theme::BG_WINDOW);
    let n = g.frames.len();
    if n == 0 {
        return;
    }
    let (cell_w, start, visible) =
        crate::grade::timeline::filmstrip_layout(n, b.size.width, g.timeline.zoom, g.frame_index);
    let thumbs = g
        .timeline
        .thumbnail_worker
        .thumbs
        .lock()
        .ok()
        .map(|m| m.clone())
        .unwrap_or_default();
    for local in 0..visible {
        let idx = start + local;
        if idx >= n {
            break;
        }
        let cell = timeline_cell_rect(b, cell_w, local);
        let gap = (cell_w * 0.04).clamp(0.5, 2.0);
        let frame_rect = Bounds {
            origin: point(cell.origin.x + gap, cell.origin.y + gap),
            size: size(
                (cell.size.width - gap * 2.0).max(1.0),
                (cell.size.height - gap * 2.0).max(1.0),
            ),
        };
        let mut drew = false;
        if let Some(entry) = thumbs.get(&idx) {
            if entry.settings_hash == g.timeline.settings_hash {
                let img = if g.timeline.graded {
                    &entry.graded
                } else {
                    &entry.original
                };
                let iw = img.width as f32;
                let ih = img.height as f32;
                let scale =
                    (frame_rect.size.width / iw.max(1.0)).min(frame_rect.size.height / ih.max(1.0));
                let w = iw * scale;
                let h = ih * scale;
                let rect = Bounds {
                    origin: point(
                        frame_rect.origin.x + (frame_rect.size.width - w) * 0.5,
                        frame_rect.origin.y + (frame_rect.size.height - h) * 0.5,
                    ),
                    size: size(w, h),
                };
                p.image(rect, &img.image);
                drew = true;
            }
        }
        if !drew {
            p.quad(frame_rect, 0.0, theme::BG_INPUT, theme::BORDER, 1.0);
        }
        let is_current = idx == g.frame_index;
        if is_current {
            p.quad(cell, 0.0, theme::BG_PANEL, theme::ACCENT_BLUE_LIGHT, 2.0);
        }
        if cell_w >= 34.0 {
            let label = g.frames[idx]
                .frame_number
                .map(|f| f.to_string())
                .unwrap_or_else(|| (idx + 1).to_string());
            p.text(
                cell.origin.x + 4.0,
                cell.origin.y + cell.size.height - 13.0,
                &label,
                10.0,
                theme::TEXT_PRIMARY,
            );
        }
    }
    // In / out markers.
    let x_of = |idx: usize| -> f32 {
        let local = idx.saturating_sub(start) as f32;
        b.origin.x + (local + 0.5) * cell_w
    };
    if let Some(inp) = g.timeline.in_index {
        if inp >= start && inp < start + visible {
            let x = x_of(inp) - cell_w * 0.5;
            p.fill(
                Bounds {
                    origin: point(x, b.origin.y),
                    size: size(2.0, b.size.height),
                },
                theme::ACCENT_GREEN,
            );
            p.text(x + 2.0, b.origin.y + 2.0, "IN", 9.0, theme::ACCENT_GREEN);
        }
    }
    if let Some(out) = g.timeline.out_index {
        if out >= start && out < start + visible {
            let x = x_of(out) + cell_w * 0.5;
            p.fill(
                Bounds {
                    origin: point(x, b.origin.y),
                    size: size(2.0, b.size.height),
                },
                theme::ACCENT_ORANGE,
            );
            p.text(x - 18.0, b.origin.y + 2.0, "OUT", 9.0, theme::ACCENT_ORANGE);
        }
    }
    // Playhead.
    if g.frame_index >= start && g.frame_index < start + visible {
        let x = x_of(g.frame_index);
        p.fill(
            Bounds {
                origin: point(x - 1.0, b.origin.y),
                size: size(2.0, b.size.height),
            },
            theme::TEXT_PRIMARY,
        );
    }
}

thread_local! {
    static SCRUB_HOVER: std::cell::RefCell<Option<(f32, usize)>> =
        const { std::cell::RefCell::new(None) };
}

fn scrub_index_from_x(g: &GradeSession, px_x: f32, b: Bounds<f32>) -> usize {
    let n = g.frames.len();
    if n == 0 {
        return 0;
    }
    let x0 = b.origin.x + 6.0;
    let w = (b.size.width - 12.0).max(1.0);
    let rel = ((px_x - x0) / w).clamp(0.0, 1.0);
    ((rel * (n.saturating_sub(1)) as f32).round() as usize).min(n - 1)
}

fn draw_scrub_bar(
    b: Bounds<f32>,
    p: &mut blenderui::paint::Painter,
    g: &GradeSession,
    hover: Option<(f32, usize)>,
) {
    let n = g.frames.len();
    let x0 = b.origin.x + 6.0;
    let w = (b.size.width - 12.0).max(1.0);
    let y = b.origin.y + b.size.height * 0.5;
    let track = Bounds {
        origin: point(x0, y - 2.0),
        size: size(w, 4.0),
    };
    p.quad(track, 2.0, theme::BG_INPUT, theme::BORDER, 1.0);
    let ratio = if n > 1 {
        g.frame_index as f32 / (n - 1) as f32
    } else {
        0.0
    };
    if ratio > 0.0 {
        p.quad(
            Bounds {
                origin: point(x0, y - 2.0),
                size: size(w * ratio, 4.0),
            },
            2.0,
            theme::ACCENT_BLUE,
            Rgba::TRANSPARENT,
            0.0,
        );
    }
    if let Some(inp) = g.timeline.in_index {
        let r = if n > 1 {
            inp as f32 / (n - 1) as f32
        } else {
            0.0
        };
        let x = x0 + w * r;
        p.fill(
            Bounds {
                origin: point(x, b.origin.y + 2.0),
                size: size(2.0, b.size.height - 4.0),
            },
            theme::ACCENT_GREEN,
        );
    }
    if let Some(out) = g.timeline.out_index {
        let r = if n > 1 {
            out as f32 / (n - 1) as f32
        } else {
            0.0
        };
        let x = x0 + w * r;
        p.fill(
            Bounds {
                origin: point(x, b.origin.y + 2.0),
                size: size(2.0, b.size.height - 4.0),
            },
            theme::ACCENT_ORANGE,
        );
    }
    let hx = x0 + w * ratio;
    p.oval(
        Bounds {
            origin: point(hx - 5.0, y - 5.0),
            size: size(10.0, 10.0),
        },
        theme::TEXT_PRIMARY,
        theme::BG_INPUT,
        1.0,
    );
    if let Some((mx, idx)) = hover {
        if idx < n {
            let fx = x0
                + w * (if n > 1 {
                    idx as f32 / (n - 1) as f32
                } else {
                    0.0
                });
            p.fill(
                Bounds {
                    origin: point(fx - 0.5, b.origin.y + 1.0),
                    size: size(1.0, b.size.height - 2.0),
                },
                theme::TEXT_MUTED,
            );
            let label = format!(
                "Frame {} · {}",
                g.frames[idx].frame_number.unwrap_or(idx as u64 + 1),
                crate::grade::timeline::timecode(
                    g.frames[idx].frame_number.unwrap_or(idx as u64 + 1) as i64,
                    g.frame_fps()
                )
            );
            let lx = (fx + 6.0)
                .min(b.origin.x + b.size.width - 120.0)
                .max(mx.min(b.origin.x));
            p.text(lx, b.origin.y + 1.0, &label, 10.0, theme::TEXT_PRIMARY);
        }
    }
}

fn render_scrub_bar(
    weak: blenderui::window::WeakEntity<AppView>,
    cx: &Context<AppView>,
) -> blenderui::element::Div {
    let weak_paint = weak;
    let bounds_map = shared_bounds();
    let paint =
        move |b: Bounds<f32>, p: &mut blenderui::paint::Painter, app: &blenderui::window::App| {
            record_bounds(&bounds_map, "viewer-scrub", b);
            if let Some(entity) = weak_paint.upgrade_in(app) {
                let view = entity.read(app);
                if let Some(g) = view.state.grade.as_ref() {
                    let hover = SCRUB_HOVER.with(|h| *h.borrow());
                    draw_scrub_bar(b, p, g, hover);
                }
            }
        };
    canvas_with(paint)
        .id("viewer-scrub")
        .w_full()
        .h(px(18.0))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, e: &MouseDownEvent, _window, cx| {
                let Some(g) = this.state.grade.as_mut() else {
                    return;
                };
                if let Some(b) = g.cached_bounds("viewer-scrub") {
                    g.stop_playback();
                    g.timeline.scrubbing = true;
                    let idx = scrub_index_from_x(g, e.position.x.0, b);
                    g.set_frame_index(idx);
                }
                cx.notify();
            }),
        )
        .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _window, cx| {
            let Some(g) = this.state.grade.as_mut() else {
                return;
            };
            let Some(b) = g.cached_bounds("viewer-scrub") else {
                return;
            };
            let idx = scrub_index_from_x(g, e.position.x.0, b);
            if g.timeline.scrubbing {
                g.set_frame_index(idx);
                cx.notify();
            } else {
                let changed = SCRUB_HOVER.with(|h| {
                    let mut h = h.borrow_mut();
                    if *h != Some((e.position.x.0, idx)) {
                        *h = Some((e.position.x.0, idx));
                        true
                    } else {
                        false
                    }
                });
                if changed {
                    cx.notify();
                }
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _e: &MouseUpEvent, _window, cx| {
                if let Some(g) = this.state.grade.as_mut() {
                    g.timeline.scrubbing = false;
                    cx.notify();
                }
            }),
        )
}

fn render_viewport_area(
    g: &GradeSession,
    weak: blenderui::window::WeakEntity<AppView>,
    cx: &Context<AppView>,
    floating_controls: bool,
) -> blenderui::element::Div {
    let weak_paint = weak;
    let bounds_map = shared_bounds();
    let paint =
        move |b: Bounds<f32>, p: &mut blenderui::paint::Painter, app: &blenderui::window::App| {
            record_bounds(&bounds_map, "grade-viewer", b);
            if let Some(entity) = weak_paint.upgrade_in(app) {
                let view = entity.read(app);
                if let Some(g) = view.state.grade.as_ref() {
                    draw_viewer(b, p, g);
                }
            }
        };
    let canvas_el = canvas_with(paint)
        .id("grade-viewer")
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .on_scroll_wheel(cx.listener(|this, e: &ScrollWheelEvent, _window, cx| {
            let Some(g) = this.state.grade.as_mut() else {
                return;
            };
            let old = if g.fit {
                let base = match (g.cached_bounds("grade-viewer"), g.original.as_ref()) {
                    (Some(b), Some(img)) => {
                        (b.size.width / img.width as f32).min(b.size.height / img.height as f32)
                    }
                    _ => 1.0,
                };
                base.max(0.05)
            } else {
                g.zoom
            };
            let factor = 1.12f32.powf(e.delta.clamp(-6.0, 6.0));
            g.zoom = (old * factor).clamp(0.05, 16.0);
            g.fit = false;
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, e: &MouseDownEvent, _window, cx| {
                let Some(g) = this.state.grade.as_mut() else {
                    return;
                };
                let px_x = e.position.x.0;
                let px_y = e.position.y.0;
                if g.eyedropper {
                    if let (Some(b), Some(img)) = (
                        g.cached_bounds("grade-viewer"),
                        g.original.as_ref().or(g.graded.as_ref()),
                    ) {
                        let rect = viewer_image_rect(b, img.width as f32, img.height as f32, g);
                        if px_x >= rect.origin.x
                            && px_x <= rect.origin.x + rect.size.width
                            && px_y >= rect.origin.y
                            && px_y <= rect.origin.y + rect.size.height
                        {
                            let rx = (px_x - rect.origin.x) / rect.size.width.max(1.0);
                            let ry = (px_y - rect.origin.y) / rect.size.height.max(1.0);
                            g.apply_wb_eyedropper(rx, ry);
                            cx.notify();
                        }
                    }
                    return;
                }
                if e.click_count >= 2 {
                    g.fit = true;
                    g.zoom = 1.0;
                    g.pan_x = 0.0;
                    g.pan_y = 0.0;
                    cx.notify();
                    return;
                }
                let start_x = px_x;
                let start_y = px_y;
                let origin_x = g.pan_x;
                let origin_y = g.pan_y;
                let mut i = crate::grade::Interaction::new(
                    DragKind::Pan {
                        start_x,
                        start_y,
                        origin_x,
                        origin_y,
                    },
                    g.settings.clone(),
                );
                i.changed = true;
                i.last_x = start_x;
                i.last_y = start_y;
                g.interaction = Some(i);
                cx.notify();
            }),
        );
    let area = div()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(theme::VIEWPORT_BG)
        .child(canvas_el);
    let fit = g.fit;
    let fit_toggle = toggle_button(cx, "grade-zoom-fit", "Fit", fit, |s| {
        if let Some(g) = s.grade.as_mut() {
            g.fit = true;
            g.zoom = 1.0;
            g.pan_x = 0.0;
            g.pan_y = 0.0;
        }
    });
    let zoom_100 = Button()
        .id("grade-zoom-100")
        .child("100%")
        .on_click(cx.listener(|this, _e, _w, cx| {
            if let Some(g) = this.state.grade.as_mut() {
                g.fit = false;
                g.zoom = 1.0;
                g.pan_x = 0.0;
                g.pan_y = 0.0;
            }
            cx.notify();
        }));
    let overlay = div()
        .absolute()
        .top(px(8.0))
        .right(px(8.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .child(fit_toggle)
        .child(zoom_100);
    if floating_controls {
        area.child(overlay)
    } else {
        area
    }
}

fn render_transport_bar(
    g: &GradeSession,
    weak: blenderui::window::WeakEntity<AppView>,
    cx: &Context<AppView>,
    compact: bool,
    show_fit: bool,
    show_filmstrip: bool,
) -> blenderui::element::Div {
    let playing = g.timeline.playing;
    let speed = g.timeline.speed.abs().max(1.0);
    let in_on = g.timeline.in_index.is_some();
    let out_on = g.timeline.out_index.is_some();
    let cur = g
        .current_frame()
        .frame_number
        .unwrap_or(g.frame_index as u64 + 1);
    let next_speed = if speed < 1.5 {
        2.0
    } else if speed < 3.0 {
        4.0
    } else {
        1.0
    };
    let shuttle = attach_grade_tooltip(
        div()
            .id("viewer-shuttle")
            .px(px(6.0))
            .py(px(2.0))
            .rounded_sm()
            .bg(theme::BG_PANEL_ALT)
            .border_1()
            .border_color(theme::BORDER)
            .text_xs()
            .whitespace_nowrap()
            .text_color(theme::TEXT_SECONDARY)
            .cursor_pointer()
            .child(format!("{:.0}×", speed))
            .on_click(cx.listener(move |this, _e, _w, cx| {
                if let Some(g) = this.state.grade.as_mut() {
                    if g.timeline.playing {
                        g.start_playback(next_speed);
                    } else {
                        g.timeline.speed = next_speed;
                    }
                }
                cx.notify();
            })),
        "viewer-shuttle".to_string(),
        "Shuttle speed — J / K / L shuttle keys".to_string(),
    );
    let mut left = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .flex_shrink_0()
        .child(
            Button()
                .id("grade-tl-prev")
                .px(px(6.0))
                .py(px(2.0))
                .child(if compact { "◀" } else { "◀ Prev" })
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.step_frame(-1);
                    }
                    cx.notify();
                })),
        )
        .child(
            Button()
                .id("grade-tl-play")
                .px(px(6.0))
                .py(px(2.0))
                .child(if playing {
                    if compact {
                        "❚❚"
                    } else {
                        "❚❚ Pause"
                    }
                } else if compact {
                    "▶"
                } else {
                    "▶ Play"
                })
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.toggle_play();
                    }
                    cx.notify();
                })),
        )
        .child(
            Button()
                .id("grade-tl-next")
                .px(px(6.0))
                .py(px(2.0))
                .child(if compact { "▶" } else { "Next ▶" })
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.step_frame(1);
                    }
                    cx.notify();
                })),
        )
        .child(if compact { div() } else { shuttle })
        .child(
            Button()
                .id("grade-tl-in")
                .px(px(6.0))
                .py(px(2.0))
                .child(if compact { "In" } else { "Set In" })
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.set_in_marker();
                    }
                    cx.notify();
                })),
        )
        .child(
            Button()
                .id("grade-tl-out")
                .px(px(6.0))
                .py(px(2.0))
                .child(if compact { "Out" } else { "Set Out" })
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.set_out_marker();
                    }
                    cx.notify();
                })),
        );
    if in_on || out_on {
        left = left.child(
            Button()
                .id("grade-tl-clear")
                .px(px(6.0))
                .py(px(2.0))
                .child("Clear")
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.clear_markers();
                    }
                    cx.notify();
                })),
        );
    }
    let _ = weak;
    div()
        .flex_none()
        .w_full()
        .bg(theme::TRANSPORT_BG)
        .border_t_1()
        .border_color(theme::BORDER)
        .px(px(4.0))
        .py(px(5.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(render_scrub_bar(weak, cx))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(2.0))
                .child(left)
                .child(div().flex_1().min_w(px(0.0)))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .child(if compact {
                            span()
                                .id("grade-timecode")
                                .text_xs()
                                .font_bold()
                                .text_color(theme::TEXT_PRIMARY)
                                .whitespace_nowrap()
                                .child(g.frame_timecode())
                        } else {
                            span()
                                .id("grade-timecode")
                                .text_sm()
                                .font_bold()
                                .text_color(theme::TEXT_PRIMARY)
                                .whitespace_nowrap()
                                .child(g.frame_timecode())
                        })
                        .child(if compact {
                            div()
                        } else {
                            span()
                                .id("viewer-frame-counter")
                                .text_xs()
                                .text_color(theme::TEXT_SECONDARY)
                                .whitespace_nowrap()
                                .child(format!("Frame {} / {}", cur, g.frames.len()))
                        })
                        .child(if compact {
                            div()
                        } else {
                            span()
                                .text_xs()
                                .text_color(theme::TEXT_MUTED)
                                .whitespace_nowrap()
                                .child(format!("{:.0} fps", g.frame_fps()))
                        })
                        .child(if show_fit {
                            toggle_button(cx, "grade-zoom-fit", "Fit", g.fit, |s| {
                                if let Some(g) = s.grade.as_mut() {
                                    g.fit = true;
                                    g.zoom = 1.0;
                                    g.pan_x = 0.0;
                                    g.pan_y = 0.0;
                                }
                            })
                        } else {
                            div()
                        })
                        .child(if show_fit {
                            Button()
                                .id("grade-zoom-100")
                                .child("100%")
                                .on_click(cx.listener(|this, _e, _w, cx| {
                                    if let Some(g) = this.state.grade.as_mut() {
                                        g.fit = false;
                                        g.zoom = 1.0;
                                        g.pan_x = 0.0;
                                        g.pan_y = 0.0;
                                    }
                                    cx.notify();
                                }))
                        } else {
                            div()
                        })
                        .child(if show_filmstrip {
                            toggle_button_tip(
                                cx,
                                "viewer-filmstrip",
                                "Filmstrip",
                                "Show or hide the filmstrip",
                                g.filmstrip_open,
                                |s| {
                                    if let Some(g) = s.grade.as_mut() {
                                        g.filmstrip_open = !g.filmstrip_open;
                                    }
                                },
                            )
                        } else {
                            div()
                        }),
                ),
        )
}

fn render_filmstrip(
    g: &GradeSession,
    weak: blenderui::window::WeakEntity<AppView>,
    cx: &Context<AppView>,
    height: f32,
) -> blenderui::element::Div {
    let cache = g.timeline.cache.lock().ok().map(|c| c.clone());
    let (cache_building, cache_progress, cache_total, cache_label) = cache
        .map(|c| {
            let mb = c.bytes as f64 / (1024.0 * 1024.0);
            let label = if c.building {
                format!("Caching {}/{}", c.progress, c.total)
            } else if c.progress > 0 && c.progress == c.total {
                format!("Cached {} frames ({:.1} MB)", c.total, mb)
            } else {
                "Cache graded preview".to_string()
            };
            (c.building, c.progress, c.total, label)
        })
        .unwrap_or((false, 0, 0, "Cache graded preview".to_string()));
    let playing = g.timeline.playing;
    let speed = g.timeline.speed;
    let fps = g.timeline.measured_fps;
    let dropped = g.timeline.dropped;
    let graded = g.timeline.graded;
    let weak_paint = weak;
    let bounds_map = shared_bounds();
    let paint =
        move |b: Bounds<f32>, p: &mut blenderui::paint::Painter, app: &blenderui::window::App| {
            record_bounds(&bounds_map, "grade-timeline", b);
            if let Some(entity) = weak_paint.upgrade_in(app) {
                let view = entity.read(app);
                if let Some(g) = view.state.grade.as_ref() {
                    draw_timeline(b, p, g);
                }
            }
        };
    let body_h = (height - 28.0).max(20.0);
    div()
        .flex_none()
        .w_full()
        .h(px(height))
        .bg(theme::BG_PANEL)
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(
            div()
                .w_full()
                .h(px(28.0))
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .px(px(8.0))
                .bg(theme::BG_HEADER)
                .border_b_1()
                .border_color(theme::BORDER)
                .child(
                    Button()
                        .id("grade-tl-zoom-out")
                        .child("-")
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            if let Some(g) = this.state.grade.as_mut() {
                                g.timeline.zoom = (g.timeline.zoom / 1.5).max(1.0);
                            }
                            cx.notify();
                        })),
                )
                .child(
                    Button()
                        .id("grade-tl-zoom-in")
                        .child("+")
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            if let Some(g) = this.state.grade.as_mut() {
                                g.timeline.zoom = (g.timeline.zoom * 1.5).min(8.0);
                            }
                            cx.notify();
                        })),
                )
                .child(toggle_button(
                    cx,
                    "grade-tl-graded",
                    "Timeline: Graded",
                    graded,
                    |s| {
                        if let Some(g) = s.grade.as_mut() {
                            g.timeline.graded = !g.timeline.graded;
                        }
                    },
                ))
                .child(
                    Button()
                        .id("grade-cache-preview")
                        .child(cache_label)
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            if let Some(g) = this.state.grade.as_mut() {
                                g.toggle_cache_graded_preview();
                            }
                            cx.notify();
                        })),
                )
                .child(
                    span()
                        .text_xs()
                        .text_color(theme::TEXT_SECONDARY)
                        .truncate()
                        .child(if playing {
                            format!(
                                "Playback {:.0} fps at {:.0}x · dropped {}",
                                fps,
                                speed.abs().max(1.0),
                                dropped
                            )
                        } else if cache_building {
                            format!(
                                "Caching {:.0}%",
                                if cache_total > 0 {
                                    100.0 * cache_progress as f32 / cache_total as f32
                                } else {
                                    0.0
                                }
                            )
                        } else {
                            String::new()
                        }),
                ),
        )
        .child(
            canvas_with(paint)
                .id("grade-timeline")
                .w_full()
                .h(px(body_h))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, e: &MouseDownEvent, _window, cx| {
                        let Some(g) = this.state.grade.as_mut() else {
                            return;
                        };
                        if let Some(b) = g.cached_bounds("grade-timeline") {
                            g.stop_playback();
                            g.timeline.scrubbing = true;
                            g.set_frame_from_timeline_x(e.position.x.0, b);
                        }
                        cx.notify();
                    }),
                )
                .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _window, cx| {
                    let Some(g) = this.state.grade.as_mut() else {
                        return;
                    };
                    if g.timeline.scrubbing {
                        if let Some(b) = g.cached_bounds("grade-timeline") {
                            g.set_frame_from_timeline_x(e.position.x.0, b);
                            cx.notify();
                        }
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _e: &MouseUpEvent, _window, cx| {
                        if let Some(g) = this.state.grade.as_mut() {
                            g.timeline.scrubbing = false;
                            cx.notify();
                        }
                    }),
                ),
        )
}

fn viewer_image_rect(bounds: Bounds<f32>, img_w: f32, img_h: f32, g: &GradeSession) -> Bounds<f32> {
    let vw = bounds.size.width.max(1.0);
    let vh = bounds.size.height.max(1.0);
    let fit_scale = (vw / img_w.max(1.0)).min(vh / img_h.max(1.0));
    let scale = if g.fit {
        fit_scale
    } else {
        g.zoom.clamp(0.05, 16.0)
    };
    let iw = img_w.max(1.0) * scale;
    let ih = img_h.max(1.0) * scale;
    let cx = bounds.origin.x + vw * 0.5 + g.pan_x;
    let cy = bounds.origin.y + vh * 0.5 + g.pan_y;
    Bounds {
        origin: point(cx - iw * 0.5, cy - ih * 0.5),
        size: size(iw, ih),
    }
}

fn draw_viewer(b: Bounds<f32>, p: &mut blenderui::paint::Painter, g: &GradeSession) {
    p.fill(b, theme::BG_WINDOW);
    let graded = g.graded.as_ref();
    let original = g.original.as_ref();
    let show_orig_only = g.show_original && g.compare == CompareMode::Off;
    let display = if show_orig_only { original } else { graded };
    if let Some(img) = display {
        let rect = viewer_image_rect(b, img.width as f32, img.height as f32, g);
        p.quad(
            Bounds {
                origin: point(rect.origin.x - 1.0, rect.origin.y - 1.0),
                size: size(rect.size.width + 2.0, rect.size.height + 2.0),
            },
            0.0,
            theme::BG_INPUT,
            theme::BORDER_LIGHT,
            1.0,
        );
        match g.compare {
            CompareMode::SideBySide => {
                let half = Bounds {
                    origin: b.origin,
                    size: size(b.size.width * 0.5, b.size.height),
                };
                let half2 = Bounds {
                    origin: point(b.origin.x + b.size.width * 0.5, b.origin.y),
                    size: size(b.size.width * 0.5, b.size.height),
                };
                let before = g.original.as_ref().unwrap_or(img);
                let after = g.graded.as_ref().unwrap_or(img);
                let r1 = viewer_image_rect(half, before.width as f32, before.height as f32, g);
                let r2 = viewer_image_rect(half2, after.width as f32, after.height as f32, g);
                p.with_clip(half, |p| p.image(r1, &before.image));
                p.with_clip(half2, |p| {
                    p.image(r2, &after.image);
                    if g.show_clipping {
                        if let Some(ov) = g.overlay.as_ref() {
                            p.image(r2, &ov.image);
                        }
                    }
                });
                p.fill(
                    Bounds {
                        origin: point(b.origin.x + b.size.width * 0.5 - 0.5, b.origin.y),
                        size: size(1.0, b.size.height),
                    },
                    theme::BORDER_LIGHT,
                );
                p.text(
                    b.origin.x + 8.0,
                    b.origin.y + 6.0,
                    "Before",
                    11.0,
                    theme::TEXT_PRIMARY,
                );
                p.text(
                    b.origin.x + b.size.width * 0.5 + 8.0,
                    b.origin.y + 6.0,
                    "After",
                    11.0,
                    theme::TEXT_PRIMARY,
                );
            }
            CompareMode::Split => {
                p.image(rect, &img.image);
                if g.show_clipping {
                    if let Some(ov) = g.overlay.as_ref() {
                        p.image(rect, &ov.image);
                    }
                }
                if let Some(before) = g.original.as_ref() {
                    let clip = Bounds {
                        origin: rect.origin,
                        size: size(rect.size.width * 0.5, rect.size.height),
                    };
                    p.with_clip(clip, |p| p.image(rect, &before.image));
                    p.fill(
                        Bounds {
                            origin: point(
                                rect.origin.x + rect.size.width * 0.5 - 0.5,
                                rect.origin.y,
                            ),
                            size: size(1.0, rect.size.height),
                        },
                        theme::TEXT_PRIMARY,
                    );
                }
                p.text(
                    b.origin.x + 8.0,
                    b.origin.y + 6.0,
                    "Before",
                    11.0,
                    theme::TEXT_PRIMARY,
                );
                p.text(
                    b.origin.x + b.size.width - 48.0,
                    b.origin.y + 6.0,
                    "After",
                    11.0,
                    theme::TEXT_PRIMARY,
                );
            }
            CompareMode::Off => {
                p.image(rect, &img.image);
                if g.show_clipping && !show_orig_only {
                    if let Some(ov) = g.overlay.as_ref() {
                        p.image(rect, &ov.image);
                    }
                } else if g.show_clipping && show_orig_only {
                    if let Some(ov) = g.overlay.as_ref() {
                        // Clipping overlay always belongs to the graded image.
                        p.image(rect, &ov.image);
                    }
                }
                if show_orig_only {
                    p.text(
                        b.origin.x + 8.0,
                        b.origin.y + 6.0,
                        "Original",
                        11.0,
                        theme::TEXT_PRIMARY,
                    );
                }
            }
        }
    } else if let Some(err) = g.preview_error.as_ref() {
        p.text(
            b.origin.x + 12.0,
            b.origin.y + 12.0,
            &format!("Preview error: {err}"),
            12.0,
            theme::STATUS_FAILED_TEXT,
        );
    } else {
        p.text(
            b.origin.x + 12.0,
            b.origin.y + 12.0,
            if g.preview_pending {
                "Rendering preview..."
            } else {
                "No preview yet"
            },
            12.0,
            theme::TEXT_MUTED,
        );
    }
    if g.eyedropper {
        p.quad(
            Bounds {
                origin: point(b.origin.x + 8.0, b.origin.y + b.size.height - 30.0),
                size: size(300.0, 22.0),
            },
            4.0,
            rgba(0.05, 0.05, 0.05, 0.82),
            theme::BORDER_FOCUS,
            1.0,
        );
        p.text(
            b.origin.x + 16.0,
            b.origin.y + b.size.height - 25.0,
            "Eyedropper: click the image to neutralise white balance (W)",
            11.0,
            theme::TEXT_PRIMARY,
        );
    }
    if let Some(msg) = g.status_message.as_ref() {
        if !msg.is_empty() && g.eyedropper {
            p.text(
                b.origin.x + 12.0,
                b.origin.y + b.size.height - 44.0,
                msg,
                11.0,
                theme::TEXT_SECONDARY,
            );
        }
    }
}

// The old 3-column viewer column was replaced by `render_viewport_area`,
// `render_transport_bar` and `render_filmstrip` above.

fn section_header(
    cx: &Context<AppView>,
    key: &'static str,
    title: &'static str,
    open: bool,
    enabled: bool,
) -> blenderui::element::Div {
    div()
        .id(format!("grade-section-header-{key}"))
        .w_full()
        .px(px(6.0))
        .py(px(5.0))
        .bg(theme::BG_PANEL_ALT)
        .border_1()
        .border_color(theme::BORDER)
        .rounded_xs()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(5.0))
        .child(
            span()
                .text_xs()
                .text_color(theme::TEXT_MUTED)
                .child(if open { "v" } else { ">" }),
        )
        .child(
            span()
                .text_xs()
                .font_bold()
                .text_color(theme::TEXT_PRIMARY)
                .child(title),
        )
        .child(div().flex_1())
        .child(
            Button()
                .id(format!("grade-section-eye-{key}"))
                .child(if enabled { "eye" } else { "off" })
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    cx.stop_propagation();
                    if let Some(g) = this.state.grade.as_mut() {
                        g.toggle_section_enabled(match key {
                            "bw" => "bwMix",
                            "curve" => "curve",
                            k => k,
                        });
                    }
                    cx.notify();
                })),
        )
        .on_click(cx.listener(move |this, _e, _w, cx| {
            if let Some(g) = this.state.grade.as_mut() {
                if !g.open_sections.remove(key) {
                    g.open_sections.insert(key.to_string());
                }
            }
            cx.notify();
        }))
}

fn render_edit_panel(
    state: &AppState,
    g: &GradeSession,
    weak: blenderui::window::WeakEntity<AppView>,
    cx: &Context<AppView>,
    width: f32,
    viewport_h: f32,
) -> blenderui::element::Div {
    let collapsed = g.open_sections.contains("ui:edit-collapsed");
    let hist_h = state
        .ui_config
        .splitter("viewer_histogram_h")
        .min((viewport_h * 0.3).max(64.0));
    let mut panel = div()
        .styled()
        .flex_none()
        .w(px(width))
        .h_full()
        .bg(theme::BG_PANEL)
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(
            div()
                .id("grade-edit-collapse")
                .w_full()
                .px(px(8.0))
                .py(px(6.0))
                .bg(theme::BG_HEADER)
                .border_b_1()
                .border_color(theme::BORDER)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .cursor_pointer()
                .child(
                    span()
                        .text_xs()
                        .text_color(theme::TEXT_SECONDARY)
                        .child(if collapsed { ">" } else { "v" }),
                )
                .child(
                    span()
                        .text_xs()
                        .font_bold()
                        .text_color(theme::TEXT_PRIMARY)
                        .child("EDIT"),
                )
                .child(div().flex_1())
                .child(
                    span()
                        .text_xs()
                        .text_color(theme::TEXT_MUTED)
                        .whitespace_nowrap()
                        .child(format!(
                            "{} · {}",
                            g.version_name,
                            if g.slot == rn_grade::AbSlot::A {
                                "A"
                            } else {
                                "B"
                            }
                        )),
                )
                .on_click(cx.listener(|this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        if !g.open_sections.remove("ui:edit-collapsed") {
                            g.open_sections.insert("ui:edit-collapsed".to_string());
                        }
                    }
                    cx.notify();
                })),
        );
    if collapsed {
        return panel;
    }
    if g.show_histogram {
        panel = panel
            .child(
                div()
                    .w_full()
                    .h(px(hist_h))
                    .flex_none()
                    .p(px(6.0))
                    .bg(theme::BG_HEADER)
                    .child(render_histogram(g)),
            )
            .child(horizontal_divider(
                "splitter-viewer-histogram",
                "viewer_histogram_h",
                1.0,
                cx,
            ));
    }
    let mut scroll = div()
        .id("grade-edit-scroll")
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .overflow_y_scroll()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .on_scroll_wheel(cx.listener(|_, _e: &ScrollWheelEvent, _w, cx| cx.notify()));

    // Profile dropdown + the single authoritative Amount slider.
    {
        let current_profile = g.profile.id.clone();
        let mut dd = Dropdown().id("grade-profile").on_change(cx.listener(
            |this, e: &ChangeEvent, _w, cx| {
                if let Some(g) = this.state.grade.as_mut() {
                    if let Some(info) = rn_grade::builtin_profiles()
                        .iter()
                        .find(|p| p.id == e.value)
                    {
                        g.profile = info.clone();
                        let before = g.settings.clone();
                        if let Some(obj) = g.settings.as_object_mut() {
                            let profile = obj
                                .entry("profile".to_string())
                                .or_insert_with(|| serde_json::json!({}));
                            if let Some(pobj) = profile.as_object_mut() {
                                pobj.insert("id".to_string(), serde_json::json!(e.value));
                            }
                        }
                        if g.settings != before {
                            g.undo.push(before);
                            g.redo.clear();
                            g.last_preset = None;
                            g.persist();
                            g.request_preview();
                        }
                    }
                }
                cx.notify();
            },
        ));
        for info in rn_grade::builtin_profiles() {
            dd = dd.child(
                option()
                    .value(info.id.clone())
                    .selected(info.id == current_profile)
                    .child(format!("{} · {}", info.group, info.name)),
            );
        }
        scroll = scroll.child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            span()
                                .text_xs()
                                .text_color(theme::TEXT_SECONDARY)
                                .child("Profile"),
                        )
                        .child(dd),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            span()
                                .text_xs()
                                .text_color(theme::TEXT_SECONDARY)
                                .child("Amount"),
                        )
                        .child(
                            NumberSlider()
                                .id("grade-preset-amount")
                                .w(px(96.0))
                                .min(0.0)
                                .max(200.0)
                                .step(1.0)
                                .value(format!("{:.0}", g.preset_amount))
                                .on_change(cx.listener(|this, e: &ChangeEvent, _w, cx| {
                                    if let Some(g) = this.state.grade.as_mut() {
                                        g.set_preset_amount(e.number);
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            span()
                                .text_xs()
                                .text_color(theme::TEXT_MUTED)
                                .child(format!("{:.0}%", g.preset_amount)),
                        ),
                ),
        );
    }

    // Light (open by default)
    scroll = scroll.child(render_section(
        cx,
        weak,
        g,
        "light",
        "Light",
        LIGHT_CONTROLS.iter().map(|c| c.id).collect(),
        || {
            LIGHT_CONTROLS
                .iter()
                .map(|c| render_slider_row(cx, c.id))
                .collect()
        },
    ));

    // Color (collapsed; heavy sub-sections collapsed by default)
    scroll = scroll.child(render_section(
        cx,
        weak,
        g,
        "color",
        "Color",
        vec![
            "wb.temp",
            "wb.tint",
            "color.vibrance",
            "color.saturation",
            "grading.blending",
            "grading.balance",
        ],
        || {
            let mut body = Vec::new();
            let wb_mode = g
                .settings
                .get("wb")
                .and_then(|w| w.get("mode"))
                .and_then(|m| m.as_str())
                .unwrap_or("asShot")
                .to_string();
            let mut dd = Dropdown().id("grade-wb-preset").on_change(cx.listener(
                |this, e: &ChangeEvent, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.set_wb_mode(&e.value);
                    }
                    cx.notify();
                },
            ));
            for (value, label) in [
                ("asShot", "As Shot"),
                ("auto", "Auto"),
                ("daylight", "Daylight"),
                ("cloudy", "Cloudy"),
                ("shade", "Shade"),
                ("tungsten", "Tungsten"),
                ("fluorescent", "Fluorescent"),
                ("flash", "Flash"),
                ("custom", "Custom"),
            ] {
                dd = dd.child(
                    option()
                        .value(value)
                        .selected(wb_mode == value)
                        .child(label),
                );
            }
            body.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        span()
                            .text_xs()
                            .text_color(theme::TEXT_SECONDARY)
                            .child("White Balance"),
                    )
                    .child(dd)
                    .child(div().flex_1())
                    .child(Button().id("grade-wb-picker").child("Picker (W)").on_click(
                        cx.listener(|this, _e, _w, cx| {
                            if let Some(g) = this.state.grade.as_mut() {
                                g.eyedropper = !g.eyedropper;
                            }
                            cx.notify();
                        }),
                    )),
            );
            for id in ["wb.temp", "wb.tint", "color.vibrance", "color.saturation"] {
                body.push(render_slider_row(cx, id));
            }
            let mut mixer_body = Vec::new();
            for (band, key) in MIXER_BAND_KEYS.iter().enumerate() {
                mixer_body.push(mixer_band_header(band));
                for kind in ["hue", "sat", "lum"] {
                    mixer_body.push(render_slider_row(cx, mixer_control_id(key, kind)));
                }
            }
            body.push(sub_section(cx, g, "color-mixer", "Color Mixer", mixer_body));
            let mut grading_body = vec![render_wheels(cx)];
            for id in [
                "grading.shadows.lum",
                "grading.midtones.lum",
                "grading.highlights.lum",
                "grading.global.hue",
                "grading.global.sat",
                "grading.global.lum",
                "grading.blending",
                "grading.balance",
            ] {
                grading_body.push(render_slider_row(cx, id));
            }
            body.push(sub_section(
                cx,
                g,
                "color-grading",
                "Color Grading",
                grading_body,
            ));
            body
        },
    ));

    // Effects
    scroll = scroll.child(render_section(
        cx,
        weak,
        g,
        "effects",
        "Effects",
        EFFECTS_CONTROLS
            .iter()
            .chain(VIGNETTE_CONTROLS)
            .chain(GRAIN_CONTROLS)
            .map(|c| c.id)
            .collect(),
        || {
            let mut body = Vec::new();
            for c in EFFECTS_CONTROLS {
                body.push(render_slider_row(cx, c.id));
            }
            let mut vig = Vec::new();
            let style = g
                .settings
                .get("vignette")
                .and_then(|v| v.get("style"))
                .and_then(|s| s.as_str())
                .unwrap_or("highlightPriority")
                .to_string();
            let mut dd = Dropdown().id("grade-vignette-style").on_change(cx.listener(
                |this, e: &ChangeEvent, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        let before = g.settings.clone();
                        if let Some(obj) = g.settings.as_object_mut() {
                            let v = obj
                                .entry("vignette".to_string())
                                .or_insert_with(|| serde_json::json!({}));
                            if let Some(vo) = v.as_object_mut() {
                                vo.insert("style".to_string(), serde_json::json!(e.value));
                            }
                        }
                        if g.settings != before {
                            g.undo.push(before);
                            g.redo.clear();
                            g.last_preset = None;
                            g.persist();
                            g.request_preview();
                        }
                    }
                    cx.notify();
                },
            ));
            for (value, label) in [
                ("highlightPriority", "Highlight Priority"),
                ("colorPriority", "Color Priority"),
                ("paintOverlay", "Paint Overlay"),
            ] {
                dd = dd.child(option().value(value).selected(style == value).child(label));
            }
            vig.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        span()
                            .text_xs()
                            .text_color(theme::TEXT_MUTED)
                            .child("Style"),
                    )
                    .child(dd),
            );
            for c in VIGNETTE_CONTROLS {
                vig.push(render_slider_row(cx, c.id));
            }
            body.push(sub_section(cx, g, "vignette", "Vignette", vig));
            let mut grain = Vec::new();
            for c in GRAIN_CONTROLS {
                grain.push(render_slider_row(cx, c.id));
            }
            grain.push(
                div()
                    .text_xs()
                    .text_color(theme::TEXT_MUTED)
                    .child("Grain seed is set per frame by the engine (frame number)."),
            );
            body.push(sub_section(cx, g, "grain", "Grain", grain));
            body
        },
    ));

    // Tone Curve
    scroll = scroll.child(render_section(
        cx,
        weak,
        g,
        "curve",
        "Tone Curve",
        CURVE_PARAM_CONTROLS.iter().map(|c| c.id).collect(),
        || {
            let param = CURVE_PARAM_CONTROLS
                .iter()
                .map(|c| render_slider_row(cx, c.id))
                .collect();
            let point = vec![
                render_curve_widget(g, cx),
                div()
                    .flex()
                    .flex_row()
                    .gap(px(4.0))
                    .child(
                        Button()
                            .id("grade-curve-reset-all")
                            .child("Reset All Curves")
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                if let Some(g) = this.state.grade.as_mut() {
                                    g.reset_all_curves();
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        span()
                            .text_xs()
                            .text_color(theme::TEXT_MUTED)
                            .child("Click adds a point · drag moves · double-click deletes"),
                    ),
            ];
            vec![
                sub_section(cx, g, "parametric-curve", "Parametric Curve", param),
                sub_section(cx, g, "point-curve", "Point Curve", point),
            ]
        },
    ));

    // Detail
    scroll = scroll.child(render_section(
        cx,
        weak,
        g,
        "detail",
        "Detail",
        DETAIL_SHARPEN_CONTROLS
            .iter()
            .chain(DETAIL_NR_CONTROLS)
            .map(|c| c.id)
            .collect(),
        || {
            let sharp = DETAIL_SHARPEN_CONTROLS
                .iter()
                .map(|c| render_slider_row(cx, c.id))
                .collect();
            let nr = DETAIL_NR_CONTROLS
                .iter()
                .map(|c| render_slider_row(cx, c.id))
                .collect();
            vec![
                sub_section(cx, g, "sharpen", "Sharpen", sharp),
                sub_section(cx, g, "noise-reduction", "Noise Reduction", nr),
            ]
        },
    ));

    // B&W
    scroll = scroll.child(render_section(
        cx,
        weak,
        g,
        "bw",
        "B&W",
        MIXER_BAND_KEYS
            .iter()
            .map(|k| {
                // All BW mix ids are static upstream ids; resolved through a table.
                bw_control_id(k)
            })
            .collect(),
        || {
            let mut body = vec![div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(
                    span()
                        .text_xs()
                        .text_color(theme::TEXT_SECONDARY)
                        .child("Treatment"),
                )
                .child(toggle_button(
                    cx,
                    "grade-bw-toggle",
                    "Black & White",
                    g.is_bw(),
                    |s| {
                        if let Some(g) = s.grade.as_mut() {
                            g.toggle_treatment();
                        }
                    },
                ))];
            body.push(sub_title("B&W Mixer"));
            for band in MIXER_BAND_KEYS {
                body.push(render_slider_row(cx, bw_control_id(band)));
            }
            body.push(div().text_xs().text_color(theme::TEXT_MUTED).child(
                "Vibrance and Saturation can change the strength of the B&W mix (see Color).",
            ));
            body
        },
    ));

    panel.child(scroll)
}

/// Collapsible heavy sub-section inside an Edit section. Collapsed by default.
fn sub_section(
    cx: &Context<AppView>,
    g: &GradeSession,
    key: &'static str,
    title: &'static str,
    body: Vec<blenderui::element::Div>,
) -> blenderui::element::Div {
    let full_key = format!("sub:{key}");
    let open = g.open_sections.contains(&full_key);
    let toggle_key = full_key.clone();
    let mut sec = div().flex().flex_col().gap(px(3.0)).child(
        div()
            .id(format!("grade-sub-{key}"))
            .w_full()
            .px(px(5.0))
            .py(px(3.0))
            .bg(theme::BG_AREA)
            .border_1()
            .border_color(theme::BORDER)
            .rounded_xs()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .cursor_pointer()
            .child(
                span()
                    .text_xs()
                    .text_color(theme::TEXT_MUTED)
                    .child(if open { "v" } else { ">" }),
            )
            .child(
                span()
                    .text_xs()
                    .font_semibold()
                    .text_color(theme::TEXT_SECONDARY)
                    .child(title),
            )
            .on_click(cx.listener(move |this, _e, _w, cx| {
                if let Some(g) = this.state.grade.as_mut() {
                    if !g.open_sections.remove(&toggle_key) {
                        g.open_sections.insert(toggle_key.clone());
                    }
                }
                cx.notify();
            })),
    );
    if open {
        let mut inner = div().flex().flex_col().gap(px(3.0));
        for b in body {
            inner = inner.child(b);
        }
        sec = sec.child(inner);
    }
    sec
}

fn sub_title(name: &str) -> blenderui::element::Div {
    div()
        .pt(px(2.0))
        .text_xs()
        .font_semibold()
        .text_color(theme::TEXT_SECONDARY)
        .child(name.to_string())
}

fn bw_control_id(band: &str) -> &'static str {
    match band {
        "red" => "bw.red",
        "orange" => "bw.orange",
        "yellow" => "bw.yellow",
        "green" => "bw.green",
        "aqua" => "bw.aqua",
        "blue" => "bw.blue",
        "purple" => "bw.purple",
        "magenta" => "bw.magenta",
        _ => "bw.red",
    }
}

fn render_section(
    cx: &Context<AppView>,
    _weak: blenderui::window::WeakEntity<AppView>,
    g: &GradeSession,
    key: &'static str,
    title: &'static str,
    reset_ids: Vec<&'static str>,
    build_body: impl FnOnce() -> Vec<blenderui::element::Div>,
) -> blenderui::element::Div {
    let open = g.open_sections.contains(key);
    let enabled = g.section_enabled(key);
    let mut sec = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(section_header(cx, key, title, open, enabled));
    if open {
        let mut body = div().flex().flex_col().gap(px(3.0)).child(
            div().flex().flex_row().justify_end().child(
                Button()
                    .id(format!("grade-section-reset-{key}"))
                    .child("Reset Section")
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        if let Some(g) = this.state.grade.as_mut() {
                            g.section_reset(&reset_ids);
                        }
                        cx.notify();
                    })),
            ),
        );
        for b in build_body() {
            body = body.child(b);
        }
        sec = sec.child(body);
    }
    sec
}

fn render_slider_row(cx: &Context<AppView>, id: &'static str) -> blenderui::element::Div {
    let sp = display_spec(id);
    let value = RENDER_STATE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|g| read_control(&g.settings, id))
            .unwrap_or(sp.default)
    });
    slider_row_inner(cx, id, sp, value)
}

// `render_slider_row` needs the live value; the view code passes values through
// a small thread-local snapshot set for the duration of the render.
thread_local! {
    static RENDER_STATE: std::cell::RefCell<Option<GradeSession>> = const { std::cell::RefCell::new(None) };
}

type BoundsMap = Arc<Mutex<std::collections::HashMap<String, Bounds<f32>>>>;

fn shared_bounds() -> Option<BoundsMap> {
    RENDER_STATE.with(|cell| cell.borrow().as_ref().map(|g| Arc::clone(&g.bounds)))
}

fn record_bounds(map: &Option<BoundsMap>, id: &str, b: Bounds<f32>) {
    if let Some(m) = map {
        if let Ok(mut m) = m.lock() {
            m.insert(id.to_string(), b);
        }
    }
}

fn slider_row_inner(
    cx: &Context<AppView>,
    id: &'static str,
    sp: ControlSpec,
    value: f64,
) -> blenderui::element::Div {
    let slider_id = format!("grade-slider-{id}");
    let value_id = format!("grade-value-{id}");
    let title = control_title(id);
    let paint_sp = sp;
    let paint_value = value;
    let map_s = shared_bounds();
    let id_s = slider_id.clone();
    let canvas_el = canvas(move |b, p| {
        record_bounds(&map_s, &id_s, b);
        draw_slider_track(b, p, paint_value, &paint_sp)
    })
    .id(slider_id.clone())
    .flex_1()
    .min_w(px(40.0))
    .h(px(18.0))
    .on_mouse_down(
        MouseButton::Left,
        cx.listener(move |this, e: &MouseDownEvent, _window, cx| {
            let Some(g) = this.state.grade.as_mut() else {
                return;
            };
            let sid = format!("grade-slider-{id}");
            let Some(b) = g.cached_bounds(&sid) else {
                return;
            };
            if e.click_count >= 2 {
                g.double_click_control(id);
                cx.notify();
                return;
            }
            let local_x = e.position.x.0 - b.origin.x;
            let ratio = (local_x / b.size.width.max(1.0)).clamp(0.0, 1.0) as f64;
            let sp = display_spec(id);
            let v = sp.value_at(ratio);
            g.begin_slider(id);
            if let Some(i) = g.interaction.as_mut() {
                i.last_x = local_x;
                i.track_width = b.size.width.max(1.0);
            }
            g.live_control(id, v);
            cx.notify();
        }),
    );
    let canvas_el = attach_grade_tooltip(canvas_el, slider_id.clone(), title.clone());
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .attr("title", title.clone())
        .child(
            span()
                .w(px(106.0))
                .text_xs()
                .text_color(theme::TEXT_SECONDARY)
                .truncate()
                .child(sp.label)
                .attr("title", title.clone())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, _w, cx| {
                        if e.click_count >= 2 {
                            if let Some(g) = this.state.grade.as_mut() {
                                g.double_click_control(id);
                            }
                            cx.notify();
                        }
                    }),
                ),
        )
        .child(canvas_el)
        .child(
            NumberField()
                .id(value_id)
                .w(px(50.0))
                .value(fmt_value(value, sp.decimals))
                .on_change(cx.listener(move |this, e: &ChangeEvent, _w, cx| {
                    let text = e.value.trim().replacen(',', ".", 1);
                    if let Ok(v) = text.parse::<f64>() {
                        if let Some(g) = this.state.grade.as_mut() {
                            g.set_control(id, v);
                        }
                        cx.notify();
                    }
                })),
        )
}

fn draw_slider_track(
    b: Bounds<f32>,
    p: &mut blenderui::paint::Painter,
    value: f64,
    sp: &ControlSpec,
) {
    let y = b.origin.y + b.size.height * 0.5;
    let x0 = b.origin.x + 3.0;
    let x1 = b.origin.x + b.size.width - 3.0;
    let w = (x1 - x0).max(1.0);
    p.quad(
        Bounds {
            origin: point(x0 - 2.0, y - 4.0),
            size: size(w + 4.0, 8.0),
        },
        3.0,
        theme::BG_INPUT,
        theme::BORDER,
        1.0,
    );
    let pos_at = |v: f64| sp.position(v) as f32;
    let xv = x0 + pos_at(value) * w;
    let zero = if sp.min < 0.0 && sp.max > 0.0 {
        x0 + pos_at(0.0) * w
    } else {
        x0
    };
    let (xa, xb) = if xv >= zero { (zero, xv) } else { (xv, zero) };
    if xb - xa > 0.5 {
        let color = match &sp.track {
            Track::Temp => rgba(0.35, 0.55, 0.95, 1.0),
            Track::Tint => rgba(0.35, 0.8, 0.4, 1.0),
            Track::Hue { band } => c(BAND_COLORS[(*band as usize).min(7)]),
            Track::Sat { band } => c(BAND_COLORS[(*band as usize).min(7)]),
            Track::Lum { band } => c(BAND_COLORS[(*band as usize).min(7)]),
            Track::Gradient { from, to } => {
                let a = u32::from_str_radix(from.trim_start_matches('#'), 16).unwrap_or(0x4772b3);
                let bb = u32::from_str_radix(to.trim_start_matches('#'), 16).unwrap_or(0x4772b3);
                // Pick the nearer end colour.
                if (pos_at(value) - pos_at(sp.min)).abs() < (pos_at(sp.max) - pos_at(value)).abs() {
                    c(a)
                } else {
                    c(bb)
                }
            }
            _ => theme::ACCENT_BLUE_LIGHT,
        };
        p.quad(
            Bounds {
                origin: point(xa, y - 2.5),
                size: size(xb - xa, 5.0),
            },
            2.0,
            color,
            Rgba::TRANSPARENT,
            0.0,
        );
    }
    // Dashed zero marker for centered tracks.
    if sp.min < 0.0 && sp.max > 0.0 && (zero - x0).abs() > 0.5 && (x1 - zero).abs() > 0.5 {
        p.line(&[(zero, y - 5.0), (zero, y + 5.0)], theme::TEXT_DIM, 1.0);
    }
    p.oval(
        Bounds {
            origin: point(xv - 4.0, y - 4.0),
            size: size(8.0, 8.0),
        },
        theme::TEXT_PRIMARY,
        theme::BG_INPUT,
        1.0,
    );
}

fn render_histogram(g: &GradeSession) -> blenderui::element::Div {
    let hist = g.histogram.clone();
    let el = canvas(move |b, p| {
        let bg = Bounds {
            origin: b.origin,
            size: b.size,
        };
        p.fill(bg, theme::BG_INPUT);
        p.quad(bg, 0.0, Rgba::TRANSPARENT, theme::BORDER, 1.0);
        let Some(h) = hist.as_ref() else {
            p.text(
                b.origin.x + 8.0,
                b.origin.y + 8.0,
                "Histogram",
                11.0,
                theme::TEXT_MUTED,
            );
            return;
        };
        let pad = 4.0;
        let w = (b.size.width - pad * 2.0).max(1.0);
        let hgt = (b.size.height - pad * 2.0).max(1.0);
        let max =
            h.r.iter()
                .chain(h.g.iter())
                .chain(h.b.iter())
                .copied()
                .max()
                .unwrap_or(1)
                .max(1) as f32;
        for i in 1..4 {
            let y = b.origin.y + pad + hgt * i as f32 / 4.0;
            p.line(
                &[(b.origin.x + pad, y), (b.origin.x + pad + w, y)],
                rgba(1.0, 1.0, 1.0, 0.06),
                1.0,
            );
        }
        for (bins, color) in [
            (&h.r, rgba(0.95, 0.25, 0.25, 0.85)),
            (&h.g, rgba(0.25, 0.9, 0.35, 0.85)),
            (&h.b, rgba(0.3, 0.55, 1.0, 0.85)),
        ] {
            let mut pts = Vec::with_capacity(256);
            for (i, v) in bins.iter().enumerate() {
                let x = b.origin.x + pad + (i as f32 / 255.0) * w;
                let y = b.origin.y + pad + hgt - ((*v as f32 / max).sqrt() * hgt);
                pts.push((x, y));
            }
            p.line(&pts, color, 1.2);
        }
        p.text(
            b.origin.x + 6.0,
            b.origin.y + 4.0,
            "HISTOGRAM",
            9.0,
            theme::TEXT_MUTED,
        );
    })
    .id("grade-histogram")
    .w_full()
    .h_full();
    div().w_full().h_full().flex().flex_col().child(el)
}

fn mixer_band_header(band: usize) -> blenderui::element::Div {
    let key = MIXER_BAND_KEYS[band];
    div()
        .id(format!("grade-mixer-{key}"))
        .pt(px(3.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(5.0))
        .child(
            div()
                .w(px(10.0))
                .h(px(10.0))
                .rounded_xs()
                .bg(c(BAND_COLORS[band])),
        )
        .child(
            span()
                .text_xs()
                .font_semibold()
                .text_color(theme::TEXT_SECONDARY)
                .child(MIXER_BANDS[band]),
        )
}

fn mixer_control_id(band: &str, kind: &str) -> &'static str {
    match (band, kind) {
        ("red", "hue") => "mixer.red.hue",
        ("red", "sat") => "mixer.red.sat",
        ("red", "lum") => "mixer.red.lum",
        ("orange", "hue") => "mixer.orange.hue",
        ("orange", "sat") => "mixer.orange.sat",
        ("orange", "lum") => "mixer.orange.lum",
        ("yellow", "hue") => "mixer.yellow.hue",
        ("yellow", "sat") => "mixer.yellow.sat",
        ("yellow", "lum") => "mixer.yellow.lum",
        ("green", "hue") => "mixer.green.hue",
        ("green", "sat") => "mixer.green.sat",
        ("green", "lum") => "mixer.green.lum",
        ("aqua", "hue") => "mixer.aqua.hue",
        ("aqua", "sat") => "mixer.aqua.sat",
        ("aqua", "lum") => "mixer.aqua.lum",
        ("blue", "hue") => "mixer.blue.hue",
        ("blue", "sat") => "mixer.blue.sat",
        ("blue", "lum") => "mixer.blue.lum",
        ("purple", "hue") => "mixer.purple.hue",
        ("purple", "sat") => "mixer.purple.sat",
        ("purple", "lum") => "mixer.purple.lum",
        ("magenta", "hue") => "mixer.magenta.hue",
        ("magenta", "sat") => "mixer.magenta.sat",
        ("magenta", "lum") => "mixer.magenta.lum",
        _ => "mixer.red.hue",
    }
}

fn render_wheels(cx: &Context<AppView>) -> blenderui::element::Div {
    let mut row = div().flex().flex_row().gap(px(4.0)).w_full();
    for which in 0..3 {
        let (label, prefix) = (GRADING_WHEELS[which].0, GRADING_WHEELS[which].1);
        let wheel_id = format!("grade-wheel-{which}");
        let eye_id = format!("grade-wheel-eye-{which}");
        let wheel_hue = read_grading_value(&format!("{prefix}.hue"));
        let wheel_sat = read_grading_value(&format!("{prefix}.sat"));
        let map_w = shared_bounds();
        let id_w = wheel_id.clone();
        let wheel_el = canvas(move |b, p| {
            record_bounds(&map_w, &id_w, b);
            draw_wheel(b, p, which, wheel_hue, wheel_sat)
        })
        .id(wheel_id)
        .w_full()
        .h(px(76.0))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, e: &MouseDownEvent, _window, cx| {
                let Some(g) = this.state.grade.as_mut() else {
                    return;
                };
                let Some(b) = g.cached_bounds(&format!("grade-wheel-{which}")) else {
                    return;
                };
                if e.click_count >= 2 {
                    g.reset_wheel(which);
                    cx.notify();
                    return;
                }
                let cx0 = b.origin.x + b.size.width * 0.5;
                let cy0 = b.origin.y + b.size.height * 0.5;
                let radius = (b.size.width.min(b.size.height) * 0.5 - 4.0).max(1.0);
                let dx = e.position.x.0 - cx0;
                let dy = e.position.y.0 - cy0;
                let sat = ((dx * dx + dy * dy).sqrt() / radius * 100.0).clamp(0.0, 100.0) as f64;
                let hue = (-(dy as f64)).atan2(dx as f64).to_degrees();
                g.begin_wheel(which);
                if let Some(i) = g.interaction.as_mut() {
                    i.last_x = e.position.x.0;
                    i.last_y = e.position.y.0;
                    i.track_width = radius;
                }
                g.live_wheel(which, hue, sat);
                cx.notify();
            }),
        );
        let eye_on = state_wheel_eye(cx, which);
        row = row.child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(2.0))
                        .child(
                            span()
                                .text_xs()
                                .text_color(theme::TEXT_SECONDARY)
                                .child(label),
                        )
                        .child(
                            Button()
                                .id(eye_id)
                                .child(if eye_on { "eye" } else { "off" })
                                .on_click(cx.listener(move |this, _e, _w, cx| {
                                    if let Some(g) = this.state.grade.as_mut() {
                                        g.wheel_eye[which] = !g.wheel_eye[which];
                                        g.request_preview();
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .child(wheel_el)
                .child(
                    span()
                        .text_xs()
                        .text_color(theme::TEXT_MUTED)
                        .child(format!(
                            "h {:.0} s {:.0}",
                            read_grading(cx, &format!("{prefix}.hue")),
                            read_grading(cx, &format!("{prefix}.sat"))
                        )),
                ),
        );
    }
    row
}

fn read_grading_value(id: &str) -> f64 {
    RENDER_STATE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|g| read_control(&g.settings, id))
            .unwrap_or(0.0)
    })
}

fn read_grading(cx: &Context<AppView>, id: &str) -> f64 {
    let _ = cx;
    read_grading_value(id)
}

fn state_wheel_eye(cx: &Context<AppView>, which: usize) -> bool {
    let _ = cx;
    RENDER_STATE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|g| g.wheel_eye[which])
            .unwrap_or(true)
    })
}

fn render_curve_widget(g: &GradeSession, cx: &Context<AppView>) -> blenderui::element::Div {
    let active = g.active_curve;
    let mut tabs = div().flex().flex_row().gap(px(3.0));
    for (ch, label) in [(0usize, "RGB"), (1, "R"), (2, "G"), (3, "B")] {
        let active_tab = ch == active;
        tabs = tabs.child(
            Button()
                .id(format!("grade-curve-channel-{ch}"))
                .child(format!("{}{}", label, if active_tab { " *" } else { "" }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, _w, cx| {
                        if let Some(g) = this.state.grade.as_mut() {
                            g.active_curve = ch;
                            if e.click_count >= 2 {
                                g.reset_curve_channel(ch);
                            }
                        }
                        cx.notify();
                    }),
                )
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    if let Some(g) = this.state.grade.as_mut() {
                        g.active_curve = ch;
                    }
                    cx.notify();
                })),
        );
    }
    let points = g.curve_points(active);
    let point_count = points.len();
    let curve_points_paint = points.clone();
    let selected_paint = g.selected_curve_point.filter(|i| *i < point_count);
    let active_paint = active;
    let map_c = shared_bounds();
    let canvas_el = canvas(move |b, p| {
        record_bounds(&map_c, "grade-curve", b);
        draw_curve(b, p, active_paint, &curve_points_paint, selected_paint)
    })
    .id("grade-curve")
    .w_full()
    .h(px(168.0))
    .bg(theme::BG_INPUT)
    .border_1()
    .border_color(theme::BORDER)
    .on_mouse_down(
        MouseButton::Right,
        cx.listener(move |this, _e: &MouseDownEvent, _w, cx| {
            if let Some(g) = this.state.grade.as_mut() {
                g.reset_curve_channel(active);
            }
            cx.notify();
        }),
    )
    .on_mouse_down(
        MouseButton::Left,
        cx.listener(move |this, e: &MouseDownEvent, _window, cx| {
            let Some(g) = this.state.grade.as_mut() else {
                return;
            };
            let Some(b) = g.cached_bounds("grade-curve") else {
                return;
            };
            let pad = 8.0;
            let x = (e.position.x.0 - b.origin.x - pad) / (b.size.width - pad * 2.0).max(1.0);
            let y =
                1.0 - (e.position.y.0 - b.origin.y - pad) / (b.size.height - pad * 2.0).max(1.0);
            let u = x.clamp(0.0, 1.0) as f64;
            let v = y.clamp(0.0, 1.0) as f64;
            let channel = g.active_curve;
            let pts = g.curve_points(channel);
            // Hit test in pixels.
            let w = (b.size.width - pad * 2.0).max(1.0);
            let h = (b.size.height - pad * 2.0).max(1.0);
            let hit = pts.iter().position(|(px_, py_)| {
                let sx = b.origin.x + pad + *px_ as f32 * w;
                let sy = b.origin.y + pad + (1.0 - *py_) as f32 * h;
                let dx = e.position.x.0 - sx;
                let dy = e.position.y.0 - sy;
                dx * dx + dy * dy <= 9.0 * 9.0
            });
            if e.click_count >= 2 {
                if let Some(idx) = hit {
                    g.delete_curve_point(channel, idx);
                    cx.notify();
                }
                return;
            }
            if let Some(idx) = hit {
                g.selected_curve_point = Some(idx);
                let mut i = crate::grade::Interaction::new(
                    DragKind::CurvePoint {
                        channel,
                        point: idx,
                    },
                    g.settings.clone(),
                );
                i.last_x = e.position.x.0;
                i.last_y = e.position.y.0;
                g.interaction = Some(i);
                cx.notify();
            } else if pts.len() >= 2 {
                g.add_curve_point(channel, u, v);
                cx.notify();
            }
        }),
    );
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            tabs.child(
                span()
                    .text_xs()
                    .text_color(theme::TEXT_MUTED)
                    .child(format!("{} point curve(s)", points.len())),
            ),
        )
        .child(canvas_el)
}

fn draw_curve(
    b: Bounds<f32>,
    p: &mut blenderui::paint::Painter,
    active: usize,
    pts_in: &[(f64, f64)],
    selected: Option<usize>,
) {
    let pts: Vec<(f64, f64)> = if pts_in.is_empty() {
        vec![(0.0, 0.0), (1.0, 1.0)]
    } else {
        pts_in.to_vec()
    };
    let pts = pts.as_slice();
    p.fill(b, theme::BG_INPUT);
    let pad = 8.0;
    let w = (b.size.width - pad * 2.0).max(1.0);
    let h = (b.size.height - pad * 2.0).max(1.0);
    let x0 = b.origin.x + pad;
    let y0 = b.origin.y + pad;
    for i in 0..=4 {
        let gx = x0 + w * i as f32 / 4.0;
        let gy = y0 + h * i as f32 / 4.0;
        p.line(&[(gx, y0), (gx, y0 + h)], rgba(1.0, 1.0, 1.0, 0.07), 1.0);
        p.line(&[(x0, gy), (x0 + w, gy)], rgba(1.0, 1.0, 1.0, 0.07), 1.0);
    }
    p.line(
        &[(x0, y0 + h), (x0 + w, y0)],
        rgba(1.0, 1.0, 1.0, 0.16),
        1.0,
    );
    let color = match active {
        1 => rgba(0.95, 0.3, 0.3, 1.0),
        2 => rgba(0.3, 0.9, 0.4, 1.0),
        3 => rgba(0.35, 0.55, 1.0, 1.0),
        _ => theme::TEXT_PRIMARY,
    };
    let mut line = Vec::with_capacity(pts.len() * 8 + 2);
    for (u, v) in pts {
        let sx = x0 + *u as f32 * w;
        let sy = y0 + (1.0 - *v) as f32 * h;
        line.push((sx, sy));
    }
    if line.len() >= 2 {
        // Dense linear sampling keeps the curve readable at any point count.
        let mut dense = Vec::with_capacity(128);
        for i in 0..=100 {
            let u = i as f64 / 100.0;
            let v = interp_points(pts, u);
            dense.push((x0 + u as f32 * w, y0 + (1.0 - v) as f32 * h));
        }
        p.line(&dense, color, 2.0);
    }
    for (i, (u, v)) in pts.iter().enumerate() {
        let sx = x0 + *u as f32 * w;
        let sy = y0 + (1.0 - *v) as f32 * h;
        let r = if selected == Some(i) { 5.0 } else { 4.0 };
        p.oval(
            Bounds {
                origin: point(sx - r, sy - r),
                size: size(r * 2.0, r * 2.0),
            },
            if selected == Some(i) {
                theme::ACCENT_BLUE_LIGHT
            } else {
                theme::TEXT_PRIMARY
            },
            theme::BG_INPUT,
            1.0,
        );
    }
    p.text(
        b.origin.x + 5.0,
        b.origin.y + 3.0,
        match active {
            1 => "RED",
            2 => "GREEN",
            3 => "BLUE",
            _ => "RGB",
        },
        9.0,
        theme::TEXT_MUTED,
    );
}

fn interp_points(pts: &[(f64, f64)], u: f64) -> f64 {
    if pts.is_empty() {
        return u;
    }
    if u <= pts[0].0 {
        return pts[0].1;
    }
    for w in pts.windows(2) {
        let (x0, y0) = w[0];
        let (x1, y1) = w[1];
        if u >= x0 && u <= x1 {
            if (x1 - x0).abs() < 1e-9 {
                return y1;
            }
            let t = (u - x0) / (x1 - x0);
            return y0 + (y1 - y0) * t;
        }
    }
    pts.last().map(|p| p.1).unwrap_or(u)
}

fn draw_wheel(
    b: Bounds<f32>,
    p: &mut blenderui::paint::Painter,
    _which: usize,
    hue: f64,
    sat: f64,
) {
    let radius = (b.size.width.min(b.size.height) * 0.5 - 2.0).max(4.0);
    let center_x = b.origin.x + b.size.width * 0.5;
    let center_y = b.origin.y + b.size.height * 0.5;
    let disk = Bounds {
        origin: point(center_x - radius, center_y - radius),
        size: size(radius * 2.0, radius * 2.0),
    };
    p.oval(disk, theme::BG_INPUT, theme::BORDER, 1.0);
    for i in 0..60 {
        let start = i as f32 * 6.0;
        p.arc(disk, start, 6.2, hue_color(start + 3.0));
    }
    // Fade the centre toward neutral grey.
    p.oval(
        Bounds {
            origin: point(center_x - radius * 0.5, center_y - radius * 0.5),
            size: size(radius, radius),
        },
        rgba(0.3, 0.3, 0.3, 0.35),
        Rgba::TRANSPARENT,
        0.0,
    );
    p.oval(disk, Rgba::TRANSPARENT, theme::BORDER_LIGHT, 1.0);
    let angle = hue.to_radians() as f32;
    let dist = radius * (sat.clamp(0.0, 100.0) as f32 / 100.0) * 0.92;
    let mx = center_x + angle.cos() * dist;
    let my = center_y - angle.sin() * dist;
    p.oval(
        Bounds {
            origin: point(mx - 4.0, my - 4.0),
            size: size(8.0, 8.0),
        },
        theme::TEXT_PRIMARY,
        theme::BG_INPUT,
        1.0,
    );
}

fn handle_pointer_move(
    g: &mut GradeSession,
    _window: &Window,
    pos_x: f32,
    pos_y: f32,
    mods: Modifiers,
) -> bool {
    let Some(inter) = g.interaction.as_ref() else {
        return false;
    };
    let kind = inter.kind.clone();
    let last_x = inter.last_x;
    let last_y = inter.last_y;
    let track_width = inter.track_width;
    let mut new_last: Option<(f32, f32)> = None;
    let mut changed = false;
    match kind {
        DragKind::Slider(id) => {
            if let Some(b) = g.cached_bounds(&format!("grade-slider-{id}")) {
                let x = pos_x - b.origin.x;
                let sp = display_spec(&id);
                let value = if mods.shift {
                    let delta = (x - last_x) / track_width.max(1.0);
                    let cur = read_control(&g.settings, &id);
                    snap_value(&sp, cur + delta as f64 * (sp.max - sp.min) * 0.1)
                } else {
                    let ratio = (x / b.size.width.max(1.0)).clamp(0.0, 1.0) as f64;
                    sp.value_at(ratio)
                };
                changed = g.live_control(&id, value);
                new_last = Some((x, last_y));
            }
        }
        DragKind::Wheel(which) => {
            if let Some(b) = g.cached_bounds(&format!("grade-wheel-{which}")) {
                let cx0 = b.origin.x + b.size.width * 0.5;
                let cy0 = b.origin.y + b.size.height * 0.5;
                let radius = (b.size.width.min(b.size.height) * 0.5 - 4.0).max(1.0);
                let dx = pos_x - cx0;
                let dy = pos_y - cy0;
                let sat = ((dx * dx + dy * dy).sqrt() / radius * 100.0).clamp(0.0, 100.0) as f64;
                let hue = (-(dy as f64)).atan2(dx as f64).to_degrees();
                changed = g.live_wheel(which, hue, sat);
            }
        }
        DragKind::CurvePoint { channel, point } => {
            if let Some(b) = g.cached_bounds("grade-curve") {
                let pad = 8.0;
                let w = (b.size.width - pad * 2.0).max(1.0);
                let h = (b.size.height - pad * 2.0).max(1.0);
                let u = ((pos_x - b.origin.x - pad) / w).clamp(0.0, 1.0) as f64;
                let v = (1.0 - (pos_y - b.origin.y - pad) / h).clamp(0.0, 1.0) as f64;
                changed = g.drag_curve_point(channel, point, u, v);
            }
        }
        DragKind::Pan {
            start_x,
            start_y,
            origin_x,
            origin_y,
        } => {
            g.pan_x = origin_x + (pos_x - start_x);
            g.pan_y = origin_y + (pos_y - start_y);
            new_last = Some((pos_x, pos_y));
            changed = true;
        }
        DragKind::PresetAmount => {}
    }
    if let Some((lx, ly)) = new_last {
        if let Some(i) = g.interaction.as_mut() {
            i.last_x = lx;
            i.last_y = ly;
        }
    }
    changed
}

// Helpers kept out of the hot path: read the snapshot at render start.
fn hydrate_control_helpers(g: &GradeSession) {
    RENDER_STATE.with(|cell| {
        *cell.borrow_mut() = Some(g.clone());
    });
}

#[allow(dead_code)]
fn clear_control_helpers() {
    RENDER_STATE.with(|cell| {
        *cell.borrow_mut() = None;
    });
}
