// Render Night - Quiet-mode guards (test display isolation)
// SPDX-License-Identifier: GPL-3.0-or-later

/// Returns true when `RN_TEST_MODE=1` is set.
pub fn test_mode_enabled() -> bool {
    matches!(std::env::var("RN_TEST_MODE").ok().as_deref(), Some("1"))
}

/// Pure check used by the guard and its tests.
///
/// In test mode (`RN_TEST_MODE=1`) the GUI may only start when `DISPLAY` is
/// exactly `RN_TEST_DISPLAY`, that display is in the private Xvfb range
/// `:99`-`:120`, and `WAYLAND_DISPLAY` is unset. This keeps every automated
/// run off the user's real session.
pub fn check_test_display(
    test_mode: bool,
    display: Option<&str>,
    test_display: Option<&str>,
    wayland_display: Option<&str>,
) -> Result<(), String> {
    if !test_mode {
        return Ok(());
    }
    if wayland_display.is_some() {
        return Err(
            "refusing to start: RN_TEST_MODE=1 requires WAYLAND_DISPLAY to be unset".to_string(),
        );
    }
    let display = display.unwrap_or("");
    let allowed = test_display.unwrap_or("");
    if allowed.is_empty() {
        return Err(
            "refusing to start: RN_TEST_MODE=1 requires RN_TEST_DISPLAY to be set".to_string(),
        );
    }
    if display != allowed {
        return Err(format!(
            "refusing to start: RN_TEST_MODE=1 requires DISPLAY ({display:?}) == RN_TEST_DISPLAY ({allowed:?})"
        ));
    }
    let number: Option<u32> = allowed
        .strip_prefix(':')
        .and_then(|s| s.split('.').next())
        .and_then(|s| s.parse().ok());
    match number {
        Some(n) if (99..=120).contains(&n) => Ok(()),
        _ => Err(format!(
            "refusing to start: RN_TEST_DISPLAY ({allowed:?}) must be in the private Xvfb range :99-:120"
        )),
    }
}

/// Enforce the test-display guard against the current process environment.
pub fn enforce_test_display_guard() -> Result<(), String> {
    check_test_display(
        test_mode_enabled(),
        std::env::var("DISPLAY").ok().as_deref(),
        std::env::var("RN_TEST_DISPLAY").ok().as_deref(),
        std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guard_is_noop_outside_test_mode() {
        assert!(check_test_display(false, Some(":0"), None, Some("wayland-0")).is_ok());
    }

    #[test]
    fn test_guard_accepts_private_display() {
        assert!(check_test_display(true, Some(":99"), Some(":99"), None).is_ok());
        assert!(check_test_display(true, Some(":120"), Some(":120"), None).is_ok());
    }

    #[test]
    fn test_guard_rejects_real_display() {
        let err = check_test_display(true, Some(":0"), Some(":99"), None).unwrap_err();
        assert!(err.contains("DISPLAY"), "{}", err);
        assert!(check_test_display(true, Some(":0"), Some(":0"), None).is_err());
        assert!(check_test_display(true, Some(":99"), None, None).is_err());
    }

    #[test]
    fn test_guard_rejects_wayland_and_public_displays() {
        assert!(check_test_display(true, Some(":99"), Some(":99"), Some("wayland-0")).is_err());
        assert!(check_test_display(true, Some(":50"), Some(":50"), None).is_err());
        assert!(check_test_display(true, Some(":121"), Some(":121"), None).is_err());
    }
}
