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

## Limits

- There are no tooltip widgets in the current UI, so tooltip clipping is
  UNVERIFIED (nothing to open).
- The right-click context menu is not wired up in BUI (BUG-11 in
  `docs/KNOWN_LIMITATIONS.md` and the brain vault), so its edge clipping is
  UNVERIFIED.
- The audit checks reachable controls at the three sizes above. It is not a
  proof for arbitrary window sizes below the no-minimum-size layout.
