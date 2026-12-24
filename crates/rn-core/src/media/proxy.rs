// Render Night - proxy resolution rules shared by the viewer, grade preview
// and sequence player.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::config::ViewerProxy;

/// Interactive proxy max edge on the long side while playing or scrubbing.
pub const MAX_INTERACTIVE_EDGE: u32 = 1280;

/// Scale that fits `src_w` x `src_h` inside `max_w` x `max_h` (never upscales).
pub fn fit_scale(src_w: u32, src_h: u32, max_w: u32, max_h: u32) -> f32 {
    if src_w == 0 || src_h == 0 || max_w == 0 || max_h == 0 {
        return 1.0;
    }
    let sx = max_w as f32 / src_w as f32;
    let sy = max_h as f32 / src_h as f32;
    sx.min(sy).clamp(0.01, 1.0)
}

/// Target max edge (long side) for a decoded frame, or `None` for full source
/// resolution.
///
/// - `Auto`: interactive frames fit the viewport, capped at 1280 px; settled
///   frames fetch the full resolution.
/// - `Full`: full source resolution.
/// - `Half` / `Quarter`: source long edge x 0.5 / 0.25, capped at 1280 px while
///   interactive (a settled frame may be up to the source scale).
/// - `viewport_edge`: the viewport's long edge in physical pixels.
pub fn resolve_proxy_max_edge(
    mode: ViewerProxy,
    src_long_edge: u32,
    viewport_edge: u32,
    interactive: bool,
) -> Option<u32> {
    let src = src_long_edge.max(1);
    let cap_interactive = |e: u32| {
        if interactive {
            e.min(MAX_INTERACTIVE_EDGE)
        } else {
            e
        }
    };
    match mode {
        ViewerProxy::Full => None,
        ViewerProxy::Auto => {
            if interactive {
                Some(viewport_edge.clamp(320, MAX_INTERACTIVE_EDGE).min(src))
            } else {
                None
            }
        }
        ViewerProxy::Half => Some(cap_interactive(((src as f32) * 0.5).round() as u32).max(1)),
        ViewerProxy::Quarter => Some(cap_interactive(((src as f32) * 0.25).round() as u32).max(1)),
    }
}

/// Target max edge for a grading preview buffer (never above `max_buffer`).
/// Grading always works on a bounded proxy: `Full` and settled `Auto` use up
/// to 1280 px, interactive drags use `interactive_buffer` (e.g. 640 px).
pub fn resolve_preview_max_edge(
    mode: ViewerProxy,
    src_long_edge: u32,
    viewport_edge: u32,
    interactive: bool,
) -> u32 {
    let src = src_long_edge.max(1);
    match mode {
        ViewerProxy::Auto => {
            if interactive {
                viewport_edge.clamp(320, 640).min(src)
            } else {
                viewport_edge.clamp(640, MAX_INTERACTIVE_EDGE).min(src)
            }
        }
        ViewerProxy::Full => MAX_INTERACTIVE_EDGE.min(src),
        ViewerProxy::Half => (((src as f32) * 0.5).round() as u32)
            .min(if interactive {
                640
            } else {
                MAX_INTERACTIVE_EDGE
            })
            .max(1),
        ViewerProxy::Quarter => (((src as f32) * 0.25).round() as u32)
            .min(if interactive {
                640
            } else {
                MAX_INTERACTIVE_EDGE
            })
            .max(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_caps_interactive_at_1280_and_fetches_full_when_settled() {
        assert_eq!(
            resolve_proxy_max_edge(ViewerProxy::Auto, 3840, 2560, true),
            Some(1280)
        );
        assert_eq!(
            resolve_proxy_max_edge(ViewerProxy::Auto, 3840, 2560, false),
            None
        );
        assert_eq!(
            resolve_proxy_max_edge(ViewerProxy::Auto, 1920, 900, true),
            Some(900)
        );
        assert_eq!(
            resolve_proxy_max_edge(ViewerProxy::Auto, 640, 1280, true),
            Some(640)
        );
        assert_eq!(
            resolve_proxy_max_edge(ViewerProxy::Auto, 1920, 100, true),
            Some(320)
        );
    }

    #[test]
    fn half_and_quarter_scale_the_source_with_interactive_cap() {
        assert_eq!(
            resolve_proxy_max_edge(ViewerProxy::Half, 1920, 1280, true),
            Some(960)
        );
        assert_eq!(
            resolve_proxy_max_edge(ViewerProxy::Quarter, 1920, 1280, true),
            Some(480)
        );
        assert_eq!(
            resolve_proxy_max_edge(ViewerProxy::Half, 3840, 2560, true),
            Some(1280)
        );
        assert_eq!(
            resolve_proxy_max_edge(ViewerProxy::Half, 3840, 2560, false),
            Some(1920)
        );
        assert_eq!(
            resolve_proxy_max_edge(ViewerProxy::Quarter, 4096, 1280, false),
            Some(1024)
        );
        assert_eq!(
            resolve_proxy_max_edge(ViewerProxy::Full, 1920, 1280, true),
            None
        );
    }

    #[test]
    fn preview_buffer_stays_bounded() {
        let e = resolve_preview_max_edge(ViewerProxy::Auto, 3840, 2560, true);
        assert!(e <= 640);
        let e = resolve_preview_max_edge(ViewerProxy::Auto, 3840, 2560, false);
        assert!((640..=1280).contains(&e));
        assert_eq!(
            resolve_preview_max_edge(ViewerProxy::Full, 3840, 1280, false),
            1280
        );
        assert_eq!(
            resolve_preview_max_edge(ViewerProxy::Quarter, 4000, 1280, false),
            1000
        );
    }

    #[test]
    fn fit_scale_never_upscales() {
        assert_eq!(fit_scale(1920, 1080, 960, 540), 0.5);
        assert_eq!(fit_scale(640, 360, 1280, 720), 1.0);
        assert_eq!(fit_scale(0, 0, 10, 10), 1.0);
    }
}
