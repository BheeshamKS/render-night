# State

## What exists now (2026-12-24)

- 2026-12-24: Quick Grade (G2-G4, G6) shipped on `main`. Branch `rn/grade-g0` (head `6794139`) passed CI run [51501488245](https://github.com/BheeshamKS/render-night/actions/runs/51501488245), all 25 jobs success including `Build Application (macos-latest)` after one queue cancellation and rerun. Merged into `main` with `--no-ff` as merge commit `e85e64a` and pushed. Local gates on `main`: fmt, clippy `-D warnings`, `cargo test -j 4 --workspace` (378 passed), check-docs, quiet-rules all passed; stale build artifacts cleaned after the post-test disk guard flagged 14 GB, then guard passed at 6.7 GB. `main` CI run [51599199708](https://github.com/BheeshamKS/render-night/actions/runs/51599199708) passed every job except `Build Application (macos-latest)`, cancelled again by the hosted macOS runner queue (recorded in verification.md and KNOWN_LIMITATIONS.md, not chased); E2E Real Blender run [51599199898](https://github.com/BheeshamKS/render-night/actions/runs/51599199898) passed. Rebuilt `render-night-gui` and `rn-mock-blender` in the repo `target/`, relaunched detached on the real desktop with `RN_BLENDER_BIN` and log at `/tmp/render-night-gui-desktop.log`; window is up, and real clicks on Tools → Grade a Sequence… opened the Grade screen (6-frame test sequence, 36 presets, preview) in a temporary automation-enabled run before the final clean instance. Still open from G6: real 24-frame EEVEE/Cycles sequence grading, real Blender render → Grade finish toast → export on the desktop, GPU export path, and optional video in the GUI export modal with real ffmpeg download.

- 2026-12-23: Branch `rn/deps-auto` (merged into `main` as `3b53502`; branch CI 51471782234 and main CI 51475379519 both 24/24 green) makes the app install its own ffmpeg/ffprobe. New `rn-core::deps` module: override → `PATH` → managed folder, pinned URL + SHA-256 + size per platform (BtbN GPL for Linux/Windows x86_64, evermeet for macOS x64, martin-riedl for macOS arm64), download with system `curl`, checksum, atomic rename unpack, `INSTALL.txt`. `convert::ffmpeg_bin()` and the proxy/thumbnail call sites resolve through it. GUI has `DepsStatus` + a worker thread; the converter modal offers "Download ffmpeg automatically" / Retry with a byte progress bar, and starts the setup at launch when no ffmpeg is found. No package manager, no sudo, writes only in the app data folder. Probe: ffprobe handled the same way. Real download proved locally (`docs/evidence/deps-auto/real-download.log`); Windows/macOS download UNVERIFIED. The native folder picker still needs a system dialog backend (documented).

- 2026-12-23: Phase F4 merged into `main` (`e95e817`, merge of `rn/f4-integrate`). Contains all five worker branches: `rn/f4-menus` (context menu, tooltips, tooltip clear on click/focus/key/removal/5 s), `rn/f4-display` (preview dock frames, toast lifetimes/repaint), `rn/f4-layout` (layout lint, clipping fixes), `rn/f4-tools` (Tools nav + grid, first-run hint, Sequence Player folder loading, toast/history/row actions), `rn/f4-convert` (real `JobKind::Convert` with ffmpeg: MP4 H.264/H.265, ProRes, WebM, 1280 px proxy; progress/ETA; Stop cancels ffmpeg; persistence; history; missing-ffmpeg hint `sudo pacman -S ffmpeg`; optional "Stitch to MP4 when finished" off by default, fixed 24 fps CRF 18; converter modal from Tools card, finish toast "Convert to video" and History Re-add). Native folder pickers: `pick_input_folder` and `pick_frame_folder`.
- 2026-12-23: Layout lint has 19 screens (17 + `converter` + `converter-no-ffmpeg`); reduced matrix 114 runs + 4 too-small checks, 0 issues. Visual baselines refreshed only for the three `job-editor` sizes (stitch toggle).
- 2026-12-23: `rn/f4-convert` merge fixes: `f4_tools_test.rs` updated to the merged converter behaviour; `gui-e2e.py` keeps a caller's `RN_TEST_FOLDER`; `f4-converter-gui.py` clicks the merged toast button id `btn-toast-convert-<index>`.
- Still open: real KDE desktop layout check, nightly full layout matrix, real ffmpeg tests on CI runners (no ffmpeg there; real output proven locally only), real desktop native folder dialogs, grading page (not in this build).

## Earlier (2026-12-22)

- 2026-12-22: Released `v0.1.0` as `Render-Night 0.1.0` (stable, marked latest) with 8 assets. The experimental Intel Mac x64 DMG is not included: GitHub hosted macOS x64 runners stayed unavailable; the Apple silicon DMG is attached. AUR `packaging/arch/aur/render-night-bin/PKGBUILD` `sha256sums` filled from the release AppImage (`4bc81452...`). Release workflow now runs macOS x64 as a separate non-blocking job, and the draft-release job no longer needs it.

- 2026-12-22: Merged worker branches into `feat/arch-support-pr`: `rn/docs-cleanup` (Quick Grade prompt pack, PROJECT.md/RELEASING.md rewrite, Arch container verification row), `rn/hw-verify` (modal/toast/context-menu layering, job row ellipsis, preflight wrapping, sidebar/queue width, Arabic/Urdu font fallback), and `rn/pkg-smoke` (absolute artifact paths in verify-packages, local package smoke report). `rn/grade-g0` left alone.
- 2026-12-22: UI fixes on the merge: `state.rs` sets the job device badge from inspected `cyclesDevices` as `GPU · Quadro M5000M`; double-click guard tests use `now()`; Test Sound button wired to `play_test_sound`; settings/history dropdowns get test ids.
- 2026-12-22: E2E/harness fixes: `tools/e2e/gui-e2e.py` accepts `--blender` and checks the window title, resizes before baseline/verify captures at true sizes (1100x700, 1280x800, 1920x1080); `xvfb-session.sh` adds a matching RandR mode (default screen 2000x1200) so xdotool can click past x=1279; `tools/e2e/clipping-audit.py` opens every reachable dropdown at all three sizes.
- 2026-12-22: Stage H harness `tools/test-packaged-app.py` built and run against the real Arch package from head `591db67`: PASS, 12 Stage H checks, 16 GUI checks, 250 valid PNG frames. `packaging/arch/build-arch-package.sh` now passes `--force` so rebuilds overwrite an older package. Evidence in `docs/evidence/stage-h-2026-12-22/`.
- 2026-12-22: Real hardware on CachyOS (Quadro M5000M, Blender 5.3.1, PipeWire 1.6.12): GUI badge, Cycles render from GUI (3 frames, mode GPU, computeDeviceType NONE), completion sound and Test Sound button verified; sound captured from default sink monitor numeric node 53. Wayland doctor + xorg-xwayland 26.1.0-1.1 verified; live Wayland GUI stays UNVERIFIED. Evidence in `docs/evidence/hardware-2026-12-22/`.
- 2026-12-22: Clipping audit passed at 1100x700, 1280x800 and 1920x1080 for all 24 reachable dropdown captures; no tooltips exist and context menu is unreachable (BUG-11). Visual baselines recaptured and `--mode verify` passed; evidence in `docs/evidence/clipping-audit-2026-12-22/`.
- 2026-12-22: Docs and release prep: `docs/verification.md` rows updated honestly, `docs/release-notes-0.1.0.md` added, `docs/RELEASING.md` documents no Linux `.tar.gz`, `docs/KNOWN_LIMITATIONS.md` clipping section updated, README platform status updated, CI packaged-e2e runs Stage H harness and apt/Docker install x11-xserver-utils (YAML parsed). PKGBUILD AUR candidate keeps `sha256sums=('SKIP')` until a real release asset exists.
- 2026-12-22: Docs cleanup on branch `rn/docs-cleanup` (worktree `~/rn-worktrees/docs`). Added `docs/quick-grade-prompts.md` byte-for-byte (new LightCraft-based G0–G5 prompt pack; the old prompts are not present in any tracked markdown, so nothing else was linked or removed). Rewrote stale `PROJECT.md` and `docs/RELEASING.md` to match the Rust workspace, workflows and artifacts. Fixed `docs/verification.md`: the Arch container install row in section 3 is now VERIFIED, matching section 0 and CI run 49001482218 (22/22 jobs success, verified via GitHub API; head `060d54c`).
- 2026-12-22: `packaging/arch/aur/render-night-bin/PKGBUILD` still has `sha256sums=('SKIP')`. No `v0.1.0-alpha.7` tag, release or AppImage asset exists (GitHub releases stop at `v0.1.0-alpha.6`; asset URL returns 404), so no real release checksum can be filled in yet. Packaging was not edited (docs-only task).
- 2026-12-22: Local package smoke on CachyOS (`rn/pkg-smoke` @ `e7316c3`): built Arch package (7.4 MB), .deb (6.6 MB) and AppImage (11 MB); `--doctor` and GUI e2e passed from isolated package installs; system-wide `pacman -U` not done (admin approval timed out); report in `docs/package-smoke-2026-12-22.md`.
- 2026-12-22: Fixed `packaging/verify-packages.sh` to accept absolute artifact paths; no app code changed.
- 2026-12-12: Last commit before this pass: `f3ea960` — "docs(verification): mark the Arch package and container jobs verified".
- 2026-12-12: Phase F3 is done: output token expansion fix, runner frame-error fix, history fix, native pickers only, tools tab trimmed, Arch package and CI.
- 2026-12-11: Real Blender 5.3.0 check on CachyOS (Quadro M5000M): doctor, inspect and one EEVEE frame pass.
- 2026-12-10: Phase T is done: 9-level test plan, e2e harnesses, evidence in `docs/evidence/phase-t/`, CI runs green.
- 2026-11-29: `fix/ship-working-app` pass fixed BUG-01, BUG-02, BUG-03 (state part), BUG-09, BUG-12, BUG-13 and UI bugs; notes in `fixed.md`.
- 2026-11-27: Phase H honesty reset of `docs/verification.md`; weak claims downgraded to LOCAL-ONLY or UNVERIFIED.
- 2026-11-23: Stages B–G done: event tracer, file picker chain, inspect pipeline, never-block preflight, real render check, anti-stuck watchdog and `--doctor`.
- 2026-11-23: Rust phases R2–R5 done: BUI UI, sequence player, packaging.
- 2026-11-22: Phase R0 (BUI feasibility) and Phase R1 (Rust core and CLI parity) reports in `docs/rust/`.
- 2026-11-21: Golden fixtures, native `rn-mock-blender` and legacy TS `0.1.0-alpha.6` baseline.
- 2026-11-11: Legacy TypeScript/Electron app started (releases `0.1.0-alpha.1` to `alpha.6`).

## Phases found in the repo

### Legacy TypeScript app (in `legacy/`, plans in `docs/superpowers/plans/`)

- Phase 1/2: Scaffold, Blender discovery, inspect bridge, queue UI — done (legacy).
- Phases 3–13: legacy features (runner, ranges, persistence, power, history, post-actions, sound, CLI, tools, desk UI) — done (legacy).

### Rust rewrite (CHANGELOG, `docs/rust/`, git log)

- Phase R0: BUI feasibility spike (`docs/rust/feasibility.md`) — COMPLETE (2026-11-22).
- Phase R1: Core and CLI port with parity gate (`docs/rust/parity.md`) — COMPLETE (2026-11-22).
- Phase R2: BUI desktop layout and headless visual audit (`docs/ui-audit.md`) — COMPLETE (2026-11-23).
- Phase R3: Remaining screens, modals, shortcuts, presets — COMPLETE (2026-11-23).
- Phase R4: Realtime sequence player and benchmarks (`docs/sequence-perf.md`) — COMPLETE (2026-11-23).
- Phase R5: Packaging automation, parity sign-off, release workflows — COMPLETE (2026-11-23).
- Stages B–G: Tracer, file picker, inspect pipeline, preflight, render verification, anti-stuck watchdog — COMPLETE (2026-11-23).
- Phase H: Verification honesty reset — COMPLETE (2026-11-27).
- Phase T: Test infrastructure and evidence report (`docs/test-report-2026-12-10.md`) — COMPLETE (2026-12-10, CI verified).
- Phase F3: Real Blender fixes, history, tools, pickers, Arch package — COMPLETE (2026-12-12, CI run 49001482218).
- Stage H: Automation harness for packaged artifacts — COMPLETE (2026-12-22, local Arch package evidence; CI wired in packaged-e2e).

### Milestones in `PROJECT.md`

- M1–M7: DONE / parity signed off; `PROJECT.md` now says so and points at the honesty notes.

## 2026-12-24 One Sequence Viewer (`rn/one-viewer`)

- Tools now has one sequence tool: **Sequence Viewer** (`btn-open-sequence`)
  plus Presets. It merges view + grade + convert: bottom control bar (transport
  left, grade timeline middle, timecode right), grade panel inside, export modal
  with Graded images or Video only (ffmpeg convert job).
- Finished job row/toast: **View Sequence**, and **View Render** for video
  output. History, Preview dock, folder picker, GUI path arg, CLI
  `render-night view <path>`. Video files extract frames with ffmpeg first.
- Old player/converter screens stay behind the scenes as fallback only.
- Layout lint screens: `viewer`, `viewer-export`, `viewer-export-video`,
  `viewer-export-no-ffmpeg` replace `sequence-player`, `converter`,
  `converter-no-ffmpeg`, `grade`.
- Merged to `main` with `--no-ff` at merge commit `60d6654`; app rebuilt from
  `main` and relaunched on the desktop (PID 75436, window mapped). Branch CI
  51620284135 all green except hosted macOS runner queued; main CI
  51623294857. Evidence in docs/progress-log.md and docs/verification.md §8a.

## 2026-12-24 Quick Grade G2-G4, G6 (`rn/grade-g0`)

- Grade (LightCraft 0.23.0 vendored) is in the app: Tools → Grade a Sequence…,
  edit panel, presets (36 shown; 5 hidden by G6 review), timeline filmstrip +
  graded playback + 192 MiB preview cache, Grade export queue job + CLI
  `render-night grade`, optional video through the ffmpeg resolver, `--doctor`
  Quick Grade section.
- G5 (masks/crop/Point Color/Calibration) intentionally out.
- Evidence: `docs/evidence/grade-g2`, `grade-g3`, `grade-g4`, `grade-g6`;
  user guide `docs/grade-user-guide.md`; preset review
  `docs/grade-preset-review.md`; perf `docs/grade-perf.md`.
- Merged into `main` and GUI relaunched on the desktop from `main` build
  (see `docs/needs-user.md` Quick Grade section).
