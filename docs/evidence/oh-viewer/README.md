# oh-viewer evidence (Agent 2, branch rn/oh-viewer)

Captured on a private Xvfb through `tools/quiet-run.sh` with the debug GUI
binary (`RN_AUDIO=off`, `RN_POWER_DRYRUN=1`, isolated HOME/XDG). Never the live desktop.

## Screenshots

Script: `tools/e2e/oh-viewer-shots.py`.

- `viewer-player-1280x800.png`, `viewer-player-1000x640.png` — default VLC-style Player mode
  (slim header, full viewport, scrub row + single transport row, Fit/100% controls).
- `viewer-player-filmstrip-1280x800.png`, `viewer-player-filmstrip-1000x640.png` — Filmstrip drawer
  with its own header row (zoom -/+, Timeline: Graded, Cache).
- `viewer-grade-1280x800.png`, `viewer-grade-1000x640.png` — Color Grade workspace: secondary grade
  bar, Versions, Presets | Viewport | Histogram + Edit, Light open and all heavy sub-sections
  collapsed, one Amount slider (Edit panel top).
- `export-modal-1280x800.png`, `export-modal-1000x640.png` — Export modal with the two clear output
  modes and fixed-label toggles.

The script also asserts through the automation socket that the viewer opens in `player` mode
and returns to `player` after toggling `Color Grade` on and off.

## Layout lint

`layout-lint/<screen>-<size>.json` are the raw `render-night-gui --layout-lint --headless`
reports at 1000x640 and 1280x800, scale 1.0, for:

- `viewer-player`, `viewer-player-filmstrip`, `viewer` (Grade mode)
- `viewer-export`, `viewer-export-video`
- `queue-3-jobs`, `job-editor`, `render-metrics`, `settings-dock`, `toast`, `selected-toast`

All reports show `total_issues: 0`.

Splitter default/min/max bounds are also covered by unit tests in
`crates/rn-core/src/config.rs` and `crates/rn-app/src/layout_lint.rs`.

## Not verified here

- Splitter drag / double-click reset / config persistence by real mouse on the live desktop
  (the clamping and config round-trip are unit tested; the dividers are rendered and linted).
- Wayland/KDE and Windows.
- `tests/visual/baseline/**` is left to Agent 3's integration pass.
