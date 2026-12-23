# Known limitations

Current truth for `rn/f4-convert` (on top of `rn/f4-integrate` + `rn/f4-layout`) on 2026-12-23.
Nothing here is a hidden stub: the UI does not show a button that does nothing.

## Layout lint and clipping fixes (on `rn/f4-layout`, not merged yet)

The 0.1.0 manual-test clipping on the user's KDE desktop was reproduced on
private Xvfb and documented with the root causes in [f4-repro.md](f4-repro.md).
`rn/f4-layout` adds `render-night-gui --layout-lint` and fixes the bugs it
found:

- **Layout lint:** `--layout-lint` checks 16 screen states on the layout branch
  (queue empty, queue with 3 jobs, job editor, render metrics, dock console,
  dock frame times, Settings, Settings + dock, Keyboard Shortcuts, History,
  Tools, context menu, Sequence Player, modal, toast, selected + toast);
  `rn/f4-convert` adds `converter` and `converter-no-ffmpeg` (18 screen states) over a size x scale matrix
  and below-minimum sizes. Rules: control overlap, child outside parent, text
  overflow/wrap/ellipsis, paint outside the window, floating layer stacking
  (modal above page controls, toast over queue rows only and never the dock),
  and the resize hint. Reports: [f4-layout README](evidence/f4-layout/README.md).
  The reduced matrix (3 sizes x 2 scales) runs in CI; the full matrix
  (5 sizes x 4 scales) runs nightly.
- **Queue bulk bar / Job Settings overlap:** fixed. The bulk bar wraps to two
  rows at 1100x700 and 1280x800 and stays left of the drawer; the work area,
  queue/history lists and dock have `min_w/min_h(0)`.
- **Dock / Render Metrics clipping:** fixed. Render Metrics scrolls and wraps
  inside the 240 px dock, the preview image is 88 px high and the canvas clips
  its content; the expanded dock no longer covers Settings or the editor.
- **Modal stacking:** fixed through a local patch to BUI 0.5.1
  (`vendor/blenderui`, see `PATCH.md`): kit controls covered by a later paint
  layer or cut by a clip are no longer painted. The Keyboard Shortcuts modal
  and other modals are clean over the Settings page.
- **Toast:** moved from top-centre to bottom-centre above the monitor dock, so
  it no longer covers the bulk bar buttons or the top queue row. It can still
  cover lower queue rows while visible (info toast about 4 s, warning about
  8 s, error until closed).
- **Below-minimum window:** below 1000x640 logical px the window shows
  "Window is too small" with the current size instead of the broken layout.
- **Scale 1.25 / 1.5 / 2.0:** at those scales many physical window sizes are
  below the 1000x640 logical minimum (for example 1100x700 at 1.5 is 733x467),
  so they show the resize hint. The sizes from the manual test at scale 1.0 are
  all lint-clean.

Limitations that remain:

- **Real-desktop layout is still UNVERIFIED.** Every lint run and screenshot
  used a private Xvfb, including the real-window lint mode. The user's KDE
  desktop has not been checked. Steps: [needs-user.md](needs-user.md) section 4.
- The lint checks geometry and paint order, not pixels. Visual regressions are
  covered by `tools/e2e/gui-e2e.py --mode verify` against the baselines in
  `tests/visual/baseline/`.
- The lint has `converter` and `converter-no-ffmpeg` screens on `rn/f4-convert`
  only; they are not on `rn/f4-integrate` or `rn/f4-layout`.
- The tooltip overlay can stay visible for a moment over the next page after
  navigating away from the hovered control, until the pointer moves. Not a
  layout bug; not fixed.
- Headless lint opens one window per process (`tools/e2e/layout-lint.py`).
  Opening many headless windows in one process keeps each window's decoder
  threads and a state runtime alive, and BUI text layout of a later screen
  becomes very slow. The runner starts one process per screen; the real-window
  mode reuses one window on one state at a time.

## Tools page discoverability and the grading page

The user could not find the Tools page or the grading page from the main
screen. On `rn/f4-convert` the Tools page lists the Format & Proxy Converter
and Render Presets Manager cards through `crate::tool_kinds::TOOL_SPECS`.
Worker 3's Tools card grid and navigation hints are still on the unmerged
branch `rn/f4-tools`. Quick Grade / the grading page is not in this build;
`rn/grade-g0` was not touched.

## Sequence Player and Format & Proxy Converter

| Tool | State on `rn/f4-convert` | Notes |
| --- | --- | --- |
| Format & Proxy Converter | **Working.** | Real ffmpeg job kind (`kind: convert`): MP4 H.264/H.265, ProRes, WebM and 1280 px H.264 proxy; native folder pickers; progress, ETA, cancel via Stop; persisted queue job; history entry; missing ffmpeg shows the exact distro install command (sudo pacman -S ffmpeg). Needs `ffmpeg` on PATH. See [f4-tools-interface.md](f4-tools-interface.md). |
| Stitch to MP4 when finished | **Working, optional, off by default.** | Job Settings toggle `btn-toggle-stitch-mp4`; after a Blender job renders its frames, the same converter code path makes `<project>.mp4` in the output folder before the job is Done. Always 24 fps H.264 CRF 18 (fixed for now; not editable per job). |
| Sequence Player | Folder loading is not in this branch. | The player window opens from a decoded preview frame; folder scan/loading is on the unmerged branch `rn/f4-tools`. |
| Render Presets Manager | **Kept.** Real: create, export, import and copy overrides, driven by `state.presets`. | Nothing. |

