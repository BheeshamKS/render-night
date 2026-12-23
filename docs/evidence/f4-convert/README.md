# F4 Format & Proxy Converter evidence (worker 4, `rn/f4-convert`)

All runs used `tools/quiet-run.sh` (private Xvfb, `dbus-run-session`,
`RN_AUDIO=off`, `RN_POWER_DRYRUN=1`, isolated XDG dirs) on 2026-12-23.

- `report.json` — `tools/e2e/f4-converter-gui.py` result: real GUI clicks,
  native pickers via `RN_TEST_FILES` / `RN_TEST_FOLDER`, real ffmpeg job
  finishes Done in the queue, ffprobe reports 6 frames at 24 fps; toast
  Convert flow check.
- `gui/01-tools-grid.png` — Tools page with the Converter card.
- `gui/02-converter-modal.png` — converter modal opened from the card.
- `gui/03-form-filled.png` — input sequence detected, output folder set.
- `gui/04-queue-done.png` — job Complete in the queue with FFmpeg badge.
- `gui/05-history-entry.png` — history entry for the converter job.
- `gui-missing/06-ffmpeg-missing.png` — modal with the exact install command
  (`sudo pacman -S ffmpeg` on this CachyOS host) when ffmpeg is missing.
- `gui-toast/07-finished-toast.png` — finish toast after a mock Blender job.
- `gui-toast/08-convert-from-toast.png` — converter opened by the toast
  Convert button with the job's frames folder detected.
- `layout-lint-reduced-report.json` — full headless reduced layout-lint run
  (18 screens including `converter` and `converter-no-ffmpeg`, 0 issues).

Unit/e2e tests: `crates/rn-core/tests/converter_e2e.rs` (5 tests, real ffmpeg
and ffprobe for all five presets, engine progress/history/persist, stitch
post-step, cancel, missing ffmpeg) and `crates/rn-app/tests/converter_ui_test.rs`
(8 tests).
