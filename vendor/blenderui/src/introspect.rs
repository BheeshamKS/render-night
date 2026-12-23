// Render Night local patch: layout introspection + widget layering fixes.
// Original crate: blenderui 0.5.1 (GPL-3.0-or-later), see ../../PATCH.md.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Public read-only view of a laid-out frame, used by Render Night's layout
//! lint, and the widget placement pass that hides form controls covered by
//! later paint layers (modals, toasts) or cut by a scroll container's clip.

use std::collections::HashMap;

use crate::geometry::Bounds;
use crate::layout::{Content, Frame, Key, StyleStore};
use crate::paint::content_box;
use crate::style::WhiteSpace;
use taffy::style::Overflow;
use crate::text::{self, TextCache};
use crate::widgets::WKind;

/// One laid-out node. All geometry is in logical pixels.
#[derive(Clone, Debug)]
pub struct LayoutNode {
    pub index: usize,
    pub parent: Option<usize>,
    pub id: Option<String>,
    pub tag: String,
    pub bounds: [f32; 4],
    pub clip: Option<[f32; 4]>,
    pub visible: bool,
    pub z_index: Option<i32>,
    pub paint_order: usize,
    /// element, text, word, widget, folded, anon, break, replaced
    pub kind: &'static str,
    pub widget_kind: Option<&'static str>,
    pub text: Option<String>,
    pub interactive: bool,
    pub disabled: bool,
    pub font_size: f32,
    pub line_height: f32,
    pub ellipsis: bool,
    pub nowrap: bool,
    pub text_width: Option<f32>,
    pub text_height: Option<f32>,
    pub content_width: f32,
    pub content_height: f32,
    pub has_background: bool,
    pub clips_children: bool,
    pub position_absolute: bool,
}

fn r4(b: Bounds<f32>) -> [f32; 4] {
    [b.origin.x, b.origin.y, b.size.width, b.size.height]
}

fn is_ancestor(frame: &Frame, a: usize, mut b: usize) -> bool {
    loop {
        if b == a {
            return true;
        }
        match frame.nodes[b].parent {
            Some(p) => b = p,
            None => return false,
        }
    }
}

fn kind_name(k: &WKind) -> &'static str {
    match k {
        WKind::Button => "button",
        WKind::Text { .. } => "text",
        WKind::Number => "number",
        WKind::Slider => "slider",
        WKind::Checkbox => "checkbox",
        WKind::Radio => "radio",
        WKind::Color => "swatch",
        WKind::Select => "dropdown",
        WKind::TextArea => "textarea",
        WKind::Progress => "progress",
        WKind::Meter => "meter",
    }
}

/// Widget placement map for `Widgets::place`: a control is hidden when a
/// later paint layer covers it, or when an ancestor clip cuts it off.
pub(crate) fn widget_placements(
    frame: &Frame,
    styles: &StyleStore,
) -> HashMap<Key, (Bounds<f32>, Option<Bounds<f32>>, bool)> {
    let mut order: Vec<usize> = (0..frame.nodes.len()).collect();
    order.sort_by_key(|&i| frame.z_of(i, styles));
    let mut paint_pos = vec![0usize; frame.nodes.len()];
    for (p, &i) in order.iter().enumerate() {
        paint_pos[i] = p;
    }

    let mut at = HashMap::new();
    for (i, n) in frame.nodes.iter().enumerate() {
        if !matches!(n.content, Content::Widget(_)) {
            continue;
        }
        let st = &styles[n.style];
        let b = n.bounds;
        let mut shown =
            n.visible && st.visible && n.opacity > 0.0 && st.display != crate::style::DisplayKind::None;
        if shown {
            if let Some(c) = n.clip {
                let inter = c.intersect(&b);
                if inter.size.width <= 0.0
                    || inter.size.height <= 0.0
                    || (inter != b
                        && (inter.size.width < b.size.width - 0.5
                            || inter.size.height < b.size.height - 0.5))
                {
                    shown = false;
                }
            }
        }
        if shown {
            let zi = frame.z_of(i, styles);
            for &j in &order {
                if j == i || j >= frame.nodes.len() {
                    continue;
                }
                let nj = &frame.nodes[j];
                if !nj.visible {
                    continue;
                }
                let sj = &styles[nj.style];
                if !sj.visible
                    || sj.opacity <= 0.0
                    || sj.display == crate::style::DisplayKind::None
                {
                    continue;
                }
                // ancestors are painted below their children
                if is_ancestor(frame, j, i) {
                    continue;
                }
                let zj = frame.z_of(j, styles);
                let above = zj > zi || (zj == zi && paint_pos[j] > paint_pos[i]);
                if !above {
                    continue;
                }
                let inter = nj.bounds.intersect(&b);
                if inter.size.width <= 0.5 || inter.size.height <= 0.5 {
                    continue;
                }
                let has_bg = sj.background.a > 0.0 || sj.gradient.is_some();
                let is_widget = matches!(nj.content, Content::Widget(_));
                if has_bg || is_widget {
                    shown = false;
                    break;
                }
            }
        }
        at.insert(n.key, (b, n.clip, shown));
    }
    at
}

