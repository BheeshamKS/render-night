# Known limitations

Features that are **not** in the build, with what they need to come back.
Nothing here is a hidden stub: the UI no longer shows a button that does nothing.

## Tools tab

The Tools tab lists only tools with a working handler. In Phase F4 the
Format & Proxy Converter came back: it runs real `ffmpeg` jobs in the queue
engine (`JobKind::Convert`), with native folder pickers, progress, ETA, cancel,
persistence, history entries and the completion sound. Formats are limited to
the encoders the detected ffmpeg supports (MP4 H.264/H.265, ProRes, WebM,
1280 px H.264 intra-only proxy); when ffmpeg is missing the modal shows the
exact distro install command (for example `sudo pacman -S ffmpeg`).

| Tool | State | Why / what it needs |
| --- | --- | --- |
| Sequence Player | **Not in this build.** | `AppState::open_sequence_player` exists, but nothing ever loads a frame folder into it, so it would open an empty player. Needs a "choose frame folder" step (native folder picker) plus loading the decoded frames, then an e2e that steps through real PNGs. |
| Format & Proxy Converter | **Kept (Phase F4).** | Real ffmpeg converter job kind. Requires `ffmpeg` on PATH (and `ffprobe` only for the e2e test). See [docs/f4-tools-interface.md](f4-tools-interface.md). |
| Render Presets Manager | **Kept.** | It is real: create, export, import and copy overrides, all driven by `state.presets`. |

The Tools tab names the remaining removed tool so the limit is visible in the
app, not only here.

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
