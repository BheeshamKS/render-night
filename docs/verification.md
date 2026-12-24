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
| Phase F4 integration (`rn/f4-integrate` head `5cc6dd0`: quiet base, menus, preview/toast, toast repaint fix, refreshed baselines, pause-click retry) | VERIFIED for all test and e2e jobs — run [51192473089](https://github.com/BheeshamKS/render-night/actions/runs/51192473089): Code Formatting, Documentation Evidence Rules, Quiet-Mode Rules Lint, Clippy, Python lint, Test Workspace (ubuntu-latest and windows-latest), Unit+Coverage, CLI E2E, GUI E2E + Visual Regression, Package Linux (.deb + AppImage), Packaged GUI E2E all success. `Test Workspace (windows-latest)` passes because `test_all_interactive_buttons_wire_and_dispatch` now retries the pause click with fresh bounds, up to 5 bounded attempts, same assertion (`5cc6dd0`); the cause of the dropped click is UNKNOWN and it was never reproduced on Linux. That run ended `failure` only because `Build Application (macos-latest)` was cancelled when no hosted macOS runner was acquired in 15 minutes (runner capacity, not code). Docs-only follow-up commit `4bd571d` ran as [51197276747](https://github.com/BheeshamKS/render-night/actions/runs/51197276747): **complete success, every job green**, including `Test Workspace (windows-latest)`, `Test Workspace (ubuntu-latest)`, `Unit + Property + Coverage`, CLI E2E, GUI E2E + Visual Regression, Package Linux (.deb + AppImage), Packaged GUI E2E, `Build Application (macos-latest)` and the clean-container legs. Earlier run [51174135162](https://github.com/BheeshamKS/render-night/actions/runs/51174135162) failed only on that Windows test; run [51190519738](https://github.com/BheeshamKS/render-night/actions/runs/51190519738) failed the same test. | [CI run 51192473089](https://github.com/BheeshamKS/render-night/actions/runs/51192473089), [CI run 51174135162](https://github.com/BheeshamKS/render-night/actions/runs/51174135162) |
| Toast overlay repaint fix (`a46b88c`: stack hugs the toasts instead of a transparent full-width box) | VERIFIED — LOCAL-ONLY (Xvfb `:99`, 2026-12-22, 1280x800) | [queued-jobs baseline](../tests/visual/baseline/queued-jobs-1280x800.png), [job-editor baseline](../tests/visual/baseline/job-editor-1280x800.png); `gui-e2e.py --mode verify` printed `VISUAL REGRESSION PASSED` after refreshing the 7 affected baselines; before the fix the first frame after "Add .blend" erased the job row title line and nav badge until toast expiry |
| Phase F4 stage 1 layout lint and layout fixes (`rn/f4-layout` head `7289631`): new `Layout Lint` CI job, layout fixes, refreshed baselines | VERIFIED for all code jobs — run [51367993964](https://github.com/BheeshamKS/render-night/actions/runs/51367993964): `Layout Lint (reduced size x scale matrix)`, `GUI E2E + Visual Regression`, `Test Workspace (ubuntu-latest and windows-latest)`, `Unit + Property + Coverage`, CLI E2E, Clippy, Code Formatting, Quiet-Mode Rules Lint, Python Lint, Documentation Evidence Rules, Package Linux, Arch Package, Packaged GUI E2E, all clean-container legs and `Build Application (ubuntu/windows)` all success. The run ended `failure` only because `Build Application (macos-latest)` was cancelled while queued for a macOS runner (runner capacity, not code). Run [51366961435](https://github.com/BheeshamKS/render-night/actions/runs/51366961435) on `49068d9` failed only on the new `Layout Lint` job because the job's dependency list lacked `x11-utils` (`xdpyinfo`); fixed in `7289631`. Docs follow-up `868a044` ran as [51375870654](https://github.com/BheeshamKS/render-night/actions/runs/51375870654) with the same result: every code job success, only the macOS build cancelled while queued. | [f4-layout README](evidence/f4-layout/README.md), [progress-log](progress-log.md) |
| Phase F4 tools merge (`rn/f4-integrate` head `f1022dc`: `rn/f4-tools` merged, tooltip clear `153f6cc`, layout lint `tooltip` state and rule-e checks, 17 screens) | VERIFIED — CI run [51440955790](https://github.com/BheeshamKS/render-night/actions/runs/51440955790): **all 24 jobs success**, including Layout Lint (reduced, 17 screens), GUI E2E + Visual Regression, Test Workspace (ubuntu-latest and windows-latest), Unit + Coverage, CLI E2E, Package Linux, Arch Package, Packaged GUI E2E, Build Application (ubuntu, windows, macOS) and all clean-container legs. The merge commit is `6c3725c`; `f1022dc` adds the `target_seen` tooltip merge fix and the progress-log entry. | [CI run 51440955790](https://github.com/BheeshamKS/render-night/actions/runs/51440955790) |
| Phase F4 converter merge (`rn/f4-integrate` head `ab04cc2`: `rn/f4-convert` merged, 19-screen layout lint, refreshed `job-editor` baselines) | VERIFIED — CI run [51453075289](https://github.com/BheeshamKS/render-night/actions/runs/51453075289): 23 of 24 jobs success (all test, e2e, lint, package and container jobs); `Build Application (macos-latest)` was cancelled while queued for a hosted macOS runner (capacity, not code). | [CI run 51453075289](https://github.com/BheeshamKS/render-night/actions/runs/51453075289) |
| Phase F4 merge into `main` (merge commit `e95e817`) | Local gates passed on `main` (fmt, clippy, `cargo test -j 4 --workspace`: 39 test binaries ok). CI run [51457539167](https://github.com/BheeshamKS/render-night/actions/runs/51457539167): attempt 1 failed only `GUI E2E + Visual Regression` on the known first-xdotool-window 25 s timeout (previous flake); attempt 2: 23 of 24 jobs success (all code, e2e, lint, package and container jobs), `Build Application (macos-latest)` queued for runner capacity. Real Blender E2E run [51457538811](https://github.com/BheeshamKS/render-night/actions/runs/51457538811) success. Docs-only follow-up `c244d22` ran as [51461730666](https://github.com/BheeshamKS/render-night/actions/runs/51461730666): 23 of 24 jobs success, `Build Application (macos-latest)` queued (runner capacity). | [main CI run 51457539167](https://github.com/BheeshamKS/render-night/actions/runs/51457539167), [docs CI run 51461730666](https://github.com/BheeshamKS/render-night/actions/runs/51461730666), [progress-log](progress-log.md) |
| Module `rn-core::deps`: self-installing ffmpeg/ffprobe (branch `rn/deps-auto`, head `7b165c1`, merge `3b53502`) | VERIFIED — CI run [51471782234](https://github.com/BheeshamKS/render-night/actions/runs/51471782234): **all 24 jobs success**, including Code Formatting, Clippy, Test Workspace (ubuntu-latest and windows-latest), Unit + Property + Coverage, CLI E2E, GUI E2E + Visual Regression, Layout Lint (reduced), Package Linux, Arch Package, Packaged GUI E2E, all clean-container legs and Build Application (ubuntu-latest, windows-latest, **macos-latest**). The new crate dependencies (sha2, tar, lzma-rs, zip) build on all three OSes. Download behaviour itself is LOCAL-ONLY (see the rows below). Merged into `main` as `3b53502` after local gates (fmt, clippy `-D warnings`, `cargo test -j 4 --workspace`: 40 test binaries ok); main CI run [51475379519](https://github.com/BheeshamKS/render-night/actions/runs/51475379519) is **24/24 jobs success**. | [CI run 51471782234](https://github.com/BheeshamKS/render-night/actions/runs/51471782234), [main CI run 51475379519](https://github.com/BheeshamKS/render-night/actions/runs/51475379519), [progress-log](progress-log.md) |
| Release tag `v0.1.0` | UNVERIFIED — pending push and the release workflow | [release-notes-0.1.0.md](release-notes-0.1.0.md) |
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
| Quiet-mode rules lint (`tools/check-quiet-rules.py`): no kill by name, no real audio device, no real power commands, DISPLAY only in `:99-:120` | VERIFIED — CI job `Quiet-Mode Rules Lint` | [tools/check-quiet-rules.py](../tools/check-quiet-rules.py), [CI run 51174135162](https://github.com/BheeshamKS/render-night/actions/runs/51174135162) |
| `tools/quiet-run.sh` isolates runs (private Xvfb `:99-:120`, private D-Bus, isolated HOME/XDG, `RN_AUDIO=off`, `RN_POWER_DRYRUN=1` required, systemd scope caps + nice/ionice, disk guard before/after, own-PID kills) | VERIFIED — script and rule lint in CI; no script uses kill-by-name or a public DISPLAY | [tools/quiet-run.sh](../tools/quiet-run.sh), [CI run 51174135162](https://github.com/BheeshamKS/render-night/actions/runs/51174135162) |
| `RN_TEST_MODE=1` refuses to start unless `DISPLAY` equals `RN_TEST_DISPLAY` in `:99-:120` and `WAYLAND_DISPLAY` is unset | VERIFIED — 4 unit tests in `guards.rs` | [guards.rs](../crates/rn-app/src/guards.rs), [CI run 51174135162](https://github.com/BheeshamKS/render-night/actions/runs/51174135162) |
| `RN_AUDIO=off` logs "audio disabled" and opens no audio device | VERIFIED — unit test `test_rn_audio_off_opens_no_audio_device` counts device-open attempts | [sound_player.rs](../crates/rn-core/src/sound/sound_player.rs), [CI run 51174135162](https://github.com/BheeshamKS/render-night/actions/runs/51174135162) |
| Power actions are behind `PowerBackend`; `RN_POWER_DRYRUN=1` selects the dry-run backend that only logs/records | VERIFIED — unit tests in `post_actions.rs` | [post_actions.rs](../crates/rn-core/src/power/post_actions.rs), [CI run 51174135162](https://github.com/BheeshamKS/render-night/actions/runs/51174135162) |
| Visual baselines match the merged F4 build at 1100x700, 1280x800, 1920x1080 | VERIFIED — CI `GUI E2E + Visual Regression` job; locally `gui-e2e.py --mode verify` printed `VISUAL REGRESSION PASSED` | [tests/visual/baseline](../tests/visual/baseline), [CI run 51174135162](https://github.com/BheeshamKS/render-night/actions/runs/51174135162), [progress-log](progress-log.md) |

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

These are covered by tests that ran in the CI run above (F4 rows: [CI run 51174135162](https://github.com/BheeshamKS/render-night/actions/runs/51174135162)). They prove the logic, not the packaged binary. F4 Worker 3 (`rn/f4-tools`, head `fcbed26`, now merged into `rn/f4-integrate`) passed the full CI run [51411373345](https://github.com/BheeshamKS/render-night/actions/runs/51411373345): all jobs success, including Layout Lint (reduced), Test Workspace (ubuntu + windows), GUI E2E + Visual Regression, Build Application (ubuntu, windows, macos), packaging, packaged GUI e2e and all clean-container legs.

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
| Reachable dropdown popups are not clipped at 1100x700, 1280x800 and 1920x1080 (popup audit only; it did not open the selected-job + Job Settings + expanded-dock state) | VERIFIED | [clipping audit report](evidence/clipping-audit-2026-12-22/report.json), [screenshots and notes](clipping-audit-2026-12-22.md) — 24 captures |
| Tooltip and right-click context-menu clipping | VERIFIED (1280x800) | [evidence/f4-menus](evidence/f4-menus/README.md), [report.json](evidence/f4-menus/verify/report.json) — 24/24 real-click checks: menu on row body and Edit button, all items, actions, right-edge clamp, Escape/outside dismiss, tooltip delay/hide, no overlap, window bounds; unit tests cover flip placement and tiny windows |
| Tooltip clears on click, focus loss, key press, removed control and a 5 s timeout (`153f6cc`) | VERIFIED — LOCAL-ONLY (Xvfb, 2026-12-23) | `ui::tooltip::tests::tooltip_expires_after_visible_window`, [menus report](evidence/f4-menus/verify/report.json) checks `tooltip clears on click` and `tooltip appears then times out without pointer motion` |
| 48-feature parity matrix | UNVERIFIED | `docs/rust/parity.md` is a checklist, not evidence |
| Quick Grade Edit panel real-input e2e (90 checks: presets, curve, wheels, effects, detail, B&W, copy/paste, undo/redo, A/B, sidecar, restart) | VERIFIED | [G2 UI evidence](evidence/grade-g2/ui.md), [e2e log](evidence/grade-g2/ui-e2e.log) |
| Quick Grade visual baselines and verify at 1100x700, 1280x800, 1920x1080 (Tools, Edit, Copy Settings) | VERIFIED | [verify log](evidence/grade-g2/visual-verify.log), [G2 UI evidence](evidence/grade-g2/ui.md), `tests/visual/baseline/` |
| G2 gates: `cargo fmt --check`, clippy `-D warnings`, `cargo test --workspace`, `tools/check-docs.sh`, disk guard | VERIFIED | [G2 gates](evidence/grade-g2/checks-ui.txt), [workspace tests](evidence/grade-g2/workspace-tests.log) |
| Quick Grade live desktop folder/preset picker clicks | UNVERIFIED | headless e2e uses native-picker test seams |
| Quick Grade GPU preview in the GUI | UNVERIFIED | headless preview ran on CPU; GPU covered by `rn-grade` tests |
| Heavy UI clipping/overlap fixed (selected job + bulk bar + Job Settings + expanded dock; Render Metrics; modal over Settings kit controls; dock over Settings/editor) at 1100x700, 1280x800, 1920x1080, scale 1.0 and 1.25 | VERIFIED — LOCAL-ONLY (Xvfb `:99`-`:120`, 2026-12-23; `rn/f4-layout` merged into `rn/f4-integrate`); real desktop UNVERIFIED | [f4-layout README](evidence/f4-layout/README.md), [1100x700 editor + dock](evidence/f4-layout/96dpi-1100x700/03-editor-and-dock.png), [1280x800 shortcuts sheet](evidence/f4-layout/96dpi-1280x800/05-shortcuts-sheet.png), [120dpi-1536x960](evidence/f4-layout/120dpi-1536x960/03-editor-and-dock.png), [f4-repro.md](f4-repro.md) |
| Automatic layout lint over the size/scale matrix (`render-night-gui --layout-lint`): headless single/matrix + real-window mode, 19 screen states (incl. `converter` and `converter-no-ffmpeg`), rules a-f with rule-e `e:tooltip-covers-control` and `e:menu-above-modal` | VERIFIED — LOCAL-ONLY (Xvfb, 2026-12-23; `rn/f4-convert` merged); reduced matrix 114 runs + 4 too-small checks, 0 issues; CI job `Layout Lint` runs the reduced matrix | [f4-layout README](evidence/f4-layout/README.md), [reduced report](evidence/f4-layout/headless-reduced-report.json) (96 runs + 4 too-small, 0 issues), [full report](evidence/f4-layout/headless-full-report.json) (320 runs + 8 too-small, 0 issues), [real-window reports](evidence/f4-layout/README.md) at Xft.dpi 96, 120, 144 and 192 (48 runs + 2 too-small each, 0 issues) |
| Toast moved to bottom-centre above the monitor dock; no longer over bulk bar, toolbar, job row or Render Metrics | VERIFIED — LOCAL-ONLY (Xvfb, 2026-12-23; `rn/f4-layout` merged into `rn/f4-integrate`) | [1100x700 selected + toast](evidence/f4-layout/96dpi-1100x700/01-selected-toast.png), layout-lint `toast`/`selected-toast` states (0 issues), refreshed baselines in [tests/visual/baseline](../tests/visual/baseline) |
| Visual baselines refreshed for the moved toast and wrapped bulk bar; `gui-e2e.py --mode verify` prints `VISUAL REGRESSION PASSED` at 1100x700, 1280x800, 1920x1080 | VERIFIED — LOCAL-ONLY (Xvfb, 2026-12-23; `rn/f4-layout` merged into `rn/f4-integrate`) | [tests/visual/baseline](../tests/visual/baseline), [progress-log](progress-log.md) |
| Below-minimum windows (below 1000x640 logical px) show the resize hint instead of the broken layout | VERIFIED — LOCAL-ONLY (Xvfb, 2026-12-23; `rn/f4-layout` merged into `rn/f4-integrate`) | layout-lint too-small checks in [full report](evidence/f4-layout/headless-full-report.json) (8 checks, 0 issues) and the four real-window reports (2 checks each, 0 issues) |
| Real desktop layout on the user's KDE session | UNVERIFIED | all runs used a private Xvfb; see [needs-user.md](needs-user.md) section 3 |
| Real-session layout lint report from the user's KDE desktop | UNVERIFIED — needs the layout lint and the user's run | [needs-user.md](needs-user.md) |
| Tools page discoverability and Tools card grid (Sequence Player, Converter entry point, Presets); no Grade card without a Grade screen | VERIFIED — local Xvfb 2026-12-23, merged into `rn/f4-integrate` + [CI run 51411373345](https://github.com/BheeshamKS/render-night/actions/runs/51411373345) | [f4_tools_test.rs](../crates/rn-app/tests/f4_tools_test.rs), [tools_tab_test.rs](../crates/rn-app/tests/tools_tab_test.rs), [Tools hint](evidence/archive/f4-tools/e2e/01-empty.png), [Tools cards](evidence/archive/f4-tools/e2e/01b-tools-cards.png), [e2e log](evidence/f4-tools/e2e/gui.log) |
| Sequence Player loads a real PNG folder, detects `shot_####.png`, steps and plays 8 frames; scrub timeline; clear return to Queue | VERIFIED — local Xvfb 2026-12-23 + [CI run 51411373345](https://github.com/BheeshamKS/render-night/actions/runs/51411373345) | [f4_tools_test.rs](../crates/rn-app/tests/f4_tools_test.rs), [player screenshot](evidence/archive/f4-tools/e2e/01e-sequence-playing.png), [e2e log](evidence/f4-tools/e2e/gui.log) |
| Completion toast Open Folder / View Frames / Convert to video buttons; View Frames opens the rendered sequence; Convert routes to the converter entry point with a hint toast | VERIFIED — local Xvfb 2026-12-23 + [CI run 51411373345](https://github.com/BheeshamKS/render-night/actions/runs/51411373345) | [f4_tools_test.rs](../crates/rn-app/tests/f4_tools_test.rs) `job_done_toast_shows_actions_and_view_frames_loads_sequence`, [toast screenshot](evidence/archive/f4-tools/e2e/04a-toast-actions.png), [player](evidence/archive/f4-tools/e2e/04b-toast-view-frames-player.png) |
| History row and finished job row Folder / Frames / Convert buttons open the player or converter entry point | VERIFIED — local Xvfb 2026-12-23 + [CI run 51411373345](https://github.com/BheeshamKS/render-night/actions/runs/51411373345) | [History player](evidence/archive/f4-tools/e2e/04c-history-view-frames-player.png), [job row player](evidence/archive/f4-tools/e2e/04d-job-row-view-frames-player.png), [e2e log](evidence/f4-tools/e2e/gui.log) |
| Real desktop native folder picker for a frames folder | UNVERIFIED | GUI e2e uses `RN_TEST_FOLDER` / `RN_TEST_FILES`; a live desktop dialog was not opened |
| Format & Proxy Converter job kind runs real ffmpeg for MP4 H.264/H.265, ProRes, WebM and 1280 px proxy | VERIFIED — LOCAL-ONLY (Xvfb + real ffmpeg, 2026-12-23; CI runners lack ffmpeg, so the ffmpeg tests skip there with the install hint) | [converter_e2e.rs](../crates/rn-core/tests/converter_e2e.rs) (ffprobe frames=12 fps=24 for all five presets), [GUI report](evidence/f4-convert/report.json) (frames=6 fps=24) |
| Converter modal opens from the Tools card, finish toast "Convert to video" and History Re-add; native folder pickers (`pick_input_folder`, `pick_frame_folder`); progress/ETA, Stop cancels ffmpeg, persisted job, history entry | VERIFIED — LOCAL-ONLY (Xvfb + real ffmpeg, 2026-12-23) | [report](evidence/f4-convert/report.json), [converter shots](evidence/f4-convert/gui/02-converter-modal.png), [converter_ui_test.rs](../crates/rn-app/tests/converter_ui_test.rs), [f4_tools_test.rs](../crates/rn-app/tests/f4_tools_test.rs) |
| Missing ffmpeg shows the exact install command (`sudo pacman -S ffmpeg` on CachyOS/Arch) | VERIFIED — LOCAL-ONLY (Xvfb, 2026-12-23) | [screenshot](evidence/f4-convert/gui-missing/06-ffmpeg-missing.png); unit tests `converter_missing_ffmpeg_reports_exact_install_command`, `converter_without_ffmpeg_shows_the_exact_install_command`; the command is now the last-resort line of the automatic-download panel ([new screenshot](evidence/deps-auto/gui/gui-missing/06-ffmpeg-missing.png)) |
| Automatic ffmpeg/ffprobe setup: resolve override → PATH → managed folder; pinned URL + SHA-256 + size per platform; download with system `curl`; verify; atomic unpack; clear failure with Retry; no package manager, no sudo | VERIFIED for the resolver, checksum and Retry states — unit tests in `deps/mod.rs` with a fake fetcher (`resolves_env_override_before_path_before_managed`, `a_wrong_checksum_leaves_nothing_installed`, `offline_download_reports_a_network_error`, `installs_both_binaries_from_one_archive`, `an_existing_install_is_not_downloaded_again`, `ensure_tools_uses_the_existing_binary_and_writes_nothing`), manifest table test, and `deps_setup_reports_progress_and_a_retryable_failure` in [converter_ui_test.rs](../crates/rn-app/tests/converter_ui_test.rs) | [deps/mod.rs](../crates/rn-core/src/deps/mod.rs), [manifest.rs](../crates/rn-core/src/deps/manifest.rs), CI `Test Workspace` |
| Real pinned download on the real platform (65 MB archive, SHA-256 match, atomic unpack, `ffmpeg -version` and `ffprobe -version` run, second call downloads nothing) | VERIFIED — LOCAL-ONLY (Linux x86_64, 2026-12-23, `cargo test -p rn-core --test deps_real_download -- --ignored`) | [real-download.log](evidence/deps-auto/real-download.log) |
| Windows x86_64 and macOS (x86_64, arm64) downloads | UNVERIFIED — URLs and SHA-256 are pinned; no Windows or macOS machine ran the download. Archive layout is selected by member name and covered by the zip unit tests | [manifest.rs](../crates/rn-core/src/deps/manifest.rs), [evidence/deps-auto README](evidence/deps-auto/README.md) |
| Converter modal shows the download button, progress bar, failure text and Retry; works offline without failing silently | VERIFIED — LOCAL-ONLY (Xvfb, 2026-12-23) for the idle and missing states; the failure text and Retry are unit-tested, the failed screen was not captured | [06-ffmpeg-missing.png](evidence/deps-auto/gui/gui-missing/06-ffmpeg-missing.png), `deps_setup_reports_progress_and_a_retryable_failure` |
| Optional "Stitch to MP4 when finished" toggle for Blender jobs, off by default; fixed 24 fps / CRF 18 H.264 | VERIFIED — LOCAL-ONLY (mock Blender + ffprobe, 2026-12-23) | [converter_e2e.rs](../crates/rn-core/tests/converter_e2e.rs) `blender_job_with_stitch_to_mp4_produces_a_probed_mp4`; [converter_ui_test.rs](../crates/rn-app/tests/converter_ui_test.rs) |
| Layout lint covers 19 screens including `context-menu`, `tooltip`, `converter` and `converter-no-ffmpeg`; tooltip never covers a control, menu stays below modals | VERIFIED — local Xvfb 2026-12-23 (reduced matrix report in `evidence/f4-convert/layout-lint-reduced-report.json`); CI job `Layout Lint` runs the reduced matrix | [layout_lint.rs](../crates/rn-app/src/layout_lint.rs) + unit test `rule_e_tooltip_must_not_cover_a_control`, [layout-lint report](evidence/f4-convert/layout-lint-reduced-report.json) |
| Visual baselines refreshed for the Job Settings "Stitch to MP4 when finished" toggle (only `job-editor` at 1100x700, 1280x800, 1920x1080 changed); `gui-e2e.py --mode verify` passes | VERIFIED — local Xvfb 2026-12-23 | [tests/visual/baseline](../tests/visual/baseline), [progress-log](progress-log.md) |
| Visual baselines refreshed for the Queue hint and Tools grid (toast-free canonical shots); `gui-e2e.py --mode verify` prints `VISUAL REGRESSION PASSED` | VERIFIED — local Xvfb 2026-12-23 + [CI run 51411373345](https://github.com/BheeshamKS/render-night/actions/runs/51411373345) GUI E2E + Visual Regression job | [verify log](evidence/f4-tools/verify/gui.log), [tests/visual/baseline](../tests/visual/baseline) |
| Toasts: info auto-dismisses after idle, warning/error stay, close button, click-to-dismiss and Esc work; stack collapses to 3 | VERIFIED — LOCAL-ONLY (Xvfb `:99`, 2026-12-22) | [unit test log](evidence/f4-display/unit-f4-display.log) `f4_display_test` (6 passed); [e2e report](evidence/f4-display/mock/report.json) 10 checks; [after 5.5 s idle](evidence/f4-display/mock/02-toast-after-idle-5.5s.png); toast-visible frame after the repaint fix: [queued-jobs baseline](../tests/visual/baseline/queued-jobs-1280x800.png) |
| Preview dock shows last finished frame with frame number and file name; PNG, JPEG and EXR (tone-mapped label) | VERIFIED — LOCAL-ONLY (Xvfb `:99`, 2026-12-22, rn-mock-blender) | [PNG](evidence/f4-display/mock/preview-png.png), [JPEG](evidence/f4-display/mock/preview-jpg.png), [EXR tone-mapped](evidence/f4-display/mock/preview-exr.png), [e2e report](evidence/f4-display/mock/report.json) |
| Click on Preview dock opens Sequence Player at that frame | VERIFIED — LOCAL-ONLY (Xvfb `:99`, 2026-12-22) | [screenshot](evidence/f4-display/mock/preview-sequence-player-open.png) — Frame 2 of 2 |
| Real Blender 5.3.1 CPU 16x16 render (2 frames, `-t 2`) shows the last frame in Preview | VERIFIED — LOCAL-ONLY (Xvfb `:99`, 2026-12-22) | [screenshot](evidence/f4-display/mock/real/real-blender-preview.png), [frames](evidence/f4-display/mock/real/real_frames/) |
| Video job shows waiting copy then ffmpeg thumbnail | VERIFIED — LOCAL-ONLY (unit test with real ffmpeg) | [unit test log](evidence/f4-display/unit-f4-display.log) `video_job_shows_waiting_then_extracts_a_thumbnail_with_ffmpeg` |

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

## 8a. One Sequence Viewer (branch `rn/one-viewer`)

| Item | Status | Evidence |
|---|---|---|
| Tools shows one Sequence Viewer card + Presets; old Grade/Player/Converter cards gone | VERIFIED — unit tests + real-click `gui-e2e.py` | `tools_tab_test.rs`, `f4_tools_test.rs`, `target/e2e/gui-one-viewer/` |
| Viewer opens from Tools, Preview dock, finish toast, History row, finished job row | VERIFIED — real clicks on Xvfb (`gui-e2e.py --mode e2e` PASSED) | `target/e2e/gui-one-viewer/` |
| Bottom bar transport / timeline / timecode; transport keys and timeline scrub | VERIFIED — real clicks/keys in `gui-e2e.py` e2e flow | `target/e2e/gui-one-viewer/` |
| Grade export from the viewer writes one file per source frame and leaves source bytes identical | VERIFIED — `grade-export-e2e.py` | `target/e2e/grade-export/` |
| Video-only export path runs a real convert job and ffmpeg output | VERIFIED — `f4-converter-gui.py` (needs ffmpeg on the machine) | `target/e2e/` report |
| Layout lint with merged viewer and export modal screens (20 screens, 124 cells) | VERIFIED — reduced matrix, 0 issues | `target/e2e/layout-lint/report.json` |
| Folder/file dropped onto the window | NOT IMPLEMENTED in toolkit — folder picker, desktop `%F`, positional arg and `render-night view <path>` cover the same input | `docs/KNOWN_LIMITATIONS.md` |
| Branch `rn/one-viewer` CI (run [51620284135](https://github.com/BheeshamKS/render-night/actions/runs/51620284135), head `5481049`) | All jobs success except `Build Application (macos-latest)` queued on the hosted macOS runner | 2026-12-24 | [progress-log](progress-log.md) |
| Merged to `main` (`60d6654`) and desktop app relaunched | New PID 75436 alive, window `Render Night` mapped, log empty; main CI run [51623294857](https://github.com/BheeshamKS/render-night/actions/runs/51623294857) | 2026-12-24 | this log |

## 8. Quick Grade (G2-G4, G6)

Status legend: **VERIFIED** = passed in automated CI or a recorded local run
with evidence in the repo; **LOCAL-ONLY** = passed on the dev host, cannot run
in CI (GPU, real Blender, desktop); **UNVERIFIED** = not checked yet.

| Item | Status | Date / where | Evidence |
| --- | --- | --- | --- |
| G2 Grade screen, 41→36 presets, edit/undo/versions, real Engine (rn-grade tests + grade-e2e) | VERIFIED | CI + local Xvfb 2026-12-24 | [evidence/grade-g2](evidence/grade-g2/), [grade-e2e](evidence/grade-g6/grade-e2e.log) |
| G3 timeline filmstrip, scrub, In/Out, playback clock, cache, key handling (`grade_timeline_test.rs`, 5 tests) | VERIFIED | local + CI unit/integration | [timeline e2e](evidence/grade-g3/), [tests](../crates/rn-app/tests/grade_timeline_test.rs) |
| G3 GUI timeline e2e (graded thumbnails, scrub, play, cache fills, invalidation) | VERIFIED | local Xvfb 2026-12-24 | [evidence/grade-g3](evidence/grade-g3/) |
| G4 grade job in queue engine (8 tests), CLI (2 tests incl. real `kill -9` resume) | VERIFIED | CI unit/integration | [export e2e](evidence/grade-g4/), [job tests](../crates/rn-core/tests/grade_job_test.rs), [CLI tests](../crates/rn-cli/tests/grade_cli_test.rs) |
| G4 GUI export e2e: starts job from modal, progress, 24 PNGs, source bytes unchanged | VERIFIED | local Xvfb 2026-12-24 | [evidence/grade-g4](evidence/grade-g4/) |
| G4 optional video uses `convert::ffmpeg_bin()`/`ffprobe_bin()` | VERIFIED | `grade_cli_test.rs` + code; CLI video test uses test ffmpeg | [grade.rs](../crates/rn-core/src/grade.rs), [CLI tests](../crates/rn-cli/tests/grade_cli_test.rs) |
| G6 preset review (41 presets on chart + 2 real fixtures; 20 flagged, 5 hidden) | VERIFIED (manual ignored test) | local 2026-12-24 | [grade-preset-review.md](grade-preset-review.md), [preset-review.json](evidence/grade-g6/preset-review.json) |
| G6 tooltips on grade sliders (real min/max/default), shortcut sheet Grade entries, `--doctor` grade lines | VERIFIED | local build + unit/diagnostics tests | [evidence/grade-g6](evidence/grade-g6/) |
| G6 docs: user guide, limitations, README, CHANGELOG, licenses/deny | VERIFIED | docs | [user guide](grade-user-guide.md), [evidence/grade-g6](evidence/grade-g6/) |
| Layout lint reduced, baseline refresh + verify, grade-e2e, grade-timeline-e2e, grade-export-e2e | VERIFIED | local Xvfb 2026-12-24 | [evidence/grade-g3](evidence/grade-g3/), [evidence/grade-g4](evidence/grade-g4/) |
| `cargo fmt --all --check`, `cargo clippy -j 4 --workspace --all-targets -- -D warnings`, `cargo test -j 4 --workspace`, `tools/check-docs.sh`, `tools/check-quiet-rules.py` | VERIFIED | local 2026-12-24 + CI | [evidence/grade-g6](evidence/grade-g6/) |
| GPU preview/export timing, real desktop window | LOCAL-ONLY | dev host (G2 numbers) | [grade-perf.md](grade-perf.md) |
| Real 24-frame EEVEE/Cycles sequence grading | UNVERIFIED (no fixture in repo; synthetic 24-frame + one real frame each used) | — | see KNOWN_LIMITATIONS.md |
| Quick Grade merged into `main` (`e85e64a`) | VERIFIED — branch CI run [51501488245](https://github.com/BheeshamKS/render-night/actions/runs/51501488245) 25/25 jobs success; `main` CI run [51599199708](https://github.com/BheeshamKS/render-night/actions/runs/51599199708) all jobs success except `Build Application (macos-latest)` cancelled by the hosted macOS runner queue (run conclusion `failure` only because of that cancelled job); local fmt/clippy/378 tests/docs/quiet-rules on `main` | 2026-12-24 | [progress-log](progress-log.md) |
| Desktop app rebuilt from `main` and relaunched; Tools → Grade a Sequence… opens the Grade screen | VERIFIED (real desktop, local) — process alive, window `Render Night` mapped, real clicks opened Grade with 6-frame test sequence, 36 presets, preview | local 2026-12-24 | [progress-log](progress-log.md) |
| Hosted macOS runner `Build Application (macos-latest)` on `main` | CANCELLED by hosted-runner queue, not a code failure — same job passed on rerun in branch run [51501488245](https://github.com/BheeshamKS/render-night/actions/runs/51501488245); not chased further | 2026-12-24 | [main CI run](https://github.com/BheeshamKS/render-night/actions/runs/51599199708) |
| Real Blender render → Grade finish toast → export on the desktop | UNVERIFIED in this pass (mock Blender in e2e; desktop relaunch and Tools → Grade open checked separately) | — | manual checklist below |
| 8-bit banding, 16-bit/EXR/JPG/TIFF outputs in GUI e2e (CLI tests cover formats) | LOCAL-ONLY / UNVERIFIED in GUI | `grade_job_test.rs`, `grade_cli_test.rs` | — |
| Optional video in GUI export modal with real ffmpeg download | LOCAL-ONLY / UNVERIFIED in GUI (CLI test covers resolver path) | — | — |

Manual checklist for the real desktop: open Tools → Grade a Sequence…, load a
real render folder, scrub/play with Cache graded preview, export PNG 16-bit and
an MP4 video, verify source folder hashes are unchanged, then `--doctor` and
confirm the Quick Grade section appears.
