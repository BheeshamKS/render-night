// Render Night - Icon tooltips
// SPDX-License-Identifier: GPL-3.0-or-later
//
// BUI 0.5.1 has no tooltip widget, and its `.title()` attribute sets the
// window title instead of showing a tooltip. So tooltips are drawn in the
// app's own overlay layer: a hover listener records the target and start
// time, the window requests animation frames until the delay elapses, and
// the overlay places the tip next to the control inside the window bounds.

use std::time::{Duration, Instant};

use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::{WeakEntity, Window};
use blenderui::{ParentElement, Styled};

use super::theme;
use super::AppView;
use crate::state::{AppState, HoveredTooltip};

/// Hover time before a tooltip appears.
pub const TOOLTIP_DELAY_MS: u64 = 450;
/// How long a tooltip stays after it appears, even if the pointer does not move.
pub const TOOLTIP_VISIBLE_MS: u64 = 5000;
const MARGIN: f32 = 4.0;
const GAP: f32 = 6.0;
const CHAR_W: f32 = 6.4;
const PAD_W: f32 = 16.0;
const TIP_H: f32 = 22.0;
const MAX_TIP_W: f32 = 320.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TipRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// True while a hovered tooltip exists and has not timed out yet. The view
/// asks for another frame until the delay is over and until the timeout hits.
pub fn tooltip_animation_pending(state: &AppState) -> bool {
    state
        .hovered_tooltip
        .as_ref()
        .is_some_and(|h| !tooltip_expired_at(h, Instant::now()))
}

/// True once a hovered tooltip has been shown for `TOOLTIP_VISIBLE_MS`.
pub fn tooltip_expired_at(hover: &HoveredTooltip, now: Instant) -> bool {
    now.saturating_duration_since(hover.hover_started)
        >= Duration::from_millis(TOOLTIP_DELAY_MS + TOOLTIP_VISIBLE_MS)
}

/// Drop a timed-out tooltip. Returns true when the state changed.
pub fn prune_tooltip(state: &mut AppState) -> bool {
    let expired = state
        .hovered_tooltip
        .as_ref()
        .is_some_and(|h| tooltip_expired_at(h, Instant::now()));
    if expired {
        state.hovered_tooltip = None;
    }
    expired
}

/// Estimated tooltip size in logical pixels for a one-line label.
pub fn tooltip_size(text: &str) -> (f32, f32) {
    let chars = text.chars().count() as f32;
    let width = (chars * CHAR_W + PAD_W).clamp(32.0, MAX_TIP_W);
    (width, TIP_H)
}

fn clamp(value: f32, lo: f32, hi: f32) -> f32 {
    if hi < lo {
        lo
    } else {
        value.clamp(lo, hi)
    }
}

fn fits(r: TipRect, vw: f32, vh: f32) -> bool {
    r.x >= MARGIN - 0.01
        && r.y >= MARGIN - 0.01
        && r.x + r.w <= vw - MARGIN + 0.01
        && r.y + r.h <= vh - MARGIN + 0.01
}

fn overlaps(a: TipRect, b: TipRect) -> bool {
    !(a.x + a.w <= b.x + 0.01
        || b.x + b.w <= a.x + 0.01
        || a.y + a.h <= b.y + 0.01
        || b.y + b.h <= a.y + 0.01)
}

/// Place a tooltip next to `target` without leaving the window and without
/// covering `target`. Tries below, above, right, then left.
pub fn place_tooltip(target: TipRect, tw: f32, th: f32, vw: f32, vh: f32) -> (f32, f32) {
    let centered_x = clamp(target.x + (target.w - tw) / 2.0, MARGIN, vw - MARGIN - tw);
    let centered_y = clamp(target.y + (target.h - th) / 2.0, MARGIN, vh - MARGIN - th);
    let candidates = [
        TipRect {
            x: centered_x,
            y: target.y + target.h + GAP,
            w: tw,
            h: th,
        },
        TipRect {
            x: centered_x,
            y: target.y - GAP - th,
            w: tw,
            h: th,
        },
        TipRect {
            x: target.x + target.w + GAP,
            y: centered_y,
            w: tw,
            h: th,
        },
        TipRect {
            x: target.x - GAP - tw,
            y: centered_y,
            w: tw,
            h: th,
        },
    ];
    for c in candidates {
        if fits(c, vw, vh) && !overlaps(c, target) {
            return (c.x, c.y);
        }
    }
    // No side has room (tiny window or huge control): keep it inside anyway.
    let below = candidates[0];
    (
        clamp(below.x, MARGIN, vw - MARGIN - tw),
        clamp(below.y, MARGIN, vh - MARGIN - th),
    )
}

