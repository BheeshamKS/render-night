# Perf round 2 integration evidence (`rn/oh-perf2-integration`)

Captured on the Xvfb `:99` harness with `tools/e2e/gui-e2e.py --mode e2e` and
`--mode verify --size 1280x800`, on the merged tree (decode frame cache + video
proxy). The 1280x800 shots match the committed baselines pixel for pixel,
except `export-modal-1280x800.png`, where the source path line prints the
worktree path (`oh-perf2-integration` instead of `oh-wiring`); that text is the
only difference, no widget moved.

## Round 3 refresh (video wait and per-frame work)

The two video shots below were taken again on the round 3 tree with
`tools/e2e/gui-e2e.py --mode e2e`. Differences: the progress line now reads
`Building video proxy… 2/240 frames` because the frame total is known from the
container header, and the viewer opens on the first two frames about 230 ms
after the click instead of 410-420 ms. The line is still readable, in the header
row, clear of the transport row, and gone once the proxy is complete.

## Video proxy (looked at by eye)

- `01i-video-proxy-building.png`: the header reads
  `Building video proxy… 5/240 frames` next to `Proxy: Auto`. It is readable,
  sits in the header row, and does not touch the transport row at the bottom.
  The canvas still says `Rendering preview…` because the shot is taken the
  moment the progress line appears, before the first graded preview lands; the
  status bar already reads `Frame 1 / 3`.
- `01j-video-proxy-done.png`: the same window after extraction. The progress
  line is gone and the viewer holds all 240 frames.

Observation (pre-existing, not changed here): the `Preparing … for viewing…`
toast at the top right covers the right end of the header and part of the
`Export…` button while it is shown.

## 1280x800 screens

`queue`, `tools`, `viewer-player`, `viewer-grade`, `export-modal`: captured at
1280x800 1.0x from the verify run. No screen changed from the merged branches.

## Live desktop run

The built app was launched on the operator's display (`DISPLAY=:0`, native
Wayland) with `--automation`, and driven over its socket:

- sequence: `e2e-output/gui/fixtures/render/render` -> `open: true`,
  `frames: 250`, `has_preview: true`.
- video: `/tmp/rn-live/clip_4k.mp4` -> `open: true`, `frames: 240`,
  `has_preview: true`; `/tmp/rn-live/clip_6s.mp4` -> `open: true`,
  `frames: 144`, `has_preview: true`.

Screenshots of the live window are not included: the window is a native
Wayland surface, so `xdotool`/`import` cannot address it reliably and a
full-desktop capture was not taken.
