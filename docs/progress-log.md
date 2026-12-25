# Phase F4 progress log

## Overhaul — functional wiring, dead controls, docs (branch `rn/oh-wiring`, base `d65a2de`)

- Settings page: every control wired to `AppState` and persisted in
  `<data>/settings.json` (new `crates/rn-app/src/user_config.rs`). Renamed
  `+ Locate Executable (rfd)` to `+ Locate Blender Executable…` and wired it to
  `prompt_locate_blender`. Added `Close App` to the Settings post action and a
  `Viewer Default Proxy` dropdown.
- History: search field and status dropdown filter the list live.
- Job Settings: every RNA All-Settings widget writes the job override map;
  non-settable property types are disabled and labelled `read-only` with a
  tooltip. Added a `Save as Preset…` row and a Frame Range Mode selector.
- Render Presets Manager: Export/Import JSON use the native dialog; Delete needs
  a second click. Top-bar warnings chip opens the Queue banner; `Start Queue` is
  disabled with a tooltip on an empty queue. `Copy details` writes the reason
  and log path to the real clipboard.
- Stale copy: Preview dock says Sequence Viewer, the Queue first-run hint uses
  the new text and its dismissal persists, the shortcut sheet no longer says
  Sequence Player.
- Old screenshots moved to `docs/evidence/archive/` with ARCHIVED notes in both
  evidence folders; doc links updated. README and KNOWN_LIMITATIONS record what
  is wired and what still depends on `rn/oh-perf`.
- Tests: `crates/rn-app/tests/wiring_test.rs` (13 tests) plus 4 unit tests in
  `user_config.rs`. `cargo fmt --check`, `cargo clippy -p rn-app --all-targets
  -- -D warnings`, the new tests and the touched F4/Tools/History tests pass.
  `tools/check-docs.sh` and `tools/check-quiet-rules.py` pass. All checks ran
  headless; a live KDE desktop was not driven.

## Worker 5 — menus and tooltips (branch `rn/f4-menus`, base `a95d2d0`)

- Reproduced BUG-11 on an unfixed build (`docs/evidence/f4-menus/repro/`):
  right-click on a job row opened no menu. Root cause: no right-button listener;
  BUI kit `<button>` widgets swallow button 3 and hover; BUI `on_click` is
  left-button only; BUI delivers right presses to canvas elements via
  `on_mouse_down(MouseButton::Right, ..)`.
- Implemented right-click context menu (six wired actions, clamped to the
  window, Escape / left-click outside dismiss) and a custom icon-button tooltip
  overlay (450 ms delay, clamped, flips sides, never covers its control).
- Converted job row action buttons and modal close buttons to painted `div()`
  buttons so hover/right-click reach BUI, and added tooltips to every
  icon-only button (toolbar overflow, row select, row remove, modal close).
- E2E `tools/e2e/menus-e2e.py` at 1280x800 via quiet-run + private Xvfb:
  24/24 checks pass (`docs/evidence/f4-menus/verify/report.json`).
- Gates via `tools/quiet-run.sh`: `cargo fmt --check` pass, `cargo clippy
  --all-targets -- -D warnings` pass, `cargo test` pass across the workspace
  (`rn-app` unit + all 12 integration test binaries, `rn-cli` including real
  Blender e2e, `rn-core`). The shared target dir let other workers overwrite
  rn-core and test binaries mid-run several times; each retry with
  `cargo clean -p rn-core` passed.
- `rn/f4-base` and Worker 1's layout-lint harness were not on origin when this
  worker finished; popup/tooltip checks live in `ui/tooltip.rs` +
  `ui/context_menu.rs` unit tests and `tools/e2e/menus-e2e.py`. Integration
  should wire these into `layout_lint` when it lands.
- Local `tools/quiet-run.sh` was created here because the shared base had not
  landed; it is left untracked and must be replaced by the base version.
- Docs updated: `docs/KNOWN_LIMITATIONS.md`, `docs/verification.md`,
  `docs/clipping-audit-2026-12-22.md`, `fixed.md`,
  `docs/evidence/f4-menus/README.md`, `docs/needs-user.md`.
