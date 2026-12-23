# F4 stage 1: layout lint and clipping fixes (`rn/f4-layout`)

Date: 2026-12-23. Branch `rn/f4-layout`, based on `rn/f4-integrate`
(`00a6e3e`). All runs went through `tools/quiet-run.sh` (private Xvfb
`:99`-`:120`, isolated HOME/XDG, `RN_AUDIO=off`, `RN_POWER_DRYRUN=1`). No real
desktop, audio device or power action was used.

## What changed

- `render-night-gui --layout-lint` (headless matrix, single screen, or real
  window on the current display) checks every screen state. Rules:
  (a) no two painted interactive controls overlap in the same layer;
  (b) every visible node paints inside its parent;
  (c) every text node fits, wraps, or is ellipsized (including rows scrolled
  out of sight);
  (d) no node paints outside the window;
  (e) no control paints above the modal, the toast covers only queue rows
  (never the dock or a fixed control), and floating layers stay inside;
  (f) a window below 1000x640 logical px shows the resize hint and nothing
  else.
- 16 screen states: queue empty, queue with 3 jobs, job editor, render
  metrics, dock console, dock frame times, settings, settings + dock,
  keyboard shortcuts sheet, history, tools, context menu, sequence player,
  modal, toast, selected + toast. Below-minimum sizes are checked with
  `queue-3-jobs@too-small`.
- `vendor/blenderui` (0.5.1 local patch, see `PATCH.md`): layout snapshot for
  the lint, `set_size`/`render_now`/`layout_nodes` hooks, kit controls hidden
  under a later paint layer or a clip (fixes the modal stacking and the
  scroll-container paint bugs), and closed headless windows free their raster.
- UI fixes:
  - Queue bulk bar wraps its buttons and no longer sits under the Job
    Settings drawer; bulk bar and queue/history lists have `min_w/min_h(0)`
    and `flex_none` on fixed chrome.
  - Toast stack moved from top-centre to bottom-centre above the monitor
    dock; it no longer covers the bulk bar buttons or the job row. The lint
    allows the toast over `queue-jobs-list` children only.
  - Render Metrics scrolls and wraps, the preview image is 88 px high and the
    canvas clips its content; the expanded dock no longer covers settings or
    the editor.
  - Job Settings, Settings, Tools, History, Sequence Player and all modals
    wrap and shrink: modal cards are capped to `calc(100vh - 48px)` with
    scrolling bodies, the shortcuts list scrolls, the sequence player image
    is capped at `max-width: 800px; max-height: 450px`.
  - Below 1000x640 logical px the app shows `Window is too small` and the
    current size instead of the broken layout.
- `tools/e2e/layout-lint.py` / `layout-lint.sh` run the headless matrix (one
  process per screen, so each headless window starts with a clean state) and
  merge the per-screen JSON into one report. `layout-lint-real-dpi.sh` runs
  the real-window mode at Xft.dpi 96/120/144/192 on the private Xvfb.

## Layout lint results (local, 2026-12-23)

Commands:

```
tools/e2e/layout-lint.sh target/debug/render-night-gui target/e2e/layout-lint-reduced reduced
tools/e2e/layout-lint.sh target/debug/render-night-gui target/e2e/layout-lint-full full
```

| Matrix | Sizes | Scales | Runs | Too-small checks | Issues |
| --- | --- | --- | --- | --- | --- |
| reduced | 1100x700, 1280x800, 1920x1080 | 1.0, 1.5 | 96 | 4 | 0 |
| full | 1100x700, 1280x800, 1366x768, 1600x900, 1920x1080 | 1.0, 1.25, 1.5, 2.0 | 320 | 8 | 0 |

- Reduced report: [headless-reduced-report.json](headless-reduced-report.json)
  (`passed: true`, 0 issues).
- Full report: [headless-full-report.json](headless-full-report.json)
  (`passed: true`, 320 runs + 8 too-small checks, 0 issues).
- Unit tests: `cargo test -p rn-app --lib layout_lint::tests` — 7 passed
  (rules a-f and the resize-hint helper, synthetic `LayoutNode`s).
- Real-window mode (`render-night-gui --layout-lint --matrix reduced` on a
  real X11 window under Xvfb): **PASSED** at all four `Xft.dpi` cells —
  96 (scale 1.0), 120 (1.25), 144 (1.5) and 192 (2.0). Each cell ran 48 runs
  (3 sizes x 16 screens) + 2 too-small checks with 0 issues:
  [real-96dpi-reduced-report.json](real-96dpi-reduced-report.json),
  [real-120dpi-reduced-report.json](real-120dpi-reduced-report.json),
  [real-144dpi-reduced-report.json](real-144dpi-reduced-report.json),
  [real-192dpi-reduced-report.json](real-192dpi-reduced-report.json). One
  process opens one real window and switches screen and size; each cell took
  about 4.5 minutes in a debug build. Each screen has a 60 s limit and a
  missing frame is reported as `z:no-frame` (a failure).
  `tools/e2e/layout-lint-real-dpi.sh` loops Xft.dpi 96/120/144/192.

At scales 1.25, 1.5 and 2.0 some physical window sizes fall below the
1000x640 logical minimum (for example 1100x700 at 1.5 is 733x467 logical).
Those cells show the resize hint and are counted as too-small checks; the
lint still checks that the hint is present and nothing else paints.

## Screenshots (captured with `tools/e2e/f4-repro.py`)

Each folder holds `00-queued`, `01-selected-toast`, `02-editor-open`,
`03-editor-and-dock`, `04-settings`, `05-shortcuts-sheet` and `info.json`.
The desktop sizes are in the folder name (`width x height` of the X11
window; DPI 96 is scale 1.0, DPI 120 is scale 1.25).

- `96dpi-1100x700/` — minimum desktop size at scale 1.0.
  - `03-editor-and-dock.png` — selected job, Job Settings drawer and expanded
    dock: the bulk bar wraps to two rows, `Deselect` is visible, the drawer
    and dock meet without overlap, Render Metrics shows all rows.
  - `01-selected-toast.png` — toast sits bottom-centre above the slim dock,
    not over the bulk bar.
  - `04-settings.png`, `05-shortcuts-sheet.png` — Settings and the shortcuts
    modal: no page control paints over the modal panel.
- `96dpi-1280x800/` — the size from the 0.1.0 manual test.
  - Same six states; `03-editor-and-dock.png` shows the bulk bar and drawer
    side by side with no overlap, `05-shortcuts-sheet.png` shows the clean
    modal over the dimmed Settings page.
- `96dpi-1920x1080/` — full HD at scale 1.0; `04-settings.png` shows the
  wider two-column settings grid and Render Metrics fully visible.
- `120dpi-1536x960/` — 1280x800 logical at scale 1.25 (Xft.dpi 120);
  `03-editor-and-dock.png` shows the layout at that scale.

Pre-fix screenshots for the same states are in
[docs/evidence/f4-repro/](../f4-repro/) for comparison.

## Not machine-verified here

- The user's real KDE desktop (Wayland/X11 session): all runs used a private
  Xvfb. The real-window lint mode opens a normal window on that Xvfb; it does
  not test a live desktop.
- Real Blender, GPU and audio were not used (quiet-mode rules). The preview
  dock screenshots show the empty "Waiting for the first frame" state.
- The Sequence Player and Converter screens: Sequence Player is on the base
  and is checked by the lint states; the Converter screen does not exist on
  `rn/f4-integrate`.
- Visual baselines: see `docs/verification.md` for the refresh and
  `--mode verify` result.
