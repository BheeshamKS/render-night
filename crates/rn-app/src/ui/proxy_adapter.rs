// Render Night - thin adapter for the viewer proxy mode
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Agent 1 (rn/oh-perf) owns the decode/proxy pipeline and its public API.
// Until that lands, the viewer Proxy dropdown only persists the proxy mode
// and updates the active viewer session. When the perf API is present, wire
// the decode/scale request inside `apply_viewer_proxy` only.

use crate::state::AppState;
use rn_core::config::ViewerProxy;

/// Change the viewer proxy mode, persist it as the default and notify the
/// active viewer session (adapter point for the real proxy pipeline).
pub fn apply_viewer_proxy(state: &mut AppState, proxy: ViewerProxy) {
    state.ui_config.viewer_default_proxy = proxy;
    if let Some(g) = state.grade.as_mut() {
        g.proxy = proxy;
        g.request_preview();
    }
    state.save_ui_config();
}
