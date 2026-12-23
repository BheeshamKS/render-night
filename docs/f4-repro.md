# F4 Stage 0: why the real KDE desktop clips while Xvfb passed

Date: 2026-12-22. Machine: CachyOS, KDE Plasma (Wayland session), 1920x1080
eDP-1 at scale 1, 96 DPI. Ground truth:
[01-queue-ui-clipping-job-settings.png](evidence/manual-ui-2026-12-22/01-queue-ui-clipping-job-settings.png),
[02-settings-keyboard-shortcuts-clipping.png](evidence/manual-ui-2026-12-22/02-settings-keyboard-shortcuts-clipping.png).

## 1. Environment facts (read-only)

| Fact | Value |
| --- | --- |
| `XDG_SESSION_TYPE` | `wayland` |
| `XDG_CURRENT_DESKTOP` | `KDE` |
| `DISPLAY` | `:0` (Xwayland), `WAYLAND_DISPLAY=wayland-1` |
| `xrandr --listmonitors` | `0: +*eDP-1 1920/382x1080/215+0+0 eDP-1` (one monitor) |
| `xdpyinfo` | `1920x1080 pixels (508x285 millimeters)`, `resolution: 96x96 dots per inch` |
| `kscreen-doctor -o` | `Geometry: 0,0 1920x1080`, `Scale: 1`, mode `1920x1080@60.02*!` |
| `xrdb -query` | `Xft.dpi: 96` (BUI reads this for its UI scale) |
| `fc-match sans-serif` | `NotoSans-Regular.ttf: "Noto Sans" "Regular"` |
| `fc-match monospace` | `NotoSansMono-Regular.ttf: "Noto Sans Mono" "Regular"` |
| `fc-match Inter` | `NotoSans-Regular.ttf: "Noto Sans" "Regular"` |
| `fc-match "DejaVu Sans"` | `DejaVuSans.ttf: "DejaVu Sans" "Book"` |
| `render-night --doctor` | full output in [evidence/f4-repro/doctor.txt](evidence/f4-repro/doctor.txt): Session X11, Blender 5.3.1 at `/usr/bin/blender`, audio ALSA via rodio/cpal, Quadro M5000M via nvidia-smi, kdialog/zenity present |
| `gh` / Xvfb / openbox / xdotool / xrdb / systemd-run | all present |

`BUI_UI_SCALE` was unset. BUI takes its UI scale from `Xft.dpi / 96` (or
`BUI_UI_SCALE` when set): `blenderui-sys-0.5.1/csrc/kit/intern/kit_window_x11.c`
`display_scale()` and `BK_window_new()`. On the desktop `Xft.dpi=96`, so the
scale is **1.0** — the same as the Xvfb audit.

## 2. Reproduction on private Xvfb

Driver: [tools/e2e/f4-repro.py](../tools/e2e/f4-repro.py), run through
[tools/quiet-run.sh](../tools/quiet-run.sh) (private Xvfb :99-:120, isolated
HOME/XDG, RN_TEST_MODE=1, RN_AUDIO=off, RN_POWER_DRYRUN=1). Binary: debug build
of `main` at `a95d2d0` (the same tree as the 0.1.0 manual test). The earlier
clipping audit (`tools/e2e/clipping-audit.py`) never selected a job, never
opened Job Settings and never expanded the dock, so it missed these states.

Sequence per run: add one `.blend` (mock Blender inspect), select the job, open
Job Settings, expand the dock, capture; then Settings and the Keyboard
Shortcuts sheet (toolbar `⋮`).

| Run | Window | Scale | Result |
| --- | --- | --- | --- |
| 96 dpi, 1280x800 | 1280x800 | 1.0 | **Reproduced the user's screenshot.** Bulk bar label `✓ 1 job(s) selected` wraps to 3 lines; `Deselect` at x=850..936 sits 36 px under the Job Settings drawer (drawer starts at x=900). Dock header covers the editor below `//render/`. Render Metrics clipped. Toast never leaves. |
| 96 dpi, 1100x700 | 1100x700 | 1.0 | Worse: `Deselect` ends at x=936, drawer starts at x=720 (216 px overlap); `Reset Overrides` / `Remove Selected` cut; editor rows cut by the dock. |
| 96 dpi, 1366x768 | 1366x768 | 1.0 | Same class: bulk label wraps, buttons under drawer, editor cut by dock. |
| 96 dpi, 1600x900 | 1600x900 | 1.0 | Same class, narrower overlap. |
| 96 dpi, 1920x1080 | 1920x1080 | 1.0 | Bulk bar fits (right edge 1513 < 1540). Render Metrics still clipped at the bottom of the fixed 240 px dock, and the toast still covers it. |
| 120/144/192 dpi via `Xvfb -dpi` | 1280x800 | 1.0 | No change. `Xvfb -dpi` changes the X server resolution only; BUI scale comes from the `Xft.dpi` X resource, which is absent on Xvfb (default 96). |
| `BUI_UI_SCALE=1.25` | 1024x640 logical | 1.25 | Bulk bar right edge 945 vs drawer at 644. Dock header overlaps the editor. |
| `BUI_UI_SCALE=1.5` | 853x533 logical | 1.5 | Dock tab row overlaps the editor and the dock tabs overlap each other; only 3 of 7 bulk buttons visible; Render Metrics text overlaps. |
| `BUI_UI_SCALE=2.0` | 640x400 logical | 2.0 | Dock (fixed 240 logical px) takes 60% of the height; bulk buttons 835..919 far outside the 260 px queue column. |

Screenshots committed under `docs/evidence/f4-repro/`:

- `96dpi-1280x800/01-selected-toast.png` (toast), `03-editor-and-dock.png`
  (bulk bar + editor + dock), `04-settings.png`, `05-shortcuts-sheet.png`
  (settings widgets drawn over the modal panel).
