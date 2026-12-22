# Known limitations

Features that are **not** in the build, with what they need to come back.
Nothing here is a hidden stub: the UI no longer shows a button that does nothing.

## Tools tab

The Tools tab used to list three cards. Two had no handler at all, so the
buttons did nothing. They are removed from the UI (Phase F3, stage 6).

| Removed tool | Why it is not in this build | What it needs |
| --- | --- | --- |
| Sequence Player | `AppState::open_sequence_player` exists, but nothing ever loads a frame folder into it, so it would open an empty player. | A "choose frame folder" step (native folder picker) plus loading the decoded frames, then an e2e that steps through real PNGs. |
| Format & Proxy Converter | The transcoder was never implemented: no ffmpeg call, no progress, no cancel, no output path. | An ffmpeg worker with a job queue entry, progress and cancel, and a fixture-based e2e. ffmpeg is already detected by `--doctor`. |
| Render Presets Manager | **Kept.** It is real: create, export, import and copy overrides, all driven by `state.presets`. | Nothing. |

The Tools tab now shows only the presets manager and names the two removed
tools so the limit is visible in the app, not only here.

## Output path previews

The preview in the job editor expands `{project}`, `{scene}` and `{camera}`
from the blend file name and the job overrides. A token inside a path that came
straight from the `.blend` is left for Blender, as the file intended.

## Clipping and popups

The 2026-12-22 audit covers every reachable dropdown at 1100x700, 1280x800 and
1920x1080; all popups stay inside the window and flip upward when there is no
room below. Modal, toast and context-menu layers now sit above virtual-list
rows; job rows ellipsize long text and preflight warnings wrap. See
[docs/clipping-audit-2026-12-22.md](clipping-audit-2026-12-22.md).

BUI 0.5.1 has no tooltip widget, so icon-only buttons use a custom overlay
(`crates/rn-app/src/ui/tooltip.rs`): 450 ms hover delay, placed below/above or
beside the control, clamped inside the window with a 6 px gap and never covering
the control. Tooltips exist only on icon-only buttons (toolbar overflow, row
select tick, row remove, modal close); labelled buttons and kit `<select>` /
checkbox widgets have none.

The right-click context menu now works on job rows (BUG-11 fixed): right-click
on the row body or any painted row control opens a six-item menu clamped inside
the window; Escape or a left click outside closes it. BUI kit `<button>` widgets
still swallow right-click and hover, so job row action buttons and modal close
buttons are painted `div()` buttons. Menus exist only for job rows. Verified at
1280x800 by `tools/e2e/menus-e2e.py` (24/24 checks); flip placement and tiny
windows are unit-tested.

See also [docs/evidence/f4-menus/README.md](evidence/f4-menus/README.md).

## Known issues from 0.1.0 manual test (2026-12-22)

The user ran the 0.1.0 GUI from `main` (commit `6c97ac3`) on a CachyOS Linux
desktop. These issues are recorded for a later fix. The UI code is not changed
in this pass.

Screenshots:
[Queue screen with Job Settings open](evidence/manual-ui-2026-12-22/01-queue-ui-clipping-job-settings.png),
[Settings screen with Keyboard Shortcuts sheet open](evidence/manual-ui-2026-12-22/02-settings-keyboard-shortcuts-clipping.png).

### Heavy UI clipping and overlapping on Linux

At about 1280x800 and 1100x700 the UI draws buttons, labels and panels on top of
each other. Seen in the 0.1.0 GUI:

- The Queue toolbar row (**Set Cycles**, **Set EEVEE**, **Samples**, **Res**,
  **Reset Overrides**, **Remove Selected**, **Deselect**) overlaps the job card
  below it.
- The selected job card's toolbar row collides with the next row.
- The job card's left buttons overlap each other.
- On Settings, the Keyboard Shortcuts sheet sits over the settings rows, and its
  buttons collide with the text.
- In the Render Metrics box, the text `Resolution 1920 x 1080 (100%) Engine:
  Cycles · OptiX Memory...` is cut off at the bottom.
- The Preview dock title bar overlaps the bottom of the Settings content.

This contradicts the 2026-12-22 clipping audit above, which checked only
reachable dropdown popups and job rows on Xvfb. The manual test shows the
layout breaks at these sizes on the live desktop.

### Notification toast placement and limits

Not a blocker. Toasts now auto-dismiss (info about 4 s, warning about 8 s, errors
stay until closed), and can be closed with the x button, a click, or Esc. They sit
top-center under the toolbar so they do not cover Render Metrics or primary
controls. At most 3 are shown; older ones collapse into one clickable row. A toast
still covers the top queue rows while it is visible.

### Tools screen discoverability

The user could not find the Tools page or the grading page from the main
screen. Grading should be easy to reach inside Tools, and there should be an
easy way to go to the grading page after a render.

### Preview dock updates on frame completion, not live samples

The Preview dock now shows the last finished frame (PNG/JPEG/WebP/BMP/TGA/TIFF
natively, EXR tone-mapped to sRGB and labelled). There is no live sample buffer
during a render; the image updates when a frame finishes. Video output shows
"Video output: preview after the job finishes" and then the first frame extracted
by ffmpeg after the job completes.
