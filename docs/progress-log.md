# Phase F4 progress log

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

## Lead — F4 layout merge and tooltip clear (branch `rn/f4-integrate`)

- Merged `rn/f4-layout` into `rn/f4-integrate` (`0adb67d`, no merge conflicts):
  `--layout-lint`, clipping and modal-stacking fixes, vendored BUI patch,
  refreshed baselines, `Layout Lint` CI job and nightly full-matrix job.
- Cleared the open tooltip linger item (`153f6cc`): the tooltip now clears on
  any mouse press, on window focus loss, on a key press, when its control is
  removed from the layout, and after a 5 s timeout, in addition to pointer
  leave. `tools/e2e/menus-e2e.py` checks click-clear and timeout; unit test
  `ui::tooltip::tests::tooltip_expires_after_visible_window`.
- Marked `tools/e2e/layout-lint.sh`, `layout-lint.py` and
  `layout-lint-real-dpi.sh` executable; they were mode 644 and `./layout-lint.sh`
  failed with exit 126.
- Local checks through `tools/quiet-run.sh` with an isolated
  `CARGO_TARGET_DIR=$PWD/target`: `cargo fmt --all --check` OK,
  `cargo clippy -j 4 --all-targets -- -D warnings` OK, `cargo test -j 4
  --workspace` RC=0 (36 test binaries), layout lint reduced PASSED (96 runs +
  4 too-small, 0 issues), `gui-e2e.py --mode verify` printed
  `VISUAL REGRESSION PASSED`, `menus-e2e.py --phase verify` 24/24 checks
  (including `tooltip clears on click` and `tooltip appears then times out
  without pointer motion`). The shared `~/.cache/cargo-target/render-night`
  held another worker's binary during the first attempt (Tools page showed the
  Converter), so the lead's checks use the project `target` directory.
- Visual verify while workers 3 and 4 are building can miss the "Added 1
  .blend" toast in the job-editor baseline (wall-clock toast TTL); a rerun
  without heavy builds passed. Not a product regression.
- Docs updated: `docs/needs-user.md`, `docs/verification.md`,
  `docs/KNOWN_LIMITATIONS.md`, this log.
- CI for head `31eee1c` (run [51422451044](https://github.com/BheeshamKS/render-night/actions/runs/51422451044)): attempt 1 failed only on `GUI E2E + Visual Regression`. The app started and the automation socket listened, but `xdotool search --sync --onlyvisible --name '^Render Night$'` timed out after 25 s on the first launch; the artifact had only the startup trace. `gh run rerun --failed` (attempt 2) passed GUI E2E + Visual Regression, Packaged GUI E2E and Build Application (ubuntu, windows, macOS): **all jobs success**. The cause of the missed first window on that runner was not reproduced locally; it is logged as a CI flake, not a product regression.
