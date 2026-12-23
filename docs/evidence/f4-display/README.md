# F4 display evidence (stages 2 and 3)

Date: 2026-12-22. Branch `rn/f4-display`. All runs went through `tools/quiet-run.sh`
on a private Xvfb display (`:99`), isolated HOME/XDG, `RN_AUDIO=off`, `RN_POWER_DRYRUN=1`.
No real display or user config was touched.

## Code checks

- `cargo fmt --all --check` — pass.
- `cargo clippy -p rn-app -p rn-core -p rn-mock-blender --all-targets -- -D warnings` — pass.
- `cargo test -p rn-app --test f4_display_test` — 6 passed; log in `unit-f4-display.log`.

## GUI end-to-end (mock Blender + real Blender CPU)

Command: `tools/quiet-run.sh python3 tools/e2e/f4-display-e2e.py --binary /tmp/rn-f4-display-bin/render-night-gui --mock-blender /tmp/rn-f4-display-bin/rn-mock-blender --out docs/evidence/f4-display/mock`
(console output in `e2e-run.log`).

Result: PASS, 10 checks (`mock/report.json`). Screenshots were opened and checked:

- `mock/01-toast-visible.png` / `mock/02-toast-after-idle-5.5s.png` — info toast appears
  top-center under the toolbar and is gone after a 5.5 s idle wait with no input.
  Note: on `rn/f4-layout` (Phase F4 stage 1) the toast stack moved to
  bottom-centre above the monitor dock, so it no longer covers the queue bulk
  bar; these two screenshots show the earlier `rn/f4-display` position.
  **`01-toast-visible.png` is a PRE-FIX screenshot:** it was taken on
  `rn/f4-display` before the toast repaint fix `a46b88c` (the full-width
  transparent toast stack erased the job row title line and the nav badge
  while the toast showed in that frame). Do not read it as the current state;
  the current toast-visible frame is
  `tests/visual/baseline/queued-jobs-1280x800.png`.
- `mock/preview-png.png`, `mock/preview-jpg.png` — "Last finished frame", "Frame 2 of 2",
  file name, "Click to open in Sequence Player".
- `mock/preview-exr.png` — "Last finished frame · tone-mapped preview", frame and file name.
- `mock/preview-sequence-player-open.png` — Sequence Player opens at frame 2.
- `mock/real/real-blender-preview.png` — real Blender 5.3.1, Cycles CPU, 16x16, 1 sample,
  2 frames, `-t 2`; shows `real_0002.png`.
- `mock/00-initial.png` — empty state before any frame: no placeholder text.

Close button, click-to-dismiss and Esc are checked through the automation state
and screenshots/live key injection; the toast unit test covers warning/error TTLs,
collapse and action/Undo dispatch.
