# Phase F4 progress log

## Worker 5 — menus and tooltips (branch `rn/f4-menus`, base `a95d2d0`)

- Reproduced BUG-11 on an unfixed build (`docs/evidence/f4-menus/repro/`):
  right-click on a job row opened no menu. Root cause: no right-button listener;
  BUI kit `<button>` widgets swallow button 3 and hover; BUI `on_click` is
  left-button only; BUI delivers right presses to canvas elements via
  `on_mouse_down(MouseButton::Right, ..)`.
- Implemented right-click context menu (six wired actions, clamped to the
  window, Escape / left-click outside dismiss) and a custom icon-button tooltip
  overlay (450 ms delay, clamped, flips sides, never covers its control).
- Converted job row action buttons and modal close buttons to painted `div()`
  buttons so hover/right-click reach BUI, and added tooltips to every
  icon-only button (toolbar overflow, row select, row remove, modal close).
- E2E `tools/e2e/menus-e2e.py` at 1280x800 via quiet-run + private Xvfb:
  24/24 checks pass (`docs/evidence/f4-menus/verify/report.json`).
- Gates via `tools/quiet-run.sh`: `cargo fmt --check` pass, `cargo clippy
  --all-targets -- -D warnings` pass, `cargo test` pass across the workspace
  (`rn-app` unit + all 12 integration test binaries, `rn-cli` including real
  Blender e2e, `rn-core`). The shared target dir let other workers overwrite
  rn-core and test binaries mid-run several times; each retry with
  `cargo clean -p rn-core` passed.
- `rn/f4-base` and Worker 1's layout-lint harness were not on origin when this
  worker finished; popup/tooltip checks live in `ui/tooltip.rs` +
  `ui/context_menu.rs` unit tests and `tools/e2e/menus-e2e.py`. Integration
  should wire these into `layout_lint` when it lands.
- Local `tools/quiet-run.sh` was created here because the shared base had not
  landed; it is left untracked and must be replaced by the base version.
- Docs updated: `docs/KNOWN_LIMITATIONS.md`, `docs/verification.md`,
  `docs/clipping-audit-2026-12-22.md`, `fixed.md`,
  `docs/evidence/f4-menus/README.md`, `docs/needs-user.md`.
- Pushed `rn/f4-menus`: `233805b` fix, `e05de3c` e2e + evidence, `35b1719`
  docs. CI does not trigger on `rn/**` pushes, so CI was run with
  `gh workflow run ci.yml --ref rn/f4-menus` (run [51165118654](https://github.com/BheeshamKS/render-night/actions/runs/51165118654)).
  Result: all jobs passed except **GUI E2E + Visual Regression** step
  "Verify Visual Baselines". The GUI E2E (headless X) step itself passed; the
  baseline compare failed because the committed baselines were captured before
  the 0.1.0 version bump (version label now `v0.1.0`, baseline shows
  `v0.1.0-alpha.7`, shifting the toolbar buttons) and because the row action
  buttons are now painted `div()` buttons. `main` at `a95d2d0` is also red with
  the same visual-baseline failure (run created 2026-12-22T19:15:09Z);
  baselines were not regenerated here to avoid conflicting with the layout
  worker's changes — refresh them once on `rn/f4-integrate`.
