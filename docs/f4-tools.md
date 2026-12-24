# Phase F4 · Worker 3: Tools, Sequence Player, discoverability

Branch: `rn/f4-tools`, on top of `rn/f4-layout` (which contains
`rn/f4-integrate`). Base head when merged: `53a9e9d`.

## What ships

- **Tools discovery from the main screen.**
  - Tools is a top-level nav item (`nav-tools`).
  - First-run Queue hint (`tools-hint`) with `btn-open-tools-hint` and
    `btn-dismiss-tools-hint`; dismissal is remembered for the session.
- **Real Tools card grid.** Sequence Player, Converter and Render Presets
  Manager. Each card has a handler: `btn-open-sequence-player`,
  `btn-open-converter`, `btn-open-presets`. Presets Manager is the existing
  presets modal.
- **No Grade card.** Base has no Grade screen, so no Grade card or action is
  shown. `tools_view::QUICK_GRADE_ENTRY_AVAILABLE = false` is the reserved
  entry point; `tools_tab_test` asserts the Grade card is absent. Quick Grade
  is on the unmerged `rn/grade-g0` branch and was not touched.
- **Deterministic visual baselines.** `gui-e2e.py` waits for info toasts to
  clear before canonical screenshots, so the "Added 1 .blend file(s) to queue"
  toast (about 4 s) no longer leaks into `queued-jobs` / `job-editor` on fast
  runners (caught by CI run 51405611357: 2809 px diff at 1920x1080).
  `queued-jobs-*` and `job-editor-{1100x700,1280x800}` baselines refreshed.
- **Sequence Player load step.** The native folder picker loads a folder of
  frames (no in-app file browser). `crates/rn-app/src/player/scan.rs` groups
  image files by prefix / digit width / suffix / extension, picks the biggest
  group and expands any `#` run in the pattern. Frames decode through the
  existing decode pool, read-ahead ring buffer and RAM cache.
  - Controls: `btn-seq-prev`, `btn-seq-play`, `btn-seq-next`, `btn-seq-fit`,
    `btn-seq-hud`, `btn-seq-choose-folder`, `btn-seq-close`; keyboard shortcuts
    route to the player while it is open (Space, arrows, J/K/L, F/1, S, Esc).
  - Playback repaints on a 16 ms timer thread while the player is open
    (`rn-sequence-repaint`), so frames advance without mouse movement.
  - Open from: Tools card, Preview dock "Choose Frames Folder…", Preview dock
    frame click (opens at the shown frame, from `rn/f4-display`), completion
    toast "View Frames", History row "View Frames", finished Queue job row
    "Frames".
  - Clear way back: "Back to Queue" (`btn-seq-close`) and Escape.
- **Completion toast actions.** "Finished: <job>" toast has **Open Folder**,
  **View Frames** and **Convert to video** (`btn-toast-open-folder-0`,
  `btn-toast-view-frames-1`, `btn-toast-convert-2`). These fill the hooks
  worker 2 left in `ToastActionKind` / `dispatch_toast_action`; the toast
  widget stays worker 2's (`ui/toasts.rs`).
  - **View Frames** opens the rendered sequence in the Sequence Player.
  - **Convert to video** routes the job's output folder to
    `open_converter_for_folder`. The converter itself is Worker 4's
    `rn.f4-convert` work and is **not** on this branch: the click records
    `converter_request` and shows a toast that says conversion is not in this
    build yet. `btn-open-converter`, History "Convert" and job-row "Convert"
    use the same entry point.
- **History and finished job row actions.**
  - History rows: `btn-history-open-folder-{id}`,
    `btn-history-view-frames-{id}`, `btn-history-convert-{id}`.
  - Finished Queue rows: `btn-job-open-folder-{id}`,
    `btn-job-view-frames-{id}`, `btn-job-convert-{id}`.
- **Layout lint coverage for popups, tooltips and menus.**
  - `LintScreen::Tooltip` was added; `render-night-gui --layout-lint` now
    checks 17 screen states, including `context-menu` and `tooltip`.
  - Rule `e:tooltip-covers-control` fails when the tooltip overlay covers any
    interactive control (including its target).
  - Rule `e:menu-above-modal` fails when the context menu paints above a modal.
  - Rules b/d already keep both layers inside their parents and the window.

## Output folder resolution

