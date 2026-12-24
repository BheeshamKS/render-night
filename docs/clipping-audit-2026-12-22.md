# Clipping audit - 2026-12-22

Audit of every reachable dropdown and menu at 1100x700, 1280x800 and
1920x1080 with `tools/e2e/clipping-audit.py`. The tool opens each control with
a real X11 click through `tools/e2e/gui-e2e.py`, captures the client window and
writes [report.json](evidence/clipping-audit-2026-12-22/report.json). The
private Xvfb display is 2000x1200 so the largest window fits without the window
manager shrinking it; `xvfb-session.sh` also sets the matching RandR mode so
clicks past x=1279 reach the window.

Controls opened at all three sizes:

- Toolbar `When finished` dropdown.
- Job editor `Render Engine` and `Compute Device` dropdowns.
- History status filter dropdown.
- Settings `Compute Device Preference`, `Crash Retry Policy`, `Default Action
  When Queue Finishes` and `Pre-Flight Mode` dropdowns. At small heights the
  settings page is scrolled so the control is clear of the bottom monitor dock.

## Result

All 24 dropdown captures show the full popup inside the window edges. When
there is no room below, the popup opens upward and stays inside the client
area. The job row GPU badge (`GPU · RTX 4090` in the mock run, `GPU · Quadro
M5000M` on real hardware) fits inside the row and long job text ellipsizes.

Screenshots are under `evidence/clipping-audit-2026-12-22/<size>/`.

## Tooltips and right-click context menu (Phase F4, 2026-12-22)

- Every icon-only button now has a tooltip overlay and job rows open a
  right-click context menu (BUG-11 fixed). Both are clamped inside the window
  and the tooltip never covers its control.
- Verified at 1280x800 with real X11 input: `tools/e2e/menus-e2e.py` — 24/24
  checks pass (menu open on row body and on the painted Edit button, all six
  items, Edit/Duplicate/Remove actions, right-edge clamp, Escape and outside
  click dismiss, tooltip delay/hide, top-right and bottom-row placement, no
  overlap). Evidence: [evidence/f4-menus/README.md](evidence/f4-menus/README.md),
  [report.json](evidence/f4-menus/verify/report.json), screenshots next to it.
  The earlier unfixed reproduction is in `evidence/f4-menus/repro/`.

## Limits

- The tooltip/menu e2e runs at 1280x800 only; flip-above/beside and tiny-window
  clamping are covered by unit tests (`ui/tooltip.rs`, `ui/context_menu.rs`),
  not by live clicks at 1100x700 and 1920x1080.
- Job row controls sit above the bottom monitor dock, so at 800 px height a
  tooltip below a row always fits; the flip-above path is only exercised by
  unit tests.
- The audit checks reachable controls at the sizes above. It is not a proof
  for arbitrary window sizes below the no-minimum-size layout.