/// Snapshot the current frame for external layout checks.
pub(crate) fn snapshot(frame: &Frame, styles: &StyleStore, tc: &mut TextCache) -> Vec<LayoutNode> {
    let mut order: Vec<usize> = (0..frame.nodes.len()).collect();
    order.sort_by_key(|&i| frame.z_of(i, styles));
    let mut paint_pos = vec![0usize; frame.nodes.len()];
    for (p, &i) in order.iter().enumerate() {
        paint_pos[i] = p;
    }

    // Kit widgets hidden by the placement pass (covered by a later paint
    // layer or cut by a clip) are not painted, so the lint must not see them
    // as visible controls either.
    let placements = widget_placements(frame, styles);
    let mut out = Vec::with_capacity(frame.nodes.len());
    for (i, n) in frame.nodes.iter().enumerate() {
        let st = &styles[n.style];
        let el = frame.el(i);
        let mut kind = "element";
        let mut text: Option<String> = None;
        let mut widget_kind = None;
        let mut disabled = false;
        let mut interactive = el
            .and_then(|e| e.listeners.as_ref())
            .is_some_and(|l| !l.click.is_empty() || !l.mouse_down.is_empty());
        match &n.content {
            Content::Element => {
                if let Some(k) = n.fold {
                    text = Some(frame.text(k).to_string());
                    if text.as_deref() == Some("") {
                        text = None;
                    }
                }
            }
            Content::Anon => kind = "anon",
            Content::LineBreak => kind = "break",
            Content::Text(t) => {
                kind = "text";
                if !n.folded {
                    text = Some(t.clone());
                }
            }
            Content::Word { .. } => {
                kind = "word";
                text = Some(frame.text(i).to_string());
            }
            Content::Widget(spec) => {
                kind = "widget";
                widget_kind = Some(kind_name(&spec.kind));
                text = Some(spec.label.clone()).filter(|s| !s.is_empty());
                disabled = spec.disabled;
                interactive =
                    !spec.disabled && !matches!(spec.kind, WKind::Progress | WKind::Meter);
            }
            Content::Replaced(_) => kind = "replaced",
        }
        if n.folded {
            kind = "folded";
            text = None;
            interactive = false;
        }
        let cb = content_box(st, n.bounds);
        let flags = text::flags(st);
        let nowrap = matches!(st.white_space, WhiteSpace::NoWrap | WhiteSpace::Pre);
        let line = st.line_px();
        let (text_width, text_height) = match &text {
            Some(t) if !t.is_empty() => {
                let w = tc.width(t, st.font_size, flags).ceil();
                let h = if nowrap || kind == "word" {
                    line
                } else {
                    let lines =
                        tc.wrap(t, st.font_size, flags, cb.size.width + 0.5, text::break_mode(st));
                    line * lines.len().max(1) as f32
                };
                (Some(w), Some(h))
            }
            _ => (None, None),
        };
        let ov = st.layout.overflow;
        out.push(LayoutNode {
            index: i,
            parent: n.parent,
            id: el.and_then(|e| e.id.as_ref()).map(|s| s.to_string()),
            tag: el.map(|e| e.tag.to_string()).unwrap_or_default(),
            bounds: r4(n.bounds),
            clip: n.clip.map(r4),
            visible: n.visible
                && st.visible
                && n.opacity > 0.0
                && st.display != crate::style::DisplayKind::None
                && match n.content {
                    Content::Widget(_) => placements
                        .get(&n.key)
                        .map(|p| p.2)
                        .unwrap_or(true),
                    _ => true,
                },
            z_index: st.z_index,
            paint_order: paint_pos[i],
            kind,
            widget_kind,
            text,
            interactive,
            disabled,
            font_size: st.font_size,
            line_height: line,
            ellipsis: st.ellipsis,
            nowrap,
            text_width,
            text_height,
            content_width: cb.size.width,
            content_height: cb.size.height,
            has_background: st.background.a > 0.0 || st.gradient.is_some(),
            clips_children: ov.x != Overflow::Visible || ov.y != Overflow::Visible,
            position_absolute: matches!(
                st.layout.position,
                taffy::style::Position::Absolute | taffy::style::Position::Fixed
            ),
        });
    }
    out
}