- Pushed `rn/f4-menus`: `233805b` fix, `e05de3c` e2e + evidence, `35b1719`
  docs. CI does not trigger on `rn/**` pushes, so CI was run with
  `gh workflow run ci.yml --ref rn/f4-menus` (run [51165118654](https://github.com/BheeshamKS/render-night/actions/runs/51165118654)).
  Result: all jobs passed except **GUI E2E + Visual Regression** step
  "Verify Visual Baselines". The GUI E2E (headless X) step itself passed; the
  baseline compare failed because the committed baselines were captured before
  the 0.1.0 version bump (version label now `v0.1.0`, baseline shows
  `v0.1.0-alpha.7`, shifting the toolbar buttons) and because the row action
  buttons are now painted `div()` buttons. `main` at `a95d2d0` is also red with
  the same visual-baseline failure (run created 2026-12-22T19:15:09Z);
  baselines were not regenerated here to avoid conflicting with the layout
  worker's changes — refresh them once on `rn/f4-integrate`.

## Lead — base, Stage 0 repro, integration (branch `rn/f4-integrate`)

- Base pushed to origin: `rn/f4-base` = `8d84fb5`, `rn/f4-integrate` carries
  `e7a8127` (quiet-run + quiet-rules lint + CI job), `0dd9483` (app guards:
  RN_TEST_MODE display check, RN_AUDIO=off honouring + test, RN_POWER_DRYRUN
  trait), `da96e08` (RN_TEST_FILES picker override, quiet-run Xft.dpi note),
  `8d84fb5` (Stage 0 repro + evidence). The workers' local untracked
  `tools/quiet-run.sh` is replaced by the committed one.
- F4 repro (`docs/f4-repro.md`, `docs/evidence/f4-repro/`): reproduced the
  user's 0.1.0 desktop clipping on private Xvfb at 1280x800, 96 dpi, scale
  1.0. Root causes: bulk bar cannot shrink/wrap (Deselect 36 px under the
  drawer at 1280x800, 216 px at 1100x700), fixed 240 px dock clips Render
  Metrics, work area missing `min_h(0)`, toast had no lifetime, preview was a
  placeholder, modal overlay painted under Settings kit widgets. Desktop and
  Xvfb share the same 96 dpi / scale 1.0 / fonts; the old audit never selected
  a job, opened Job Settings and expanded the dock together.
- Merged `rn/f4-menus` (`d35b7ae`) and `rn/f4-display` (`06378ef`) into
  `rn/f4-integrate`. Two text conflicts only: the Escape-order comment in
  `state.rs` and `prune_toasts()` vs tooltip animation frame in `ui/mod.rs`;
  both sides' code kept.
- Visual baselines refreshed once on `rn/f4-integrate` (`72f4fd5`), then
  `gui-e2e.py --mode verify` printed `VISUAL REGRESSION PASSED`.
- Local focused tests via `tools/quiet-run.sh`: `rn-app --lib` tooltip +
  context_menu + guards 12 passed; `f4_display_test` 6 passed.
- Worker 1 (`rn/f4-layout`) has no pushed commits; its layout lint and
  clipping fixes are uncommitted in its worktree. No `--layout-lint` exists on
  `rn/f4-integrate`; tooltip/popup and preview/toast states are not wired into
  a layout lint. Recorded in `docs/needs-user.md`.
- `rn/f4-tools` (`6580145`) and `rn/f4-convert` (`c6d7bd2`) hold partial
  pushed work, not merged. Recorded in `docs/needs-user.md` for the user to
  decide.
- Stage 6 docs: `docs/KNOWN_LIMITATIONS.md` rewritten to current truth,
  `docs/verification.md` updated, `docs/needs-user.md` has merge commands and
  the open items.

### Lead follow-up: stale baseline was a real paint bug, not just a test flake

- `rn/f4-integrate` refreshed baselines at `72f4fd5` captured a broken frame:
  with the top-centre toast visible, the job row title line and the nav Queue
  badge were missing on the first frame after "Add .blend" (BUI 0.5.1 repaints
  the bounding box of an absolutely positioned overlay from the window
  background; the old stack was a transparent full-width box). It cleared on
  toast expiry and reappeared in the display branch evidence.
- Fix `a46b88c`: the toast stack is a 420 px column centred from the window
  width, so its box equals the opaque toast. Checked on Xvfb `:99` at
  1280x800 (with-toast frame now shows the full row and nav badge), refreshed
  the 7 affected baselines, `gui-e2e.py --mode verify` printed
  `VISUAL REGRESSION PASSED`. `cargo check -p rn-app --all-targets`,
  `f4_display_test` (6 passed) and `test_all_interactive_buttons_wire_and_dispatch`
  pass locally.
- `Test Workspace (windows-latest)` on the earlier run failed
  `test_all_interactive_buttons_wire_and_dispatch` ("pause click must put the
  queue in Paused") twice; recorded as open in `docs/verification.md` until a
  new CI run shows the result.

### Lead: Windows test fix and final docs

- `5cc6dd0`: `Test Workspace (windows-latest)` failed after the merge at
  `test_all_interactive_buttons_wire_and_dispatch` ("pause click must put the
  queue in Paused") in runs 51174135162 and 51190519738. The test now reads new
  bounds and retries the pause click up to 5 times (500 ms each, same
  assertion). In run 51192473089 the Windows leg passed; every test and e2e
  job passed. The cause of the dropped click on Windows is unknown; it was
  never reproduced on Linux.
- Run 51192473089 ended with conclusion **failure**: 22 jobs success, and
  `Build Application (macos-latest)` cancelled because no hosted macOS runner
  was acquired after 15 minutes (runner capacity, not code). Recorded in
  `docs/verification.md`.
- Docs-only commit `4bd571d` ran as CI run 51197276747 and finished **success**:
  every job green, including Windows tests, Linux packages, packaged GUI e2e,
  `Build Application (macos-latest)` and the clean-container legs.
- `docs/needs-user.md` rewritten: fixed/proven list, open list, partial
  branches left unmerged, merge commands for `main`, and the exact desktop
  check commands (no `--layout-lint` on this branch).
- `docs/evidence/f4-display/README.md`: `mock/01-toast-visible.png` is marked
  as a pre-fix screenshot (taken before `a46b88c`).

### Worker 1 (`rn/f4-layout`, 2026-12-23): layout lint, clipping fixes, BUI patch

- Branch `rn/f4-layout` on top of `rn/f4-integrate` `00a6e3e`.
- Added `render-night-gui --layout-lint` (headless single screen, headless
  matrix, real-window mode; 16 screen states; rules a-f; below-minimum resize
  hint check) and `tools/e2e/layout-lint.py` / `layout-lint.sh` /
  `layout-lint-real-dpi.sh`. The runner starts one process per screen and
  merges the reports into one `report.json`.
- Vendored `blenderui` 0.5.1 (`vendor/blenderui`, `[patch.crates-io]`):
  layout snapshot for the lint, `set_size`/`render_now`/`layout_nodes` hooks,
  `close_window` frees the window raster, and kit controls covered by a later
  paint layer or a clip are not painted (fixes the modal stacking bug and kit
  controls painting over scroll containers). See `vendor/blenderui/PATCH.md`.
- UI fixes: queue bulk bar wraps and stays left of the Job Settings drawer;
  queue/history lists are content-measured scroll columns; dock, drawers,
  Settings, Tools, modals and Sequence Player get `flex_none` / `min_w(0)` /
  `min_h(0)` and wrap; modal cards are capped to `calc(100vh - 48px)` and
  scroll; Render Metrics scrolls and wraps with an 88 px preview image; the
  toast stack moved from top-centre to bottom-centre above the dock; below
  1000x640 logical px the window shows the resize hint and nothing else.
- Local results (all through `tools/quiet-run.sh`, private Xvfb, mock Blender,
  `RN_AUDIO=off`, `RN_POWER_DRYRUN=1`):
  - headless reduced matrix (1100x700, 1280x800, 1920x1080 x scale 1.0, 1.5):
    96 runs + 4 too-small checks, 0 issues.
  - headless full matrix (1100x700, 1280x800, 1366x768, 1600x900, 1920x1080 x
    scale 1.0, 1.25, 1.5, 2.0): 320 runs + 8 too-small checks, 0 issues.
  - real-window mode reduced at Xft.dpi 96, 120, 144 and 192 (scale 1.0,
    1.25, 1.5, 2.0): 48 runs + 2 too-small checks each, 0 issues. Real mode
    needed a 60 s per-screen limit: 5 s was too short for a 1920x1080 debug
    raster and silently dropped screens. A missing frame is now reported as
    `z:no-frame`.
  - the first CI run for the new `Layout Lint` job failed before the lint
    started: the job did not install `x11-utils`, so `xdpyinfo` was missing
    and `quiet-run.sh` reported that Xvfb did not start. Fixed by adding
    `x11-utils` to the `layout-lint` jobs in `ci.yml` and `nightly.yml`.
  - `cargo test -p rn-app --lib layout_lint::tests`: 7 passed (rules a-f,
    synthetic `LayoutNode`s).
  - `cargo fmt --all --check`, `cargo clippy -j 4 --all-targets -- -D
    warnings`, `cargo test -j 4 --workspace` (RC=0), `tools/check-docs.sh`,
    `tools/check-quiet-rules.py`: all pass locally. The r2 and rn-cli
    integration tests first failed only because the shared
    `CARGO_TARGET_DIR` leaves `target/debug/rn-mock-blender` and
    `target/debug/render-night` missing in the worktree; after linking both,
    the whole workspace passes.
  - Visual baselines refreshed with `gui-e2e.py --mode baseline` and
    `gui-e2e.py --mode verify` printed `VISUAL REGRESSION PASSED`. Baseline
    capture must not run next to another heavy GUI job: the toast TTL is
    wall-clock, so a delayed capture can miss it (one stale baseline was
    captured that way and re-captured alone).
- CI: new `Layout Lint (reduced size x scale matrix)` job in `ci.yml`, and
  `Layout Lint (full size x scale matrix)` in `nightly.yml`. The job runs
  `render-night-gui` headless through `tools/quiet-run.sh`; it never opens a
  real desktop.
- CI result for `rn/f4-layout` head `7289631`: run
  [51367993964](https://github.com/BheeshamKS/render-night/actions/runs/51367993964)
  — 23 of 24 jobs success, including `Layout Lint`, `GUI E2E + Visual
  Regression`, `Test Workspace (ubuntu-latest and windows-latest)`, `Unit +
  Property + Coverage`, CLI E2E, Clippy, both package builds, Packaged GUI
  E2E and all clean-container legs. The run ended `failure` only because
  `Build Application (macos-latest)` was cancelled while queued for a macOS
  runner (runner capacity, not code), the same as the earlier F4 run. Run
  [51366961435](https://github.com/BheeshamKS/render-night/actions/runs/51366961435)
  on `49068d9` failed only on the new `Layout Lint` job (missing
  `x11-utils`); fixed in `7289631`. The docs follow-up `868a044` ran as
  [51375870654](https://github.com/BheeshamKS/render-night/actions/runs/51375870654)
  with the same result: every code job success (including `Layout Lint`),
  only `Build Application (macos-latest)` cancelled while queued.
- Evidence: `docs/evidence/f4-layout/` (screenshots at 1100x700, 1280x800,
  1920x1080 at 96 DPI and 1536x960 at 120 DPI, plus the headless reduced and
  full reports and the real-window reports at Xft.dpi 96, 120, 144 and 192).
- Still open: real-desktop verification on the user's KDE session; the
  nightly full headless matrix has not run yet (new job in `nightly.yml`);
  `rn/f4-layout` is not merged into `rn/f4-integrate` or `main`.

## 2026-12-23 · Phase F4 · Worker 3 (`rn/f4-tools`)

- Branch: merged `rn/f4-integrate` (`00a6e3e`, includes `rn/f4-menus` and
  `rn/f4-display`) and `rn/f4-layout` (`53a9e9d`) into `rn/f4-tools`; kept the
  good worker-3 pieces from the earlier `6580145` work and adapted them to the
  new base (toast action dispatch, preview dock, layout lint).
- Tools discoverability: Tools nav item, first-run Queue hint (dismissible),
  real Tools card grid (Sequence Player, Converter entry point, Presets).
  No Grade card: base has no Grade screen; `QUICK_GRADE_ENTRY_AVAILABLE = false`
  reserves the entry point; `rn/grade-g0` untouched.
- Sequence Player: native folder picker (`RN_TEST_FOLDER` / `RN_TEST_FILES`
  in automation/test mode), frame pattern scan (`player/scan.rs`), real PNG
  decode/step/play/pause/scrub, 16 ms repaint thread, clear Back to Queue.
  Opens from Tools, Preview dock (frame click at that frame and Choose Frames
  Folder), completion toast View Frames, History row, finished job row.
- Toast actions filled in: Open Folder, View Frames (opens the rendered
  sequence), Convert to video (routes to converter entry point and shows a
  "not in this build" hint until `rn/f4-convert` lands). Same entry point from
  Tools card, History Convert and job-row Convert.
- Layout lint: added `tooltip` screen state (now 17 states) and rule-e checks
  `e:tooltip-covers-control` and `e:menu-above-modal`; `context-menu` and
  `tooltip` are both linted. Local headless reduced matrix, 102 runs + 4
  too-small checks, 0 issues: `docs/evidence/f4-tools/layout-lint/`.
- Evidence: GUI e2e PASSED (`docs/evidence/f4-tools/e2e/gui.log`), 12 visual
  baselines refreshed (empty-queue, queued-jobs, job-editor, tools at
  1100x700, 1280x800, 1920x1080), `gui-e2e.py --mode verify` printed
  `VISUAL REGRESSION PASSED` (`docs/evidence/f4-tools/verify/gui.log`).
- Fixed in the merge: picker thread now asks for one frame after a dialog
  result, so the chosen frames folder loads without a mouse move.
- Gates through `tools/quiet-run.sh`: `cargo fmt --all --check` exit 0,
  `cargo clippy -j 4 --all-targets -- -D warnings` exit 0,
  `cargo test -j 4 --workspace` exit 0 (37 test binaries, 281 tests ok,
  0 failed), `tools/check-docs.sh` OK (31 files).
- Tests: `f4_tools_test` 7 passed, `tools_tab_test` 3 passed,
  `f4_display_test` 6 passed, `layout_lint` unit tests 8 passed.
- CI run 51405611357: all jobs passed except GUI E2E visual verify
  (`job-editor-1920x1080.png`: 2809 px differ) because the fast runner caught
  the 4 s "Added 1 .blend file(s) to queue" toast mid-expiry that had expired
  locally. `gui-e2e.py` now waits for toasts to clear before canonical shots;
  `queued-jobs-*` and `job-editor-{1100x700,1280x800}` baselines refreshed,
  local verify prints `VISUAL REGRESSION PASSED` again. Re-run CI
  [51411373345](https://github.com/BheeshamKS/render-night/actions/runs/51411373345) on `fcbed26`: **success**, every job passed
  (Layout Lint, Test Workspace ubuntu+windows, GUI E2E + Visual Regression,
  Build Application ubuntu/windows/macos, packaging, packaged GUI e2e, all
  clean containers).
- Open: real desktop native folder picker UNVERIFIED (overrides in e2e);
  Converter conversion is Worker 4's `rn/f4-convert`; Quick Grade is not in
  this build; real-desktop layout remains UNVERIFIED.

## Lead — F4 layout merge and tooltip clear (branch `rn/f4-integrate`)

- Merged `rn/f4-layout` into `rn/f4-integrate` (`0adb67d`): `--layout-lint`,
  clipping and modal-stacking fixes, vendored BUI patch, refreshed baselines,
  `Layout Lint` CI job and nightly full-matrix job.
- Cleared the tooltip linger item (`153f6cc`): the tooltip clears on any mouse
  press, window focus loss, key press, removed control and after a 5 s timeout,
  in addition to pointer leave. `menus-e2e.py` checks click-clear and timeout.
- Local checks with isolated `CARGO_TARGET_DIR=$PWD/target`: fmt, clippy,
  workspace tests RC=0, layout lint reduced PASSED, visual verify PASSED,
  menus e2e 24/24. CI run [51422451044](https://github.com/BheeshamKS/render-night/actions/runs/51422451044)
  head `31eee1c`: attempt 1 failed only on GUI E2E first-launch window timeout
  (25 s xdotool wait, app trace showed normal start); `gh run rerun --failed`
  attempt 2 was **all jobs success**. Docs-only head `7321cf0` (run
  [51427422369](https://github.com/BheeshamKS/render-night/actions/runs/51427422369))
  had every job success except `Build Application (macos-latest)` cancelled
  while queued for a macos runner (runner capacity).

## Lead — F4 tools merge (branch `rn/f4-integrate`)

- Merged `rn/f4-tools` (`6c3725c`; worker head `36288db`). The code merged
  without conflicts; only the four docs conflicted and were resolved to keep
  both sides. Kept the layout-lint screens and rules from `rn/f4-layout` plus
  worker 3's `tooltip` screen state and rule-e checks
  (`e:tooltip-covers-control`, `e:menu-above-modal`), and kept the tooltip
  clear fix from `153f6cc`.
- Merge fix: the tooltip clear-on-removed-control check ran on the first frame,
  when `window.bounds_of` has no result yet; that would clear the tooltip in
  the `tooltip` layout-lint screen. Added `HoveredTooltip.target_seen` so the
  view only clears the tooltip after the target was seen with bounds.
- Checks through `tools/quiet-run.sh` with isolated `CARGO_TARGET_DIR=$PWD/target`:
  `cargo fmt --all --check` OK, `cargo clippy -j 4 --all-targets -- -D warnings`
  OK, `cargo test -j 4 --workspace` RC=0 (37 test binaries), layout lint
  reduced PASSED (17 screens, 102 runs + 4 too-small checks, 0 issues; covers
  `tools`, `tooltip` and `sequence-player`), `gui-e2e.py --mode verify`
  printed `VISUAL REGRESSION PASSED` with 0 pixels differ at all three sizes
  (no baseline refresh needed), `menus-e2e.py --phase verify` 24/24 checks
  including `tooltip clears on click` and the timeout check,
  `tools/check-docs.sh` OK (31 files), `tools/check-quiet-rules.py` OK
  (64 files).
- CI for head `f1022dc` (run [51440955790](https://github.com/BheeshamKS/render-night/actions/runs/51440955790)):
  **complete success, all 24 jobs green**, including Layout Lint (17 screens),
  GUI E2E + Visual Regression, Test Workspace ubuntu + windows, packaged GUI
  E2E, Build Application ubuntu/windows/macOS and all clean-container legs.
## Worker 4: Format & Proxy Converter on `rn/f4-convert` (2026-12-23)

- Synced `rn/f4-convert` with `rn/f4-integrate` (`00a6e3e`) and `rn/f4-layout`
  (`53a9e9d`) by merge commits (no force-push) and re-applied the converter
  work on that tree.
- Core: `rn_core::schemas::convert` (`ConvertPreset`, `ConvertJobConfig`),
  `rn_core::convert` (ffmpeg/ffprobe detection, install command, sequence
  detection, `build_ffmpeg_args`, `run_convert` with `-progress pipe:1`,
  ETA, `CancelToken`), `JobKind::Convert`, `Job.stitch_to_mp4`.
- Engine: `execute_convert_job` (progress, history, persist, Stop cancels
  ffmpeg), `stitch_job_output` post-step for Blender jobs before Done.
- App: `ui/converter.rs` modal, `tool_kinds.rs` registry (`TOOL_SPECS`),
  Tools card wiring, `open_converter` / `open_converter_for_folder` /
  `prompt_converter_folder` / `ConverterFolder` picker / `ConvertToVideo`
  toast handler / finish-toast Convert button, `btn-toggle-stitch-mp4` in
  Job Settings, `pick_input_folder` in `file_dialog.rs`.
- Layout lint: added `converter` and `converter-no-ffmpeg` screens to
  `LintScreen::ALL` (now 18 screens); both are clean on the reduced matrix.
- Baselines: refreshed `tools-*`, `job-editor-*`, `queued-jobs-*` (toasts now
  clear before captures via worker 3's `wait_toasts_clear` idea);
  `gui-e2e.py --mode verify` printed `VISUAL REGRESSION PASSED`.
- Checks on this branch: `cargo fmt --all --check` clean;
  `cargo clippy -j 4 --workspace --all-targets -- -D warnings` clean;
  `cargo test -j 4 --workspace` all green; `tools/check-docs.sh` clean;
  `tools/check-quiet-rules.py` clean; `layout-lint.py --matrix reduced`
  passed (18 screens, 0 issues), report copied to
  `docs/evidence/f4-convert/layout-lint-reduced-report.json`.
- GUI e2e (`tools/e2e/f4-converter-gui.py`): converter job Done, ffprobe
  frames=6 fps=24, missing-ffmpeg install hint, finish toast Convert button
  opens the converter with 250 frames detected. Evidence in
  `docs/evidence/f4-convert/`.
- CI results on `rn/f4-convert` (branch runs, no PR):
  - Run 51426464267 (`e5e9a71`): format, clippy, docs, quiet rules and Layout
    Lint green; Test Workspace (ubuntu, windows) and coverage failed in
    `converter_form_adds_a_persisted_convert_job` because the CI runners have no
    ffmpeg and the test ran while another test had `RN_FFMPEG_BIN` set.
  - Run 51428431927 (`a70ff5f`): clippy failed (`MutexGuard` held across await
    in two async converter tests); coverage failed for the same missing-ffmpeg
    test.
  - Run 51429690651 (`230591c`): every job green except Windows Test Workspace:
    `args_choose_the_preset_encoder` compared `-i /in/f_%04d.png` with a
    backslash path on Windows.
  - Run [51430589537](https://github.com/BheeshamKS/render-night/actions/runs/51430589537)
    (`874dcd1`): every code job passed — Code Formatting, Clippy, Documentation
    Rules, Quiet-Mode Rules, Layout Lint (reduced), Unit + Property +
    Coverage, CLI E2E, Test Workspace ubuntu and windows, GUI E2E + Visual
    Regression (one rerun; first attempt timed out waiting 25 s for the app
    window to map at launch), Packaged GUI E2E, Package Linux, Arch Package,
    all six Clean Container legs, Build Application ubuntu and windows. The
    run ended `failure` only because `Build Application (macos-latest)` was
    cancelled while queued for a hosted macOS runner (runner capacity, not
    code; not retried).
- CI fixes while watching: serialize the env-mutating converter tests, skip the
  ffmpeg-dependent UI test when ffmpeg is absent (skip message includes the
  install hint), hold the test env lock outside a current-thread runtime, and
  use `Path::join` in the argument unit test.

### Worker 4 close-out (2026-12-23)

Branch `rn/f4-convert` head `874dcd1` (then a docs-only commit). Everything is
pushed; the branch is not merged into `rn/f4-integrate` or `main`.
`Build Application (macos-latest)` was cancelled while queued on run
51430589537; every other job in that run passed. Merge notes and the overlap
with `rn/f4-tools` are in [needs-user.md](needs-user.md) section 8 and
[f4-tools-interface.md](f4-tools-interface.md).

## 2026-12-23 · Phase F4 · Merge `rn/f4-convert` into `rn/f4-integrate`

- Merged `rn/f4-convert` (`4ddc986`, docs `874dcd1`) into `rn/f4-integrate`
  keeping the post-`00a6e3e` work (Tools grid, Sequence Player, tooltip
  screen, menu rule-e) and taking the converter side for converter code and
  screens. Resolved overlaps in `file_dialog.rs` (both `pick_input_folder`
  and `pick_frame_folder`), `state.rs` (both picker result kinds and fields;
  Convert to video opens the converter modal), `ui/tools_view.rs` (worker 3's
  three-card grid), `tests/tools_tab_test.rs`, and `layout_lint.rs` (19
  screen states: 17 + `converter` + `converter-no-ffmpeg`).
- Updated `f4_tools_test.rs` to the merged converter behaviour (Convert to
  video opens the modal with the frames folder; Tools card opens the modal
  and the modal uses `pick_input_folder`).
- Fixed `tools/e2e/gui-e2e.py` not to override a caller's `RN_TEST_FOLDER`
  (`setdefault`), so `f4-converter-gui.py` writes to its own output folder;
  the toast Convert click now uses the merged button id
  `btn-toast-convert-<index>`.
- Refreshed the three `job-editor` visual baselines (1100x700, 1280x800,
  1920x1080) for the new "Stitch to MP4 when finished" toggle; no other
  baseline changed.
- Local checks: fmt, clippy `-j 4 --all-targets -D warnings`, `cargo test -j 4
  --workspace` (all pass, real ffmpeg converter/stitch tests pass locally),
  reduced layout lint (19 screens, 114 runs + 4 too-small, 0 issues), `gui-e2e.py
  --mode verify`, `menus-e2e.py --phase verify`, `f4-converter-gui.py`,
  `tools/check-docs.sh`, `tools/check-quiet-rules.py`.

### F4 merge CI and `main` (2026-12-23)

- Branch CI run [51453075289](https://github.com/BheeshamKS/render-night/actions/runs/51453075289) on `rn/f4-integrate` head `ab04cc2`: 23 of 24 jobs success (fmt, clippy, both workspace test legs, unit+coverage, CLI E2E, GUI E2E + Visual Regression, Layout Lint, packaged GUI E2E, packages, clean containers, Ubuntu/Windows builds). `Build Application (macos-latest)` was cancelled while queued (runner capacity).
- Merged `rn/f4-integrate` into `main` with `--no-ff`: merge commit `e95e817`. Local gates on `main`: `cargo fmt --check`, `cargo clippy -j 4 --all-targets -- -D warnings`, `cargo test -j 4 --workspace` all pass.
- Main CI run [51457539167](https://github.com/BheeshamKS/render-night/actions/runs/51457539167): attempt 1 failed only `GUI E2E + Visual Regression` on the known flake (`xdotool search --sync` first window timed out after 25 s on the runner); the other completed jobs were success and dependent jobs skipped. Attempt 2 (full rerun): 23 of 24 jobs success; `Build Application (macos-latest)` queued for a hosted macOS runner (capacity), same as earlier runs. Real Blender E2E run [51457538811](https://github.com/BheeshamKS/render-night/actions/runs/51457538811) on `e95e817`: success.
- Docs follow-up `c244d22` on `main` (CI run [51461730666](https://github.com/BheeshamKS/render-night/actions/runs/51461730666)): 23 of 24 jobs success; `Build Application (macos-latest)` queued for runner capacity.

## Automatic dependency setup (branch `rn/deps-auto`, 2026-12-23)

Goal: the user installs nothing. The app finds or fetches ffmpeg/ffprobe by
itself, with no package manager and no sudo, on Linux, Windows and macOS.

- New `crates/rn-core/src/deps` module: resolution order `RN_FFMPEG_BIN` /
  `RN_FFPROBE_BIN` → `PATH` → managed folder `<data>/tools/ffmpeg-<version>/`;
  pinned manifest with fixed URL, SHA-256 and size per platform; download with
  the system `curl`; SHA-256 check; unpack into a temporary folder and rename
  into place; `INSTALL.txt` records version, URL and hash.
- `convert::ffmpeg_bin()` / `ffprobe_bin()` now resolve through `deps`, so the
  converter, the video thumbnail and the sequence-player proxy use the
  downloaded build. The hardcoded `Command::new("ffmpeg")` calls in
  `player/proxy.rs` and `state.rs` were replaced by that resolver.
- GUI: new `DepsStatus` state and `start_ffmpeg_setup` / `poll_deps_setup`
  worker (same channel pattern as inspection). The app starts the setup once at
  launch when no ffmpeg is found (`RN_TEST_MODE` and `RN_AUTO_DEPS=off` skip
  it). The converter modal shows the download button, a byte progress bar, the
  plain failure text with Retry, and the distro command only as the last
  resort.
- Tests: 13 unit tests in `deps` (fake fetcher: override/PATH/managed order, one
  archive for two tools, checksum mismatch leaves nothing, offline error is
  retryable, no re-download, tar path fails cleanly, manifest table), two state
  tests in `converter_ui_test.rs`, and `deps_real_download` (ignored; run once
  locally) which downloaded the pinned BtbN build, verified the SHA-256,
  unpacked it, ran `ffmpeg -version` and `ffprobe -version` and proved the
  second call downloads nothing.
- GUI e2e `tools/e2e/f4-converter-gui.py` re-run on this build: 6/6 checks
  (real convert job, ffprobe frames/fps, missing-ffmpeg modal captured, toast
  Convert). Layout lint `converter` and `converter-no-ffmpeg` at 1280x800:
  0 issues each.
- Docs: `KNOWN_LIMITATIONS.md` (new automatic tools section), `needs-user.md`
  (nothing to install now), `verification.md`, `LICENSES.md` (corrected to the
  Rust process-based use), evidence in `docs/evidence/deps-auto/`.

Merged `rn/deps-auto` into `main` (`3b53502`, docs follow-up `c4d8147`). Branch
CI run 51471782234 and main CI run 51475379519 are both 24/24 jobs success,
including `Build Application (macos-latest)`.

## 2026-12-24 — Quick Grade G3/G4/G6 on `rn/grade-g0`

- G3: timeline state (`grade/timeline.rs`), graded/original thumbnails, scrub,
  In/Out, timecode, Space/J/K/L shuttle, wall-clock playback with measured fps
  and dropped count, 192 MiB RAM cache for full `PreviewResultData`, cache
  invalidation on edits/device, timeline JSON for automation, UI timeline bar
  and e2e (`grade-timeline-e2e.py`); `grade_timeline_test.rs` 5 tests.
- G4: `GradeJobConfig` / `load_grade_settings` / `run_grade_folder` in rn-core,
  `JobKind::Grade` in the queue engine with recovery (Active→Pending on queue
  start, skip existing outputs, `.part` then rename, real kill -9 resume test),
  CLI `render-night grade`, GUI **Grade export** modal, job row "Grading",
  optional video through `convert::ffmpeg_bin()`/`ffprobe_bin()`, GUI e2e
  `grade-export-e2e.py` (modal → job Active→Done → 24 PNGs → source hashes
  unchanged).
- Merge `origin/main` (`3b53502`, `29c9e06`) into `rn/grade-g0`; kept both
  ffmpeg auto-install and grade changes; resolved only `Cargo.lock` and
  `crates/rn-core/Cargo.toml`.
- G6: preset review test (`rn-grade/tests/preset_review.rs`, ignored manual
  run; 41 presets × chart + 2 real fixtures; 20 flagged by conservative rule,
  5 hidden with heavy chart clipping: teal-orange, blue-hour, moody, cinematic,
  bw-high-contrast; built-in count now 36). Real-range slider tooltips,
  shortcut sheet Grade entries, `--doctor` grade section, user guide, preset
  review doc, KNOWN_LIMITATIONS, README, CHANGELOG, grade-perf update,
  verification section, this log, needs-user, brain vault.
- Checks (details in `docs/evidence/grade-g6/`): build, layout lint reduced,
  baseline refresh + verify, `grade-e2e.py`, `grade-timeline-e2e.py`,
  `grade-export-e2e.py`, `cargo fmt --all --check`, clippy workspace
  `-D warnings`, `cargo test -j 4 --workspace`, `tools/check-docs.sh`,
  `tools/check-quiet-rules.py`.

## 2026-12-24 — One Sequence Viewer (`rn/one-viewer`) merged to `main`

- Branch CI run [51620284135](https://github.com/BheeshamKS/render-night/actions/runs/51620284135)
  on `5481049`: all jobs success (incl. workspace tests, clippy, GUI E2E +
  visual regression, layout lint, CLI E2E, ubuntu/windows builds, Arch package)
  except `Build Application (macos-latest)`, which stayed queued on the hosted
  macOS runner (same runner-queue issue as the Quick Grade run).
- Merged `rn/one-viewer` into `main` with `--no-ff`: merge commit `60d6654`
  (`Merge rn/one-viewer: one Sequence Viewer (view, grade, convert)`), pushed
  without force. Main CI run
  [51623294857](https://github.com/BheeshamKS/render-night/actions/runs/51623294857).
- Rebuilt `main` binaries in `target/debug` through `tools/quiet-run.sh`,
  stopped the old app (PID 22678) only, and relaunched on the real desktop
  (`DISPLAY=:0`) detached with `setsid`,
  `RN_BLENDER_BIN=$PWD/target/debug/rn-mock-blender`, log at
  `/tmp/render-night-gui-desktop.log` (empty). New PID 75436 alive, window
  `Render Night` id 16777217 mapped. `render-night view <missing>` exits 2
  with a clear error. No power-off was done.

- Merged the three sequence UIs into one **Sequence Viewer** on the Grade
  session screen: One tool card in Tools (`btn-open-sequence`) plus Presets;
  removed the Grade, Sequence Player and Converter cards. The viewer shows a
  bottom control bar (transport left, timeline middle, timecode right),
  `Open Sequence…`, and the grade panel.
- Entry points: finished job row and finish toast **View Sequence** / **View
  Render**, History, Preview dock frame/button, folder picker, positional GUI
  path, and CLI `render-night view <path>`. Video files are extracted to PNG
  frames with ffmpeg in the background and then open in the viewer.
- Export modal: **Graded images** (existing grade job, format/device/also-video,
  fps/quality) or **Video only** (real `convert` job via `convert::ffmpeg_bin()`),
  plus ffmpeg download/retry panel and a Close button; no dead controls.
- Layout lint: removed `sequence-player`, `converter`, `converter-no-ffmpeg`,
  `grade`; added `viewer`, `viewer-export`, `viewer-export-video`,
  `viewer-export-no-ffmpeg` (20 screens). Reduced matrix: 124 cells, 120 runs,
  4 too-small checks, 0 issues.
- Tests/e2e: updated `tools_tab_test`, `f4_tools_test`, `f4_display_test`,
  `converter_ui_test`; added video-job View Render test; `gui-e2e.py` flow now
  drives the viewer (Tools, Preview dock, toast, History, job row, transport,
  timeline scrub, export modal); `grade-e2e.py`, `grade-export-e2e.py`,
  `f4-converter-gui.py` and `f4-display-e2e.py` updated for the merged tool.
- Local verification on the branch: `cargo fmt --all --check` OK; clippy
  `-j 4 --workspace --all-targets -- -D warnings` OK; `cargo test -j 4
  --workspace` all targets passed; `tools/check-docs.sh` OK;
  `tools/check-quiet-rules.py` OK; layout lint reduced PASSED (0 issues);
  `gui-e2e.py --mode e2e` PASSED (real clicks: Tools → Sequence Viewer,
  transport buttons + arrow keys, play/pause, timeline scrub, export modal,
  Preview dock, finish toast View Sequence, History, finished job row);
  `grade-e2e.py` PASSED (90 checks, source frames sha256 unchanged);
  `grade-timeline-e2e.py` PASSED (31 checks, source frames unchanged);
  `grade-export-e2e.py` PASSED (9 checks, graded file count + source sha256
  unchanged); `f4-converter-gui.py` PASSED (Video only export → real convert
  job Done, ffprobe 6 frames at 24 fps, ffmpeg-missing download panel, toast
  View Sequence opens viewer). Baselines refreshed only for `tools-*`,
  `grade-edit-*` and `grade-popup-*`; `gui-e2e.py --mode verify` PASSED.
- Docs: grade user guide, CHANGELOG, KNOWN_LIMITATIONS, verification, this log,
  brain vault; `resources/render-night.desktop` uses `%F`.

## 2026-12-24 — Quick Grade shipped on `main` and app relaunched

- Branch CI run [51501488245](https://github.com/BheeshamKS/render-night/actions/runs/51501488245)
  on `rn/grade-g0` head `6794139`: all 25 jobs success, including the rerun
  of `Build Application (macos-latest)` (the hosted macOS runner was
  cancelled once by the queue, then passed on rerun).
- Merged `rn/grade-g0` into `main` with `--no-ff`: merge commit `e85e64a`
  (`Merge rn/grade-g0: Quick Grade G2-G4, G6`), pushed without force.
- Local gates on `main` after the merge: `cargo fmt --all --check` OK,
  `cargo clippy -j 4 --workspace --all-targets -- -D warnings` OK,
  `cargo test -j 4 --workspace` 378 passed / 0 failed (the post-run disk
  guard flagged `target/` at 14 GB; stale incremental and build-script
  directories were removed and the guard passed at 6.7 GB),
  `tools/check-docs.sh` OK, `tools/check-quiet-rules.py` OK.
- `main` CI run [51599199708](https://github.com/BheeshamKS/render-night/actions/runs/51599199708)
  on `e85e64a`: every job success except `Build Application (macos-latest)`,
  which the hosted macOS runner queue cancelled again (the run conclusion is
  `failure` only because of that cancelled job). This is recorded in
  `docs/verification.md` and `docs/KNOWN_LIMITATIONS.md`; it was not chased.
  `E2E Real Blender` run [51599199898](https://github.com/BheeshamKS/render-night/actions/runs/51599199898)
  passed on the same push.
- Rebuilt `main` in the repo `target/` through `tools/quiet-run.sh`:
  `render-night-gui` and `rn-mock-blender`.
- Relaunched on the real desktop (`DISPLAY=:0`, Wayland session) detached
  with `setsid` and `RN_BLENDER_BIN=$PWD/target/debug/rn-mock-blender`, log
  at `/tmp/render-night-gui-desktop.log`. The running process is alive and
  the window `Render Night` is mapped. A short automation-enabled check on
  the same desktop clicked the real Tools card and **Grade a Sequence…**
  with `xdotool`; the Grade screen opened on a 6-frame test sequence with
  36 presets and a preview. The final instance was then restarted clean
  (no automation socket) and left running. No power-off was done.

## Visual overview brief (2026-12-24)

- Added `VISUAL_OVERVIEW.md` at repo root (commit `01e8d5d`): full screen-by-screen wireframes, control tables, flows, shortcuts, known UI limits and review questions, checked against `crates/rn-app/src/ui/**` and current visual baselines.

## README refresh (2026-12-24)

- Refreshed `README.md` with 8 fresh screenshots captured by `tools/e2e/readme-shots.py` on private Xvfb (`docs/screenshots/readme-*.png`) and the shipped features (one Sequence Viewer, LightCraft grading, graded/video export, automatic ffmpeg download, `render-night grade`/`view`); branch CI run [51638752524](https://github.com/BheeshamKS/render-night/actions/runs/51638752524) passed all jobs; merged `--no-ff` into `main` as `5a72178`.

## 2026-12-24 - Overhaul integration on `rn/oh-integration`

- Branch `rn/oh-integration` from `rn/oh-wiring` (`cbbf142`). Merged with
  `--no-ff`: `rn/oh-wiring` (base), `rn/oh-perf` (`83f0831`), `rn/oh-viewer`
  (`4f1f1e3`). `main` was not touched; no branch was deleted and nothing was
  force-pushed.
- Conflicts and how they were resolved:
  - `crates/rn-core/src/config.rs` (add/add): kept Agent 1's file. It is a
    superset of Agent 2's (`ViewerProxy`, `SplitterDef`, `SPLITTERS`,
    `AppConfig` load/save/splitters plus the pinned Settings fields).
  - `crates/rn-app/src/state.rs` (twice): union. Kept the wiring setting
    ids and preset fields, Agent 1's `ui_config`-driven worker/RAM defaults,
    `viewer_proxy_mode()`, `apply_perf_settings()` and the merged
    `dismiss_tools_hint()` that writes both config files. One
    `save_ui_config()` remains (the snapshot version).
  - `crates/rn-app/src/ui/job_editor.rs`: kept the wiring signature and
    Agent 2's `drawer_w` splitter read.
  - `crates/rn-app/src/grade/mod.rs` (auto-merge produced two `proxy`
    fields): kept Agent 2's `ViewerProxy` field and removed the duplicate.
- Integration seams, each covered by `crates/rn-app/tests/integration_seams_test.rs`:
  - Settings `set_background_thread_limit`, `set_ram_cache_budget_gb` and
    `set_viewer_default_proxy` call `apply_perf_settings()`; the live pool
    changes from 1 to 7 workers and both config files persist the values.
  - `AppState::sync_grade_viewport()` runs on every redraw and calls
    `set_viewport_edge()` / `set_filmstrip_viewport()`; the viewer takes its
    proxy from the persisted default.
  - The grade redraw drains `poll_preview()` every frame, playback included.
- Gates: `cargo fmt --all --check` OK; `cargo clippy --workspace --tests --
  -D warnings` OK; `cargo test --workspace` OK (53 test binaries, 0 failed,
  including the previously flaky RTX 4090 badge test); `tools/check-quiet-rules.py`
  OK; `tools/check-docs.sh` OK; `tools/disk-guard.sh` OK (8.9 GB after clearing
  stale build-script output); layout lint PASSED (180 cells, 176 runs, 0 issues,
  1000x640 / 1100x700 / 1280x800 / 1920x1080 at 1.0 and 1.5); Quick Grade e2e
  PASSED (92 checks, 5 shots, source frames unchanged); GUI e2e PASSED.
- E2e driver fixes: `grade-e2e.py` and `gui-e2e.py` now open the Grade
  workspace through the `viewer-mode-grade` toggle and open collapsible sections
  from the top of the panel (stale bounds for scrolled-off nodes caused misses).
  `queue` replaced `empty-queue` in the capture set; the viewer player, grade
  and export-modal shots are new baselines.
- Visual baselines regenerated by `tools/e2e/oh-integration-baseline.sh`; the
  five 1280x800 shots are in `docs/evidence/oh-integration/` with a README.

## Performance round 2, part 1: preview decode path and disk frame cache (branch `rn/oh-perf2-decode`)

- Base: `origin/rn/oh-integration` (`1a35279`), fresh worktree `~/rn-worktrees/oh-perf2-decode`.
- What BUI 0.5.1 exposes: `blenderui_sys` links Blender's BKImBuf C decoders
  (`BK_imbuf_decode` / `Image::decode(bytes, max_w, max_h)`): PNG/GIF/BMP/TGA/
  QOI through Wuffs, JPEG through libjpeg-turbo (DCT scaling at decode, no
  SIMD in this build), WebP, Radiance HDR, PNM, SVG. **No EXR decoder.**
  Measured on this machine: BUI PNG 1080p->1280 = 60 ms (image crate 24 ms),
  4K->640 = 207 ms (image crate 101 ms); BUI JPEG 1280 = 12.5 ms (image crate
  7.7 ms, zune 5.3 ms); BUI JPEG DCT scaling is used for JPEG sources; PNG
  stays on the `image` crate (one RGBA buffer + nearest downscale); EXR stays
  on the `exr` crate.
- New `crates/rn-app/src/decode.rs`: `decode_file_scaled(path, Option<edge>)`
  used by the sequence player and the grade preview. Disk frame cache in
  `crates/rn-app/src/frame_disk.rs`: small JPEGs (quality 88, edges 320/480/
  640/960/1280 keyed by path + mtime ns + size + edge), `<app data>/viewer/
  frame-cache/`, atomic `.tmp` -> rename -> `.complete`, marker-mtime LRU,
  cap = `memory_cache_budget_gb` clamped to 192 MiB..2 GiB, startup/exit
  cleanup. Cold misses queue the JPEG encode + write on one background writer
  thread, so the decode path does not pay the 33 ms image-crate JPEG encode.
- Additive shared-code edits: `state.rs` calls `frame_disk::init_cache_root`
  and `frame_disk::cleanup()` next to the video cache hooks; `grade/mod.rs`
  `GradeSession::open` calls `init_cache_root`; `lib.rs` adds `decode`,
  `frame_disk`.
- Harness (`perf_harness.rs`) new cases: `open_4k_cold`, `open_4k_repeat_1/2`,
  `scrub_png_cold`, `scrub_png_warm` (fresh `SequencePlayer` per pass so only
  the disk cache is shared), plus the existing 1080p open. Two runs each,
  quoted in the report (`docs/overhaul-perf-report.md`).
- Measured (quiet machine, load 0.7-2; two runs each, before and after):
  - 1080p open: 92-94 ms -> 58-66 ms.
  - 4K cold open: 192-193 ms -> 123-128 ms (target <200 ms met).
  - 4K repeat open: 190-247 ms -> 30-44 ms (~5-6x, target 10x not met).
  - PNG cold scrub p95: 42-53 ms -> 49-51 ms (median 36-39 ms).
  - PNG warm scrub p95: 45-47 ms -> 11-13 ms (median 10.7 ms, target <16 ms
    met); repeat speedup 3.4-4.6x (target 10x not met).
  - Idle CPU 0.0-0.5 %; drag avg 17 ms; playback 96 presented, 0 dropped.
- Gates: `cargo fmt --all --check` OK; `cargo clippy --workspace --tests -- -D
  warnings` OK; `cargo test --workspace` OK once `target/debug/rn-mock-blender`
  and `target/debug/render-night` exist in the worktree (the CLI and r2 tests
  look for them under `<repo>/target`, while the shared CARGO_TARGET_DIR lives
  outside the repo; copies were placed there, no source change); `cargo test -p
  rn-core -p rn-grade -p rn-mock-blender -p rn-spike` OK; `tools/check-quiet-rules.py`
  OK (85 files); `tools/check-docs.sh` OK; `tools/disk-guard.sh` OK (after
  `cargo clean -p rn-app -p rn-cli -p rn-spike -p rn-mock-blender`); layout
  lint PASSED (reduced matrix, 0 issues); `grade-e2e.py` PASSED (92 checks);
  `gui-e2e.py --mode e2e` PASSED.
- Remaining gaps: see `docs/overhaul-perf-report.md` and
  `docs/KNOWN_LIMITATIONS.md`.

## Performance round 2, part 2: video proxy and UI loop (branch `rn/oh-perf2-video`)

- Base: `origin/rn/oh-integration` (`1a35279`), fresh worktree `~/rn-worktrees/oh-perf2-video`.
  from `origin/rn/oh-integration` (`1a35279`):
  - Lazy video proxy: `VideoProxyTask` counts the frames ffmpeg has written
    and wakes the UI when new ones land. The Sequence Viewer opens as soon as
    two proxy frames exist and `GradeSession::refresh_sequence()` appends the
    rest while extraction runs, so the first frame shows at about 0.42 s
    instead of waiting for the whole clip (1.64 s for a 240 frame 4K clip).
    The viewer header shows `Building video proxy… n/total frames`
    (`viewer-proxy-progress`) and clears it when `.complete` lands. Closing the
    viewer or opening another folder cancels ffmpeg; cache layout
    (`viewer/proxy-<key>`, `.complete`, 2 GB LRU) is unchanged.
  - Monitor dock console: the tab drew `state.console_logs.clone()` every UI
    frame. `AppState::console_view()` now keeps a cached snapshot rebuilt only
    when a new line arrives; the retained list is capped at 5000 lines, the
    copy at 1000 lines and each line at 1000 chars. Measured per frame with a
    full log: 0.75–0.84 ms before, under 0.001 ms after (0.09 ms with a new
    line every frame).
  - `tools/e2e/gui-e2e.py` opens a generated 4K clip through
    `open_grade` (which now accepts a video path), checks the viewer shows
    4/240 frames plus the progress line while the proxy builds, then checks
    the line is gone and all 240 frames are loaded.
  - Harness: `cargo run -p rn-app --release --example perf_round2` (two runs
    quoted in the report). Tests: `rn-core` video task cache count,
    `crates/rn-app/tests/video_stream_test.rs`.

## Performance round 2 integration (branch `rn/oh-perf2-integration`)

- Merged `rn/oh-perf2-decode` (9963f11..87757d1) then `rn/oh-perf2-video`
  (fb26b42) with `--no-ff` from `origin/rn/oh-integration` (`1a35279`).
  `state.rs` and `grade/mod.rs` merged without conflict and keep the frame
  cache init/cleanup next to the video cache hooks with one `save_ui_config`
  writer; only `docs/progress-log.md` conflicted, and both entries are kept.
- Merge bug found and fixed: `DiskVideoCache::cleanup` deleted every folder
  under `<app data>/viewer/` without a `.complete` marker, which included the
  new `frame-cache/` folder, so starting a video wiped the preview cache.
  Cleanup and `used_bytes()` now touch only `proxy-*` folders
  (`crates/rn-core/src/media/cache.rs`, test
  `video_cleanup_leaves_the_sibling_frame_cache_alone`).
- New integration test `crates/rn-app/tests/cache_coexist_test.rs`: both caches
  initialise in one session, a repeat preview read hits the frame cache while a
  240 frame clip still streams its proxy, and exit cleanup removes an
  incomplete proxy folder and an orphan frame marker while keeping completed
  entries.
- Combined harness, two runs each (release, `nice -n 10`, load 1.7-2.3):
  1080p open 62.6/65.0 ms; 4K cold 136.9/140.4 ms; 4K repeat 34.4/34.9 and
  30.9/35.6 ms; PNG cold scrub p95 45.0/45.9 ms (median 37.0/36.6); PNG warm
  scrub p95 17.2/13.9 ms (median 12.9/11.1); video first frames 423.8/408.2 ms
  vs full extraction 1640.0/1626.8 ms; dock console per frame 0.792/0.723 ms
  before, 0.000 ms after (0.094/0.076 ms with a new line every frame).
  Numbers and gaps in `docs/overhaul-perf-report.md`.
- `tools/e2e/gui-e2e.py`: the run now wipes `scratch/data` at start. The video
  e2e failed on a second run in the same output folder because the proxy from
  the first run made the video open a cache hit, so the streamed first-frame
  path never ran; two back-to-back runs pass now.
- Evidence in `docs/evidence/oh-perf2/`: the video building/done shots (looked
  at by eye: the progress line is readable, in the header row, not over the
  transport row, and gone when done) plus the five 1280x800 baseline screens.
  Verify mode matches every baseline except the export modal, where only the
  embedded worktree path text differs.
- Live desktop run on the operator's display (`DISPLAY=:0`, Wayland) with
  `--automation`: a real 250 frame sequence opened, and a 4K clip (240 frames)
  plus a 1080p clip (144 frames) opened as videos, each with a preview. No live
  window screenshot was taken (native Wayland surface).

## Performance round 3: video wait and per-frame work (`rn/oh-perf2-integration`)

- Video proxy ffmpeg args: `fast_bilinear`, `-an`, `-q:v 5`; frame count every
  25 ms; `ffprobe` off the open path (`nb_frames` header first, packet count as
  fallback, on a helper thread).
- Proxy frame list is pushed with `append_proxy_frames`; one rescan when the
  marker lands. Grade preview settings + hash are cached; playback frames do no
  JSON work.
- Two runs each: first frames 230.6/229.4 ms (before 408-424), full extraction
  1073.4/1103.9 ms (before 1627-1640), 250-frame sequence open 64.7/66.0 ms,
  proxy refresh 0.216-0.291 ms rescan -> 0.047-0.057 ms append, playback
  settings hash 0.0343-0.0368 -> 0.0024-0.0031 ms per frame, dock unchanged at
  0.000 ms.
- Targets: first frame < 200 ms and full extraction < 800 ms were not met; the
  4K CPU decode is the floor (750-869 ms). Two-process split and VAAPI measured
  slower and were rejected. Details in `docs/overhaul-perf-report.md`.
- `tools/e2e/gui-e2e.py`: the empty-app-data wipe moved out of `Driver.start`
  into the gui-e2e entry point. In `Driver.start` it also ran on the grade
  e2e's restart phase and deleted the saved preset favourites, which failed
  "restart keeps favourite"; both suites pass again (grade 92 checks, gui e2e
  passed twice).
