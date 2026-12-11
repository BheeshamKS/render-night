// Render Night - GUI integration test binary.
// Every integration test file is a module here, so the whole crate links one
// executable instead of nine. Keeps disk use and link time down.
// SPDX-License-Identifier: GPL-3.0-or-later

mod support;

mod r2_verification_test;
mod r3_verification_test;
mod r4_sequence_player_test;
mod runtime_ui_interaction_test;
mod stage_c_file_selection_test;
mod stage_d_inspect_pipeline_test;
mod stage_e_preflight_test;
mod stage_f_render_verification_test;
mod stage_g_anti_stuck_test;
