# Phase F4 menus worker — BUG-11 and icon tooltips

Branch: `rn/f4-menus` (base `a95d2d0`).

## Root cause of BUG-11

1. Nothing in `rn-app` ever set `state.context_menu`; there was no right-button
   listener on job rows or anywhere else.
2. BUI 0.5.1 kit `<button>` widgets consume button 3 and hover motion before BUI
   canvas events see them (`kit_window_x11.c`: `Button3` → `BK_context_menu` →
   widget press path; raw motion only reaches canvas). `window.rs`
   `widget_event` ignores PRESS/MOTION, and `on_click` fires for the left
   button only. Right-click over a kit button therefore never reached Rust.
3. BUI **does** deliver right-button presses to canvas elements through
   `on_mouse_down(MouseButton::Right, ..)` (`window.rs` maps button 3 to
   `MouseButton::Right`).

A full-window transparent `z_index` wrapper also erased all canvas content
painted below it (only kit widgets and higher layers remained visible), so the
menu is a headerless small `z_index(30)` panel and `ui/mod.rs` closes it from
the root body's left-click / Escape handlers instead of a backdrop.

## What changed

- `crates/rn-app/src/ui/context_menu.rs`: clamped menu (`MENU_W=190`,
  `MENU_H=200`) with six items wired to new state methods: Edit Job Settings,
  Duplicate Job, Copy Overrides, Paste Overrides, Reveal in Folder, Remove Job.
- `crates/rn-app/src/state.rs`: `context_menu` state, `open_context_menu`,
  `close_context_menu`, `duplicate_job`, `copy_overrides_from_job`,
  `paste_overrides_to_job`, `reveal_job_in_folder`; Escape closes the menu.
- `crates/rn-app/src/ui/job_row.rs`: row right-click handler (on the whole row,
  including its painted controls), row action buttons (select tick, Edit,
  remove, Basic mode/warnings chips, Resume) converted to painted `div()`
  buttons so hover and right-click reach BUI.
- `crates/rn-app/src/ui/modals.rs`: modal close buttons converted to painted
  `div()` buttons with tooltips.
- `crates/rn-app/src/ui/tooltip.rs` (new): custom tooltip overlay for icon-only
  buttons. 450 ms hover delay with `request_animation_frame` while pending,
  placement below → above → right → left, clamped to the window with a 6 px
  gap and never overlapping the control, `pointer_events_none`, `z_index(60)`.
  Unit tests cover below/above/right/bottom/right-edge and tiny windows.
- `crates/rn-app/src/ui/toolbar.rs`: overflow button tooltip
  ("Keyboard shortcuts (?)").
- `crates/rn-app/src/ui/mod.rs`: `app-root` id, Escape handler, left-click
  close, tooltip render layer, animation frames while a tooltip is pending.
- `tools/e2e/menus-e2e.py`: repro and verify phases with real X11 input.

## Evidence

- `repro/` — unfixed build (commit `a95d2d0`): right-click at (640, 100) opens
  no menu (`report.json` `menu=None`, before/after screenshots).
- `verify/` — fixed build at 1280x800, `report.json` `"ok": true`, **24/24
  checks pass**:
  - right-click opens the context menu; stays inside the window; has all six
    items;
  - menu Edit opens the editor; right-click over the painted Edit button opens
    the menu; click outside closes it; painted Edit click opens the editor;
  - right-edge right-click clamps inside the window; Escape closes the menu;
  - menu Duplicate duplicates the job; painted row remove removes a job; menu
    Remove removes a job;
  - tooltip waits for the hover delay; overflow tooltip appears after delay;
    stays inside the window; does not cover its control; hides on leave;
  - row remove tooltip appears, stays inside, does not cover its control;
  - bottom-row select tooltip appears inside the window and does not cover its
    control.
- Screenshots in `verify/`: `01-after-right-click.png` (menu over full UI),
  `02-editor-from-menu.png`, `03-menu-near-right-edge.png`,
  `03b-after-escape.png`, `04-duplicated-from-menu.png`,
  `04b-removed-from-menu.png`, `05-overflow-tooltip.png`,
  `06-remove-job-tooltip.png`, `07-bottom-row-tooltip.png`.

## Reproduce

```sh
# build first (shared target; copy binaries to a private path because other
# workers can overwrite target/debug/render-night-gui at any time)
tools/quiet-run.sh cargo build -p rn-app --bin render-night-gui -p rn-mock-blender --bin rn-mock-blender
mkdir -p /tmp/rn-f4-menus-bin && cp "$CARGO_TARGET_DIR"/debug/{render-night-gui,rn-mock-blender} /tmp/rn-f4-menus-bin/

tools/quiet-run.sh tools/e2e/xvfb-session.sh --display :113 --size 2000x1200 -- \
  python3 tools/e2e/menus-e2e.py --phase verify \
  --out "$PWD/docs/evidence/f4-menus/verify" \
  --binary /tmp/rn-f4-menus-bin/render-night-gui \
  --mock-blender /tmp/rn-f4-menus-bin/rn-mock-blender
```

Unit tests: `cargo test -p rn-app --lib`.

## Limits

- BUI 0.5.1 has no native tooltip; the overlay is custom. Only icon-only
  buttons have tooltips (labelled buttons and kit `<select>`/checkbox widgets do
  not).
- Right-click menu exists only for job rows. Kit `<button>` widgets elsewhere
  still swallow right-click; converting more controls is possible the same way
  if a menu is added for them.
- Tooltip/menu e2e covers 1280x800. Flip-above/beside and tiny-window clamping
  are unit-tested only.
- The shared `CARGO_TARGET_DIR` is used by several workers at once: rn-core
  artifacts for other branches can appear mid-build (`QueueEvent::FrameDone`
  non-exhaustive match) and the shared binaries can be overwritten. Run
  `cargo clean -p rn-core` before a gate and copy binaries before an e2e.
- The right side of a low job row can sit under stacked toasts because toasts
  never expire (BUG-18); the bottom-row tooltip check uses the left select
  tick for that reason.
