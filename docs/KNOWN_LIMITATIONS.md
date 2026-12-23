# Known limitations

Features that are **not** in the build, with what they need to come back.
Nothing here is a hidden stub: the UI no longer shows a button that does nothing.

## Tools tab

The Tools tab shows three cards (Phase F4, Worker 3). Every card has a
working handler.

| Tool | State | What it needs |
| --- | --- | --- |
| Sequence Player | **Real.** Loads a frames folder through the native folder picker, detects the sequence pattern, decodes real PNG frames and plays/steps them. Also opens from toasts, History rows, finished job rows and the Preview dock. See [f4-tools.md](f4-tools.md). | Nothing for the load step. |
| Format & Proxy Converter | **Entry point only.** The Tools card, toast, History and job-row `Convert` buttons call `AppState::open_converter` / `open_converter_for_folder` and store `converter_request`. Worker 4 owns the conversion job (`rn.f4-convert`): no ffmpeg call, progress, cancel or output path yet. | Worker 4 replaces the `open_converter` / `open_converter_for_folder` body with the real converter screen or job enqueue. ffmpeg is already detected by `--doctor`. |
| Render Presets Manager | **Real.** Create, export, import and copy overrides, all driven by `state.presets`. | Nothing. |

Quick Grade has no card or action in this build because base has no Grade
screen. `tools_view::QUICK_GRADE_ENTRY_AVAILABLE = false` reserves the entry
point; Quick Grade is on the unmerged `rn/grade-g0` branch.

Drop-in notes for other F4 workers (toast widget, Preview dock, context
menus/tooltips, layout lint) are in [f4-tools.md](f4-tools.md).

Not verified on a live desktop: the native folder picker in the GUI e2e is
driven through `RN_TEST_FOLDER` / `RN_TEST_FILES`, not a real dialog.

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

There are no tooltip widgets in the current UI. The right-click context menu is
still not reachable in BUI (BUG-11), so tooltip and context-menu clipping stay
UNVERIFIED.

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

### Notification toast does not close

The "Added 1 .blend file(s) to queue" toast stays on screen and does not go away.
It stays over the Preview area and covers the Render Metrics box.

### Tools screen discoverability

The user could not find the Tools page or the grading page from the main
screen. Grading should be easy to reach inside Tools, and there should be an
easy way to go to the grading page after a render.

### Preview dock shows a placeholder, not the frame

The live render buffer shows a placeholder box and the text
`Live Render Buffer (1920x1080 · RGBA 32-bit float) Frame 1 of 1 Sample 45/128`
instead of the actual rendered frame. No preview image appears at the bottom.
