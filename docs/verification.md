# Verification Registry

> **Evidence rule (enforced by `tools/check-docs.sh` in CI):** nothing is done without proof.
> **VERIFIED** requires a link to a committed artifact (screenshot, log, test log under `docs/evidence/`)
> or a public GitHub Actions run URL that contains the evidence. **LOCAL-ONLY** means observed on a
> developer machine on the stated date with the stated command, but not reproducible from the repo.
> **UNVERIFIED** means the claim exists but has no acceptable proof. Absolute host paths are forbidden.

Last honesty reset: 2026-11-27 (Phase H, Step 1). Every claim that was previously marked VERIFIED
using a developer-host log or an absolute developer-host path has been downgraded.

---

## 0. Gate summary

| Gate | Status | Evidence |
| --- | --- | --- |
| Phase F3 full CI (fmt, clippy, tests, CLI e2e, GUI e2e, packages, Arch container, Windows nextest) | VERIFIED | [CI run 49001482218](https://github.com/BheeshamKS/render-night/actions/runs/49001482218) — 19/19 jobs success |
| fmt, clippy `-D warnings`, workspace tests, release build, `--smoke-test` on Linux + Windows | VERIFIED | [CI run 45247578588](https://github.com/BheeshamKS/render-night/actions/runs/45247578588) |
| CI builds the `.deb` and AppImage from the commit under test | VERIFIED | [CI run 46063992630](https://github.com/BheeshamKS/render-night/actions/runs/46063992630) `Package Linux` job |
| Package filename version == binary version == commit SHA | VERIFIED | [CI run 46063992630](https://github.com/BheeshamKS/render-night/actions/runs/46063992630) — `verify-packages: version=0.1.0-alpha.7 sha=2c3ca60 … OK`, artifact 15229309765 |
| `.deb`/AppImage install and run in clean Ubuntu 22.04 / 24.04 containers | VERIFIED | [CI run 46069712350](https://github.com/BheeshamKS/render-night/actions/runs/46069712350) — all six legs; committed logs in [docs/evidence](docs/evidence/22.04-deb-minimal/install.log) |
| Real-OS-input e2e against the packaged artifacts | UNVERIFIED | Stage H automation harness not implemented |
| Arch package builds with `makepkg` and installs in a clean Arch container | VERIFIED | [CI run 49001482218](https://github.com/BheeshamKS/render-night/actions/runs/49001482218) — `Arch Package (makepkg, native)` and `Clean Container (Arch · installed package)` |
| Installed Arch package passes `render-night --doctor` and the GUI e2e | VERIFIED | [CI run 49001482218](https://github.com/BheeshamKS/render-night/actions/runs/49001482218) — container installs the built package and runs the GUI e2e |
| Draft release `v0.1.0-alpha.7` | UNVERIFIED | no tag, no release |

---

## 1. Build and test gates

| Item | Status | Evidence |
| --- | --- | --- |
| `cargo fmt --check` passes | VERIFIED | [CI run 45247578588](https://github.com/BheeshamKS/render-night/actions/runs/45247578588) |
| `cargo clippy --all-targets -- -D warnings` passes | VERIFIED | [CI run 45247578588](https://github.com/BheeshamKS/render-night/actions/runs/45247578588) |
| Workspace tests pass on ubuntu-latest and windows-latest | VERIFIED | [CI run 45247578588](https://github.com/BheeshamKS/render-night/actions/runs/45247578588) |
| Release binaries build and `--smoke-test` exits 0 in CI | VERIFIED | [CI run 45247578588](https://github.com/BheeshamKS/render-night/actions/runs/45247578588) |
| Real-Blender workflow passes | VERIFIED | [E2E Real Blender run 45247578475](https://github.com/BheeshamKS/render-night/actions/runs/45247578475) |

## 2. Version and provenance

| Item | Status | Evidence |
| --- | --- | --- |
| Workspace version is `0.1.0-alpha.7` | VERIFIED | [Cargo.toml](Cargo.toml) |
| Git SHA is embedded at build time | VERIFIED | [crates/rn-core/build.rs](crates/rn-core/build.rs) |
| `render-night --version` prints version + SHA | LOCAL-ONLY — 2026-11-23, dev host; `cargo run -p rn-cli -- --version` |  |
| `render-night-gui --version` prints version + SHA | LOCAL-ONLY — 2026-11-23, dev host; `cargo run -p rn-app -- --version` |  |
| `.deb` control carries `Depends:`/`Recommends:` | VERIFIED | [packaging/build-deb.sh](packaging/build-deb.sh) |
| Built `.deb` passes the provenance assertion | VERIFIED | [CI run 46063992630](https://github.com/BheeshamKS/render-night/actions/runs/46063992630) |
| Built AppImage passes the provenance assertion | VERIFIED | [CI run 46063992630](https://github.com/BheeshamKS/render-night/actions/runs/46063992630) |
| Window title is set to "Render Night" in source | VERIFIED | [crates/rn-app/src/main.rs](crates/rn-app/src/main.rs) |
| Packaged window actually shows "Render Night" | UNVERIFIED | needs packaged-artifact e2e |

## 3. Packaged artifacts (the user-visible failures)

| Item | Status | Evidence |
| --- | --- | --- |
| `.deb` installs on a clean Ubuntu 22.04 with `apt install ./x.deb` | VERIFIED | [install.log](docs/evidence/22.04-deb-minimal/install.log) — apt resolved `Depends`, 12 packages |
| `.deb` installs on a clean Ubuntu 24.04 | VERIFIED | [CI run 46069712350](https://github.com/BheeshamKS/render-night/actions/runs/46069712350) — 24.04 deb legs (minimal + full) |
| AppImage starts in a bare container with `--appimage-extract-and-run` | VERIFIED | [screenshot](docs/evidence/24.04-appimage-minimal/01-launch.png), [log](docs/evidence/24.04-appimage-minimal/window.txt) |
| Packaged window title is "Render Night" | VERIFIED | [window.txt](docs/evidence/22.04-deb-minimal/window.txt) |
| No large white/unpainted area at 1280x800, 1100x700 and 1280x800 after a resize | VERIFIED | [launch](docs/evidence/22.04-deb-minimal/01-launch.png), [resized](docs/evidence/22.04-deb-minimal/02-resized.png), [again](docs/evidence/22.04-deb-minimal/03-1280x800.png) |
| `render-night --doctor` runs inside the installed package | VERIFIED | [doctor.txt](docs/evidence/22.04-deb-minimal/doctor.txt) |
| `--doctor` names the audio backend and the session (X11 / Wayland) | LOCAL-ONLY — 2026-12-11, CachyOS host; `render-night --doctor` |  |
| `pkg.tar.zst` filename version == binary version == commit SHA | VERIFIED | [CI run 49001482218](https://github.com/BheeshamKS/render-night/actions/runs/49001482218), `packaging/arch/verify-arch-package.sh` |
| Arch package installs with `sudo pacman -U` on a clean Arch container | UNVERIFIED | waits for the first CI run |
| The in-app file browser no longer exists (UI, state, renderer, tests) | VERIFIED | [stage_c_file_selection_test.rs](../crates/rn-app/tests/stage_c_file_selection_test.rs) `test_no_in_app_file_browser_exists`, CI `cargo test` |
| Add `.blend` produces a row in a packaged build | UNVERIFIED | needs the Stage H automation harness |
| Native folder picker sets the job output folder | VERIFIED | [stage_c_file_selection_test.rs](../crates/rn-app/tests/stage_c_file_selection_test.rs) `test_output_folder_picker_sets_the_job_folder` |
| No native dialog backend shows the distro install command, and opens no browser | VERIFIED | [stage_c_file_selection_test.rs](../crates/rn-app/tests/stage_c_file_selection_test.rs) `test_output_folder_picker_without_backend_shows_install_hint` |
| Native folder picker exercised on a real desktop | UNVERIFIED | needs the GUI e2e on the packaged build |

## 4. Real Blender

The real-hardware evidence so far comes from one machine: **CachyOS, an NVIDIA
Quadro M5000M and Blender 5.3.0**. Anything seen only there stays LOCAL-ONLY
until it is reproduced in CI or recorded with evidence in the repository.

| Item | Status | Evidence |
| --- | --- | --- |
| 10-frame EEVEE render on 32×32 `eevee-basic` produced valid PNGs | LOCAL-ONLY — 2026-11-23, CachyOS, Flatpak Blender 5.3.0; `cargo test -p rn-cli --test real_blender_e2e_test -- --nocapture` |  |
| GPU telemetry reported a real device (Quadro M5000M) | LOCAL-ONLY — 2026-11-23, CachyOS, Quadro M5000M |  |
| GUI device badge shows the real GPU (Quadro M5000M) | UNVERIFIED | steps in [manual verification](manual-verification-2026-12-11.md) |
| A Cycles render started from the GUI completes | UNVERIFIED | steps in [manual verification](manual-verification-2026-12-11.md) |
| The completion sound plays through PipeWire | UNVERIFIED | steps in [manual verification](manual-verification-2026-12-11.md) |
| Real-Blender CI exercises the packaged `.deb` with Cycles-CPU fixtures | UNVERIFIED | not implemented |
| Blender 5.3.0 rejects an unexpanded `{scene}`/`{camera}` output path (root cause) | VERIFIED | [blender5-brace-error.log](evidence/f3/blender5-brace-error.log), root cause in [f3-repro.md](f3-repro.md) |
| EEVEE, 3 frames, default `{scene}_{camera}_####.png` renders on Blender 5.3.0 | LOCAL-ONLY — 2026-12-12, CachyOS, Blender 5.3.0; CLI queue run | [eevee-default-pattern.log](evidence/f3/eevee-default-pattern.log) |
| Cycles, 3 frames, default pattern renders on Blender 5.3.0 (Quadro M5000M, CUDA) | LOCAL-ONLY — 2026-12-12, CachyOS, Blender 5.3.0 | [cycles-default-pattern.log](evidence/f3/cycles-default-pattern.log), [cycles-runner-log.txt](evidence/f3/cycles-runner-log.txt), [frame](evidence/f3/cycles-frame-0001.png) |
| Unknown output token blocks pre-flight and Blender never starts | LOCAL-ONLY — 2026-12-12, CachyOS; CLI queue run | [unknown-token-preflight.log](evidence/f3/unknown-token-preflight.log) |
| Output tokens expand identically under Blender 3.6 / 4.2 / 5.x rules | VERIFIED | [output_template.rs](../crates/rn-core/src/ranges/output_template.rs) unit tests, CI `cargo test` |
| A frame error (exit 0, no file) is not labelled "crashed" and is not retried | VERIFIED | [supervisor_integration.rs](../crates/rn-core/tests/supervisor_integration.rs) `test_supervisor_frame_error_is_not_a_crash` |
| Blender installs are deduped by canonical path | VERIFIED | [discovery.rs](../crates/rn-core/src/blender/discovery.rs) `canonical_identity`, unit tests |
| EEVEE render verified in CI on a GPU | UNVERIFIED | deliberately out of scope for headless CI; needs `tools/manual-verify.sh` output |

## 5. UI, queue and pre-flight behaviour (automated suites)

These are covered by tests that ran in the CI run above. They prove the logic, not the packaged binary.

| Item | Status | Evidence |
| --- | --- | --- |
| Full-height paint, no white background (headless render) | VERIFIED | [runtime_ui_interaction_test.rs](crates/rn-app/tests/runtime_ui_interaction_test.rs) via run 45247578588 |
| All toolbar/nav/dock buttons dispatch | VERIFIED | [runtime_ui_interaction_test.rs](crates/rn-app/tests/runtime_ui_interaction_test.rs) via run 45247578588 |
| File picker chain: native dialog only (portal/GTK → zenity → kdialog) | VERIFIED | [stage_c_file_selection_test.rs](../crates/rn-app/tests/stage_c_file_selection_test.rs) via CI `cargo test` |
| Instant row insertion and Basic-mode fallback | VERIFIED | [stage_d_inspect_pipeline_test.rs](crates/rn-app/tests/stage_d_inspect_pipeline_test.rs) via run 45247578588 |
| Never-block pre-flight, warnings drawer, Dismiss/Run anyway/Edit wiring | VERIFIED | [stage_e_preflight_test.rs](crates/rn-app/tests/stage_e_preflight_test.rs) via run 45247578588 |
| Render completion, sound fallback, crash recovery disarm | VERIFIED | [stage_f_render_verification_test.rs](crates/rn-app/tests/stage_f_render_verification_test.rs) via run 45247578588 |
| Panic hook, UI watchdog, `--doctor` report | VERIFIED | [stage_g_anti_stuck_test.rs](crates/rn-app/tests/stage_g_anti_stuck_test.rs) via run 45247578588 |
| Sequence player scrub benchmarks | LOCAL-ONLY — 2026-11-23, dev host; `cargo test -p rn-app --test r4_sequence_player_test -- --nocapture` |  |
| History records every finished job (including failed) newest first | VERIFIED | [history_persistence_test.rs](../crates/rn-app/tests/history_persistence_test.rs) `a_finished_job_reaches_the_history_view` |
| History survives a restart and Clear empties the store | VERIFIED | [history_persistence_test.rs](../crates/rn-app/tests/history_persistence_test.rs) |
| A job with 0 frames produced shows `Failed (no frames produced)` | VERIFIED | [history_persistence_test.rs](../crates/rn-app/tests/history_persistence_test.rs) `a_job_that_produced_nothing_is_marked_failed_not_done` |
| Tools tab ships only tools with a working handler | VERIFIED | [tools_tab_test.rs](../crates/rn-app/tests/tools_tab_test.rs) |
| Menus, dropdowns and tooltips are never clipped at the window edges | UNVERIFIED | Stage 4 (clipping audit) not done; no screenshots |
| 48-feature parity matrix | UNVERIFIED | `docs/rust/parity.md` is a checklist, not evidence |
| Quick Grade Edit panel real-input e2e (90 checks: presets, curve, wheels, effects, detail, B&W, copy/paste, undo/redo, A/B, sidecar, restart) | VERIFIED | [G2 UI evidence](evidence/grade-g2/ui.md), [e2e log](evidence/grade-g2/ui-e2e.log) |
| Quick Grade visual baselines and verify at 1100x700, 1280x800, 1920x1080 (Tools, Edit, Copy Settings) | VERIFIED | [verify log](evidence/grade-g2/visual-verify.log), [G2 UI evidence](evidence/grade-g2/ui.md), `tests/visual/baseline/` |
| G2 gates: `cargo fmt --check`, clippy `-D warnings`, `cargo test --workspace`, `tools/check-docs.sh`, disk guard | VERIFIED | [G2 gates](evidence/grade-g2/checks-ui.txt), [workspace tests](evidence/grade-g2/workspace-tests.log) |
| Quick Grade live desktop folder/preset picker clicks | UNVERIFIED | headless e2e uses native-picker test seams |
| Quick Grade GPU preview in the GUI | UNVERIFIED | headless preview ran on CPU; GPU covered by `rn-grade` tests |

## 6. Corrections made in this reset

- `docs/g-repro.md` claimed a 17-row PASS matrix for `.deb`/AppImage on Ubuntu 22.04/24.04. No container
  scripts existed and no CI job produced those results, so the matrix was removed and replaced with the
  root-cause analysis (code-inspection findings) plus an explicit "not yet reproduced in a clean container".
- Twelve absolute `file://` evidence links pointing at one developer machine were replaced with
  relative links or downgraded to LOCAL-ONLY.
- The previous "Section 6: Packaging & Draft Release Verification" table (version `0.1.0-alpha.1`,
  SHA256 sums) was removed: the repository has no artifact or log for it, and the public releases API
  lists no `v0.1.0-alpha.1` release. It is not reproducible from this repo.
- Host-specific doctor output (audio device present, Quadro M5000M, a developer disk's free space) was
  removed; those facts belong to one machine, not the product.

## 7. Promotion procedure

1. Produce evidence in CI (packaging job, container e2e, or an attached artifact).
2. Save screenshots/logs under `docs/evidence/<stage>/` and link them relatively, or link the run URL.
3. Change the row to VERIFIED and run `tools/check-docs.sh` locally before pushing.