`resolve_output_dir` mirrors the supervisor and the mock runner: `//` is
relative to the `.blend` parent, the pattern is expanded with
`rn_core::ranges::{context_for,expand_output_pattern}`, and a relative pattern
is joined to the raw output dir. Because the mock runner resolves a `//` dir
twice while real Blender resolves it once, the resolver picks the candidate
folder that actually contains a detected frame sequence.

## Evidence

All commands ran through `tools/quiet-run.sh` (private Xvfb, `dbus-run-session`,
`RN_AUDIO=off`, `RN_POWER_DRYRUN=1`, isolated XDG dirs) with the mock Blender.
No real desktop and no GPU load.

| Check | Proof |
| --- | --- |
| First-run Queue hint and Tools nav | [01-empty.png](evidence/archive/f4-tools/e2e/01-empty.png) |
| Tools cards, no Grade card | [01b-tools-cards.png](evidence/archive/f4-tools/e2e/01b-tools-cards.png) |
| Real PNG folder loaded, pattern `shot_####.png`, 8 frames | [01c-sequence-frame-1.png](evidence/archive/f4-tools/e2e/01c-sequence-frame-1.png) |
| Next / Prev step real frames | [01d-sequence-frame-2.png](evidence/archive/f4-tools/e2e/01d-sequence-frame-2.png) |
| Play advances frames 1..8, then Pause | [01e-sequence-playing.png](evidence/archive/f4-tools/e2e/01e-sequence-playing.png) |
| Preview dock opens the player; dock browse button works | [01f-preview-dock-player.png](evidence/archive/f4-tools/e2e/01f-preview-dock-player.png) |
| Completion toast actions | [04a-toast-actions.png](evidence/archive/f4-tools/e2e/04a-toast-actions.png) |
| Toast View Frames opens the rendered sequence | [04b-toast-view-frames-player.png](evidence/archive/f4-tools/e2e/04b-toast-view-frames-player.png) |
| History row View Frames opens the rendered sequence | [04c-history-view-frames-player.png](evidence/archive/f4-tools/e2e/04c-history-view-frames-player.png) |
| Finished job row Frames opens the rendered sequence | [04d-job-row-view-frames-player.png](evidence/archive/f4-tools/e2e/04d-job-row-view-frames-player.png) |
| GUI e2e PASSED (all checks) | [e2e/gui.log](evidence/f4-tools/e2e/gui.log), [e2e/report.json](evidence/f4-tools/e2e/report.json) |
| Visual regression PASSED after refreshing baselines | [verify/gui.log](evidence/f4-tools/verify/gui.log) — `VISUAL REGRESSION PASSED`; updated `tests/visual/baseline/{empty-queue,queued-jobs,job-editor,tools}-{1100x700,1280x800,1920x1080}.png` (toast-free canonical shots) |
| Layout lint reduced matrix, 17 screens (includes `context-menu`, `tooltip`) | [layout-lint/gui.log](evidence/f4-tools/layout-lint/gui.log), [layout-lint/report.json](evidence/f4-tools/layout-lint/report.json) — 106 cells, 102 runs + 4 too-small checks, 0 issues |
| Gates: `cargo fmt --all --check`, `cargo clippy -j 4 --all-targets -- -D warnings`, `cargo test -j 4 --workspace`, `tools/check-docs.sh` | [gates.log](evidence/f4-tools/gates.log) — all exited 0; workspace tests 281 ok, 0 failed |

Unit / widget tests:

- `crates/rn-app/tests/f4_tools_test.rs` (7 passed): folder scan, pattern
  expansion, folder picker, stepping real PNGs, play, History/blend-relative
  output folder, job-done toast actions, converter entry point, toast close
  and expiry.
- `crates/rn-app/tests/tools_tab_test.rs` (3 passed): every card has a real
  handler, presets opens, no Grade card.
- `crates/rn-app/tests/f4_display_test.rs` (6 passed): worker 2 lifecycle and
  preview still pass with the new action wiring.
- `layout_lint::tests` (8 passed): rules a-f plus the new tooltip rule.

## Not verified / limits

- The GUI e2e runs with the mock Blender and the native-picker test overrides
  (`RN_TEST_FOLDER` / `RN_TEST_FILES`), not a live desktop dialog. A real
  desktop native folder picker is **UNVERIFIED**.
- The frames from a finished mock job are 1x1 PNGs; stepping/playing 160x90
  PNGs is verified with the scratch frame folder only.
- Converter is an entry point only (`rn.f4-convert` handled by Worker 4).
- No Grade card or Grade action (reserved as above).
- Sequence Player scrub benchmarks remain LOCAL-ONLY from 2026-11-23.
