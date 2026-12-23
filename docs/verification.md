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
| Phase F3 full CI (fmt, clippy, tests, CLI e2e, GUI e2e, packages, Arch container, Windows nextest) | VERIFIED | [CI run 49001482218](https://github.com/BheeshamKS/render-night/actions/runs/49001482218) — 22/22 jobs success (head `060d54c`; commit `f3ea960` only changed this doc) |
| fmt, clippy `-D warnings`, workspace tests, release build, `--smoke-test` on Linux + Windows | VERIFIED | [CI run 45247578588](https://github.com/BheeshamKS/render-night/actions/runs/45247578588) |
| CI builds the `.deb` and AppImage from the commit under test | VERIFIED | [CI run 46063992630](https://github.com/BheeshamKS/render-night/actions/runs/46063992630) `Package Linux` job |
| Package filename version == binary version == commit SHA | VERIFIED | [CI run 46063992630](https://github.com/BheeshamKS/render-night/actions/runs/46063992630) — `verify-packages: version=0.1.0-alpha.7 sha=2c3ca60 … OK`, artifact 15229309765 |
| `.deb`/AppImage install and run in clean Ubuntu 22.04 / 24.04 containers | VERIFIED | [CI run 46069712350](https://github.com/BheeshamKS/render-night/actions/runs/46069712350) — all six legs; committed logs in [docs/evidence](docs/evidence/22.04-deb-minimal/install.log) |
| Real-OS-input e2e against the packaged artifacts | VERIFIED | [Stage H Arch report](evidence/stage-h-2026-12-22/report.json) — real `.pkg.tar.zst` from head `591db67`; 12 Stage H checks, 16 GUI checks, 250 valid PNG frames |
| Arch package builds with `makepkg` and installs in a clean Arch container | VERIFIED | [CI run 49001482218](https://github.com/BheeshamKS/render-night/actions/runs/49001482218) — `Arch Package (makepkg, native)` and `Clean Container (Arch · installed package)` |
| Installed Arch package passes `render-night --doctor` and the GUI e2e | VERIFIED | [CI run 49001482218](https://github.com/BheeshamKS/render-night/actions/runs/49001482218) — container installs the built package and runs the GUI e2e |
| Release tag `v0.1.0` | UNVERIFIED — pending push and the release workflow | [release notes](release-notes-0.1.0.md) |
| GitHub release `v0.1.0` (latest, not pre-release) | UNVERIFIED — pending release workflow and publication | [release notes](release-notes-0.1.0.md) |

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
| Workspace version is `0.1.0` | VERIFIED | [Cargo.toml](Cargo.toml) |
| Git SHA is embedded at build time | VERIFIED | [crates/rn-core/build.rs](crates/rn-core/build.rs) |
| `render-night --version` prints version + SHA | LOCAL-ONLY — 2026-11-23, dev host; `cargo run -p rn-cli -- --version` |  |
| `render-night-gui --version` prints version + SHA | LOCAL-ONLY — 2026-11-23, dev host; `cargo run -p rn-app -- --version` |  |
| `.deb` control carries `Depends:`/`Recommends:` | VERIFIED | [packaging/build-deb.sh](packaging/build-deb.sh) |
| Built `.deb` passes the provenance assertion | VERIFIED | [CI run 46063992630](https://github.com/BheeshamKS/render-night/actions/runs/46063992630) |
| Built AppImage passes the provenance assertion | VERIFIED | [CI run 46063992630](https://github.com/BheeshamKS/render-night/actions/runs/46063992630) |
| Window title is set to "Render Night" in source | VERIFIED | [crates/rn-app/src/main.rs](crates/rn-app/src/main.rs) |
| Packaged window actually shows "Render Night" | VERIFIED | [Stage H GUI report](evidence/stage-h-2026-12-22/gui/report.json) — window title check passed on the extracted Arch package |

## 3. Packaged artifacts (the user-visible failures)

| Item | Status | Evidence |
| --- | --- | --- |
| `.deb` installs on a clean Ubuntu 22.04 with `apt install ./x.deb` | VERIFIED | [install.log](docs/evidence/22.04-deb-minimal/install.log) — apt resolved `Depends`, 12 packages |
| `.deb` installs on a clean Ubuntu 24.04 | VERIFIED | [CI run 46069712350](https://github.com/BheeshamKS/render-night/actions/runs/46069712350) — 24.04 deb legs (minimal + full) |
| AppImage starts in a bare container with `--appimage-extract-and-run` | VERIFIED | [screenshot](docs/evidence/24.04-appimage-minimal/01-launch.png), [log](docs/evidence/24.04-appimage-minimal/window.txt) |
| Packaged window title is "Render Night" | VERIFIED | [window.txt](docs/evidence/22.04-deb-minimal/window.txt) |
| No large white/unpainted area at 1280x800, 1100x700 and 1280x800 after a resize | VERIFIED | [launch](docs/evidence/22.04-deb-minimal/01-launch.png), [resized](docs/evidence/22.04-deb-minimal/02-resized.png), [again](docs/evidence/22.04-deb-minimal/03-1280x800.png) |
| `render-night --doctor` runs inside the installed package | VERIFIED | [doctor.txt](docs/evidence/22.04-deb-minimal/doctor.txt) |
| `--doctor` names the audio backend and the session (X11 / Wayland) | VERIFIED | [doctor.txt](evidence/hardware-2026-12-22/doctor.txt) — `Wayland (XWayland available)`, `Audio Backend: ALSA via rodio/cpal`, `Audio Device Output: Available` |
| `pkg.tar.zst` filename version == binary version == commit SHA | VERIFIED | [CI run 49001482218](https://github.com/BheeshamKS/render-night/actions/runs/49001482218), `packaging/arch/verify-arch-package.sh` |
| Arch package installs with `sudo pacman -U` on a clean Arch container | VERIFIED | [CI run 49001482218](https://github.com/BheeshamKS/render-night/actions/runs/49001482218) — `Clean Container (Arch · installed package)` success; [in-container-arch.sh](../tools/e2e/in-container-arch.sh) installs with `pacman -U` and checks `--doctor` and the installed GUI e2e |
| The in-app file browser no longer exists (UI, state, renderer, tests) | VERIFIED | [stage_c_file_selection_test.rs](../crates/rn-app/tests/stage_c_file_selection_test.rs) `test_no_in_app_file_browser_exists`, CI `cargo test` |
| Add `.blend` produces a row in a packaged build | VERIFIED | [Stage H Arch report](evidence/stage-h-2026-12-22/report.json) — add row and job completion checks passed |
| Wayland session is detected and `xorg-xwayland` is installed | VERIFIED | [host.txt](evidence/hardware-2026-12-22/host.txt) and [doctor.txt](evidence/hardware-2026-12-22/doctor.txt) — Wayland session, `xorg-xwayland 26.1.0-1.1` |
| GUI opens and resizes on the live Wayland desktop | UNVERIFIED | GUI checks ran on a private Xvfb X11 display; live desktop was not driven |
| Native folder picker sets the job output folder | VERIFIED | [stage_c_file_selection_test.rs](../crates/rn-app/tests/stage_c_file_selection_test.rs) `test_output_folder_picker_sets_the_job_folder` |
| No native dialog backend shows the distro install command, and opens no browser | VERIFIED | [stage_c_file_selection_test.rs](../crates/rn-app/tests/stage_c_file_selection_test.rs) `test_output_folder_picker_without_backend_shows_install_hint` |
| Native folder picker exercised on a real desktop | UNVERIFIED | needs the GUI e2e on the packaged build |

## 4. Real Blender

The real-hardware evidence comes from one machine: **CachyOS, an NVIDIA
Quadro M5000M and Blender 5.3.0 / 5.3.1**. The 2026-12-22 checks have committed
evidence under `docs/evidence/hardware-2026-12-22/`; anything seen only on that
host stays LOCAL-ONLY unless it has that evidence or CI proof.

| Item | Status | Evidence |
| --- | --- | --- |
| 10-frame EEVEE render on 32×32 `eevee-basic` produced valid PNGs | LOCAL-ONLY — 2026-11-23, CachyOS, Flatpak Blender 5.3.0; `cargo test -p rn-cli --test real_blender_e2e_test -- --nocapture` |  |
| GPU telemetry reported a real device (Quadro M5000M) | LOCAL-ONLY — 2026-11-23, CachyOS, Quadro M5000M |  |
| GUI device badge shows the real GPU (Quadro M5000M) | VERIFIED | [badge screenshot](evidence/hardware-2026-12-22/02-queued-badge.png), [queue-state.json](evidence/hardware-2026-12-22/queue-state.json) — `GPU · Quadro M5000M` |
| A Cycles render started from the GUI completes | VERIFIED | [job log](evidence/hardware-2026-12-22/job-1_1.log), [history](evidence/hardware-2026-12-22/history.jsonl), [frames](evidence/hardware-2026-12-22/render/) — 3 frames, 32x32, 1 sample, `mode: GPU`, `computeDeviceType: NONE` (no preference passed), Quadro M5000M CUDA/OPTIX enabled |
| The completion sound plays through PipeWire | VERIFIED | [sound analysis](evidence/hardware-2026-12-22/sound-analysis.txt), [queue-sound.wav](evidence/hardware-2026-12-22/queue-sound.wav) — default sink monitor node 53; silence, to-DUNG burst after completion, silence; peak 23363 |
| Test Sound button plays the chime | VERIFIED | [sound analysis](evidence/hardware-2026-12-22/sound-analysis.txt), [test-sound.wav](evidence/hardware-2026-12-22/test-sound.wav), [screenshot](evidence/hardware-2026-12-22/06-settings-test-sound.png) — peak 23363, RMS 3660.9 |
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
| Menus and all reachable dropdowns are not clipped at 1100x700, 1280x800 and 1920x1080 | VERIFIED | [clipping audit report](evidence/clipping-audit-2026-12-22/report.json), [screenshots and notes](clipping-audit-2026-12-22.md) — 24 captures |
| Format & Proxy Converter runs real ffmpeg for MP4 H.264/H.265, ProRes, WebM and Proxy | VERIFIED | [converter_e2e.rs](../crates/rn-core/tests/converter_e2e.rs) — ffprobe frames=12 fps=24 for all five presets; GUI e2e [report.json](evidence/f4-convert/gui/report.json) |
| GUI converter job completes in the real app and ffprobe reports 6 frames at 24 fps | VERIFIED | [report.json](evidence/f4-convert/gui/report.json), [modal](evidence/f4-convert/gui/gui/02-converter-modal.png), [form filled](evidence/f4-convert/gui/gui/03-form-filled.png), [queue done](evidence/f4-convert/gui/gui/04-queue-done.png) |
| Converter job gets a history entry | VERIFIED | [history screenshot](evidence/f4-convert/gui/gui/05-history-entry.png) — `COMPLETED tiny_seq.mp4 · Scene: Format & Proxy Converter · convert:mp4_h264 · ffmpeg` |
| Missing ffmpeg shows the exact install command (`sudo pacman -S ffmpeg` on CachyOS/Arch) | VERIFIED | [screenshot](evidence/f4-convert/gui/gui-missing/06-ffmpeg-missing.png), `converter_missing_ffmpeg_reports_exact_install_command` and `converter_without_ffmpeg_shows_the_exact_install_command` tests |
| Optional "stitch to MP4 when finished" post-step on Blender jobs | VERIFIED | [converter_e2e.rs](../crates/rn-core/tests/converter_e2e.rs) `blender_job_with_stitch_to_mp4_produces_a_probed_mp4` (mock Blender 2 frames, ffprobe frames=2) |
| Converter cancel kills ffmpeg and removes the half-written output | VERIFIED | [converter_e2e.rs](../crates/rn-core/tests/converter_e2e.rs) `converter_cancel_token_kills_ffmpeg_and_removes_output`; engine Stop calls the same `CancelToken` |
| `RN_AUDIO=off` silences the completion sound for converter and Blender jobs | VERIFIED | `sound_player` tests + `rn_audio_off_silences_queue_completion_sound` in [converter_ui_test.rs](../crates/rn-app/tests/converter_ui_test.rs) |
| Tools grid hosts Converter + Presets through one registry | VERIFIED | [f4-tools-interface.md](f4-tools-interface.md), [tools_tab_test.rs](../crates/rn-app/tests/tools_tab_test.rs) |
| Tooltip and right-click context-menu clipping | UNVERIFIED | no tooltip widgets exist; context menu is not reachable in BUI (BUG-11) |
| 48-feature parity matrix | UNVERIFIED | `docs/rust/parity.md` is a checklist, not evidence |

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