Limits of the converter itself: fps and CRF are the only quality controls;
the stitch post-step is H.264 MP4 at 24 fps with CRF 18; ffmpeg must be
installed (the GUI only offers presets whose encoder the local ffmpeg lists).
Queue persistence keeps converter jobs through a restart, but a job that was
Active when the app quit comes back as Pending and converts again.

## Output path previews

The preview in the job editor expands `{project}`, `{scene}` and `{camera}`
from the blend file name and the job overrides. A token inside a path that came
straight from the `.blend` is left for Blender, as the file intended.

## Popups, tooltips and context menu

The 2026-12-22 clipping audit ([notes](clipping-audit-2026-12-22.md),
[report](evidence/clipping-audit-2026-12-22/report.json)) covers only the
reachable dropdown popups at 1100x700, 1280x800 and 1920x1080.

- **Right-click context menu (BUG-11) fixed.** Right-click on a job row body
  or any painted row control opens a six-item menu clamped inside the window;
  Escape or a left click outside closes it. BUI kit `<button>` widgets swallow
  right-click and hover, so job row action buttons and modal close buttons are
  painted `div()` buttons. Menus exist only for job rows. Verified at 1280x800
  by `tools/e2e/menus-e2e.py` (24/24 checks); flip placement and tiny windows
  are unit-tested. See [evidence/f4-menus](evidence/f4-menus/README.md).
- **Tooltips.** BUI 0.5.1 has no tooltip widget, so icon-only buttons use a
  custom overlay (`crates/rn-app/src/ui/tooltip.rs`): 450 ms hover delay,
  placed below/above or beside the control, clamped inside the window with a
  6 px gap and never covering the control. Tooltips exist only on icon-only
  buttons (toolbar overflow, row select tick, row remove, modal close);
  labelled buttons and kit `<select>` / checkbox widgets have none.
- The context menu and tooltip overlays used to be covered by page kit controls
  in the same way the modal was; the vendored BUI patch fixes that for kit
  controls under a floating layer. The context-menu and tooltip states are also
  covered by layout-lint screen states (`context-menu`, and the tooltip unit
  tests).

## Resolved from the 0.1.0 manual test (2026-12-22)

The user ran the 0.1.0 GUI from `main` (`6c97ac3`) on a CachyOS KDE desktop.
Ground truth screenshots:
[Queue screen with Job Settings open](evidence/manual-ui-2026-12-22/01-queue-ui-clipping-job-settings.png),
[Settings screen with Keyboard Shortcuts sheet open](evidence/manual-ui-2026-12-22/02-settings-keyboard-shortcuts-clipping.png).

| Manual-test issue | Status | Evidence |
| --- | --- | --- |
| Notification toast ("Added 1 .blend file(s) to queue") stayed on screen | **Fixed** on `rn/f4-display`, merged in `rn/f4-integrate`. Info toasts auto-dismiss after about 4 s, warning after about 8 s, errors stay until closed; close button, click and Esc dismiss; at most 3 show, older ones collapse. Toasts first sat top-centre; on `rn/f4-layout` they sit bottom-centre above the dock and no longer cover the bulk bar or toolbar. The stack is a tight 420 px column: BUI 0.5.1 repaints the bounding box of an absolutely positioned overlay from the window background, so a transparent full-width wrapper erased the row title and nav badge on the first frame after "Add .blend" (fixed in `a46b88c`; baselines refreshed). | [after 5.5 s idle](evidence/f4-display/mock/02-toast-after-idle-5.5s.png), [demo toast bottom-centre](evidence/f4-layout/96dpi-1100x700/01-selected-toast.png), [e2e report](evidence/f4-display/mock/report.json), [unit log](evidence/f4-display/unit-f4-display.log) |
| Preview dock showed a placeholder instead of the frame | **Fixed** on `rn/f4-display`, merged. The dock shows the last finished frame (PNG/JPEG/WebP/BMP/TGA/TIFF natively, EXR tone-mapped and labelled); video shows a waiting text then an ffmpeg thumbnail after completion. No live sample buffer during a render; the image updates when a frame finishes. | [PNG](evidence/f4-display/mock/preview-png.png), [EXR](evidence/f4-display/mock/preview-exr.png), [real Blender frame](evidence/f4-display/mock/real/real-blender-preview.png), [README](evidence/f4-display/README.md) |
| Right-click context menu unreachable in BUI (BUG-11) | **Fixed** on `rn/f4-menus`, merged. | [evidence/f4-menus](evidence/f4-menus/README.md) |
| Heavy UI clipping and overlapping on Linux | **Fixed on `rn/f4-layout`**, lint-clean on Xvfb; real desktop UNVERIFIED. | [f4-layout README](evidence/f4-layout/README.md), [f4-repro.md](f4-repro.md) |
| Tools page / grading page hard to find | **Open** (see above). | [needs-user.md](needs-user.md) |
