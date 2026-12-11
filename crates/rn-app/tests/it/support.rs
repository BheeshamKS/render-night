// Shared helpers for the rn-app integration test binaries. Each binary uses
// only some of them, so unused helpers are expected in any single binary.
#![allow(dead_code)]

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