- `96dpi-1100x700/03-editor-and-dock.png`, `96dpi-1920x1080/03-editor-and-dock.png`,
  `scale1.25-1280x800/`, `scale1.5-1280x800/`, `scale2.0-1280x800/`
  (each with `info.json` holding the app's own layout rects and window scale).

Also copied to the top of the folder: `01-selected-toast.png`,
`03-editor-and-dock.png`, `04-settings.png`, `05-shortcuts-sheet.png`.

### Why the desktop and Xvfb differ at all

They do not differ in fonts, DPI or scale: the same fontconfig (Noto Sans
default), the same 96 DPI, the same BUI scale 1.0. The earlier audit passed
because its state was too small (one unselected job, no editor after the first
dropdown pass, no expanded dock). The user's real flow had a selected job
(bulk bar visible, toast visible), Job Settings open (380 px drawer) and the
Preview dock expanded (240 px), which leaves the queue column 800 px wide and
the work area 516 px tall at 1280x800. The layout code does not survive those
constraints, so the same failure reproduces on Xvfb.

## 3. Root causes (code evidence, pre-fix tree `a95d2d0`)

1. **Bulk bar cannot shrink or wrap.**
   `crates/rn-app/src/ui/bulk_bar.rs`: one `flex_row().justify_between()` with a
   label div and seven `Button`s, no `flex_wrap`, no `min_w(0)`/`truncate` on
   the label, no `flex_shrink` on the buttons, and no `overflow_hidden`. The
   row's minimum width (~786 px: buttons 164..936 at 1100 and 1280) is larger
   than the queue column once the 380 px Job Settings drawer is open (720 px at
   1100, 800 px at 1280). The label then wraps to three lines and the buttons
   paint under the drawer (`info.json`: `bulk-deselect` x=850 w=86).
2. **Fixed heights vs content height.**
   The expanded dock is `.h(px(240.0))` (`crates/rn-app/src/ui/monitor_dock.rs`)
   with a fixed 34 px header and a four-line Render Metrics box; the last line
   (`Tiles: 128/128 rendered`) is clipped at every window size, including
   1920x1080. The toolbar is a fixed 44 px, the slim dock 34 px, the list row
   item height 68 px (`crates/rn-app/src/ui/queue_view.rs`).
3. **Missing `min_h(0)` on the flex work area.**
   `crates/rn-app/src/ui/mod.rs` gives the center area `.flex_1()` without
   `.min_h(px(0.0))`; its minimum height is the content's minimum height.
   Combined with the dock's fixed height, the Settings page and the job editor
   overflow under the dock header instead of shrinking and scrolling inside the
   space above it (user screenshot 2: dock title bar over "Pre-Flight Mode";
   repro `03-editor-and-dock.png`: editor fields cut at the dock edge).
4. **Toast has no lifetime.**
   `crates/rn-app/src/state.rs` `add_toast()` pushes into `state.toasts`;
   `crates/rn-app/src/ui/toasts.rs` draws every toast until something removes
   it. A plain message toast (like "Added 1 .blend file(s) to queue") is never
   removed, so it stays forever at `bottom: 45px; right: 20px` on top of the
   Render Metrics box.
5. **Preview dock is a placeholder.**
   `crates/rn-app/src/ui/monitor_dock.rs` draws a vector box and the text
   `Live Render Buffer (1920x1080 · RGBA 32-bit float)`; there is no code path
   that loads a rendered frame image into the dock.
6. **Modal overlay is painted under kit controls of the page behind it.**
   `crates/rn-app/src/ui/modals.rs` draws the overlay as the last body child
   with `.absolute().inset_0().z_index(50)`, but on the Keyboard Shortcuts
   sheet (`05-shortcuts-sheet.png`) the Settings page's slider fill, dropdown
   and `Clear Ignored` button paint on top of the opaque modal panel. The
   controls that overlap are all BUI kit widgets inside the Settings scroll
   container; the modal's own panel and buttons paint correctly.
7. **Scale is applied consistently, but only by shrinking the logical window.**
   At `BUI_UI_SCALE=1.25/1.5/2.0` the window's logical size becomes
   1024x640 / 853x533 / 640x400 while heights stay in logical px, so the fixed
   240 px dock and the fixed button row break faster. Desktop scale is 1.0, so
   this is a secondary risk on HiDPI monitors, not the cause of the manual-test
   screenshot.

## 4. What this means for the fix

A UI fix is "done" only when an automatic layout lint checks the matrix (window
sizes x `BUI_UI_SCALE` 1.0/1.25/1.5/2.0, including selected job + bulk bar +
Job Settings + expanded dock + Settings + shortcuts sheet) and reports no
overlap/clipping, and the user's real-session lint run is clean.

The root causes above are in the app UI (bulk bar, fixed heights, missing
`min_h(0)`, toast lifetime, preview placeholder, modal stacking). The layout
lint and the clipping fixes were assigned to worker 1 (`rn/f4-layout`); that
branch has no commits, so these items are **open** (see
[needs-user.md](needs-user.md)). Toast lifetime and the preview frame were
fixed on `rn/f4-display`; the context menu, tooltips and painted row buttons
were fixed on `rn/f4-menus`.

## Assumptions

- The user's desktop run was at BUI scale 1.0 (Xft.dpi 96, kscreen scale 1).
  If he has a per-app KDE scaling override, his effective scale can differ;
  the layout lint on his desktop measures the real value.
- `Xvfb -dpi` does not reproduce `Xft.dpi`; `BUI_UI_SCALE` is the local way to
  test scales 1.25/1.5/2.0 (120/144/192 DPI equivalents).