/// Wrap an element that already has `.id(target_id)` with hover listeners
/// that show `text` in the tooltip layer.
pub fn attach_tooltip(
    el: blenderui::element::Div,
    weak: WeakEntity<AppView>,
    target_id: impl Into<String>,
    text: impl Into<String>,
) -> blenderui::element::Div {
    let target_id: String = target_id.into();
    let enter_id = target_id.clone();
    let leave_id = target_id;
    let text: String = text.into();
    el.on_hover(move |hovered, _window, app| {
        if *hovered {
            let id = enter_id.clone();
            let text = text.clone();
            weak.update(app, |this, cx| {
                let already = this
                    .state
                    .hovered_tooltip
                    .as_ref()
                    .is_some_and(|h| h.target_id == id && h.text == text);
                if !already {
                    this.state.hovered_tooltip = Some(HoveredTooltip {
                        target_id: id,
                        text,
                        hover_started: Instant::now(),
                        target_seen: false,
                    });
                    cx.notify();
                }
            });
        } else {
            let id = leave_id.clone();
            weak.update(app, |this, cx| {
                if this
                    .state
                    .hovered_tooltip
                    .as_ref()
                    .is_some_and(|h| h.target_id == id)
                {
                    this.state.hovered_tooltip = None;
                    cx.notify();
                }
            });
        }
        app.notify_all();
    })
}

/// The tooltip overlay layer. Lives on top of popups and modals (z 60) and
/// stays inside the window bounds, clipped by the root body.
pub fn render_tooltip(state: &AppState, window: &Window) -> blenderui::element::Div {
    let Some(ref hover) = state.hovered_tooltip else {
        return div();
    };
    let elapsed = hover.hover_started.elapsed();
    if elapsed < Duration::from_millis(TOOLTIP_DELAY_MS)
        || elapsed >= Duration::from_millis(TOOLTIP_DELAY_MS + TOOLTIP_VISIBLE_MS)
    {
        return div();
    }
    let Some(b) = window.bounds_of(&hover.target_id) else {
        return div();
    };
    let target = TipRect {
        x: b.origin.x,
        y: b.origin.y,
        w: b.size.width,
        h: b.size.height,
    };
    let vp = window.viewport_size();
    let (vw, vh) = (vp.width.0, vp.height.0);
    let (tw, th) = tooltip_size(&hover.text);
    let (x, y) = place_tooltip(target, tw, th, vw, vh);
    div()
        .id("tooltip-overlay")
        .styled()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(tw))
        .h(px(th))
        .z_index(60)
        .pointer_events_none()
        .bg(theme::BG_HEADER)
        .border_1()
        .border_color(theme::BORDER_LIGHT)
        .rounded_sm()
        .px(px(8.0))
        .py(px(3.0))
        .text_xs()
        .text_color(theme::TEXT_PRIMARY)
        .child(hover.text.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control(x: f32, y: f32, w: f32, h: f32) -> TipRect {
        TipRect { x, y, w, h }
    }

    #[test]
    fn tooltip_prefers_below_and_centers() {
        let target = control(100.0, 100.0, 28.0, 28.0);
        let (tw, th) = tooltip_size("Remove job");
        let (x, y) = place_tooltip(target, tw, th, 1280.0, 800.0);
        assert!(y >= target.y + target.h);
        assert!(x >= 4.0 && x + tw <= 1276.0);
        assert!(!overlaps(control(x, y, tw, th), target));
    }

    #[test]
    fn tooltip_flips_above_near_bottom_edge() {
        let target = control(600.0, 760.0, 28.0, 28.0);
        let (tw, th) = tooltip_size("Keyboard shortcuts (?)");
        let (x, y) = place_tooltip(target, tw, th, 1280.0, 800.0);
        assert!(x >= 4.0 && x + tw <= 1276.0);
        assert!(y >= 4.0 && y + th <= 796.0);
        assert!(y + th <= target.y + 0.01, "should sit above the control");
    }

    #[test]
    fn tooltip_stays_inside_at_right_edge() {
        let target = control(1240.0, 40.0, 28.0, 28.0);
        let (tw, th) = tooltip_size("Keyboard shortcuts (?)");
        let (x, y) = place_tooltip(target, tw, th, 1280.0, 800.0);
        assert!(x >= 4.0 && x + tw <= 1276.0, "x={x} tw={tw}");
        assert!(y >= 4.0 && y + th <= 796.0);
        assert!(!overlaps(control(x, y, tw, th), target));
    }

    #[test]
    fn tooltip_moves_beside_control_when_above_and_below_are_blocked() {
        let target = control(100.0, 10.0, 100.0, 780.0);
        let tw = 80.0;
        let th = 22.0;
        let (x, y) = place_tooltip(target, tw, th, 1280.0, 800.0);
        assert!(x >= 4.0 && x + tw <= 1276.0);
        assert!(y >= 4.0 && y + th <= 796.0);
        assert!(!overlaps(control(x, y, tw, th), target));
    }

    #[test]
    fn tooltip_expires_after_visible_window() {
        let start = Instant::now();
        let hover = HoveredTooltip {
            target_id: "btn-overflow-menu".to_string(),
            text: "Overflow menu".to_string(),
            hover_started: start,
            target_seen: true,
        };
        let delay = Duration::from_millis(TOOLTIP_DELAY_MS);
        let visible = Duration::from_millis(TOOLTIP_VISIBLE_MS);
        assert!(!tooltip_expired_at(&hover, start + delay));
        assert!(!tooltip_expired_at(
            &hover,
            start + delay + visible - Duration::from_millis(1)
        ));
        assert!(tooltip_expired_at(&hover, start + delay + visible));
    }

    #[test]
    fn tooltip_size_is_clamped() {
        let (w, h) = tooltip_size("");
        assert!(w >= 32.0 && h == 22.0);
        let (w2, _) = tooltip_size(&"x".repeat(200));
        assert_eq!(w2, 320.0);
    }
}
