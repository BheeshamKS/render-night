// Render Night - Sound Module
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod sound_player;

pub use sound_player::{
    audio_device_open_attempts, audio_disabled_by_env, audio_disabled_value,
    synthesize_todung_samples, SoundPlayer, DURATION_SECS, SAMPLE_RATE, TARGET_DBFS,
};
