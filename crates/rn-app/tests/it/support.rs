// Shared helpers for the rn-app integration test binary.
// SPDX-License-Identifier: GPL-3.0-or-later
//
// All tests in this crate run in one process, so `RN_BLENDER_BIN` - which is
// process-wide - is shared between them. Every test that sets it takes the
// same lock, and the guard restores the previous value even on panic.

use std::sync::{Mutex, MutexGuard, OnceLock};

pub fn env_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

/// Tests that draw through BUI (`Application::headless`, `capture_view`, the
/// screenshot audit) take this lock. BUI keeps process-wide drawing state, and
/// two headless applications drawing at once crashed the test binary on
/// Windows with STATUS_ACCESS_VIOLATION.
pub fn lock_gui() -> MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn lock_env() -> MutexGuard<'static, ()> {
    env_lock()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Sets `RN_BLENDER_BIN` for as long as the guard lives.
pub struct BlenderBinGuard {
    _lock: MutexGuard<'static, ()>,
    previous: Option<String>,
}

impl BlenderBinGuard {
    pub fn set(path: impl AsRef<std::ffi::OsStr>) -> Self {
        let lock = lock_env();
        let previous = std::env::var("RN_BLENDER_BIN").ok();
        std::env::set_var("RN_BLENDER_BIN", path);
        Self {
            _lock: lock,
            previous,
        }
    }
}

impl Drop for BlenderBinGuard {
    fn drop(&mut self) {
        match self.previous.take() {
            Some(value) => std::env::set_var("RN_BLENDER_BIN", value),
            None => std::env::remove_var("RN_BLENDER_BIN"),
        }
    }
}
