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

There are no tooltip widgets in the current UI. The right-click context menu is
still not reachable in BUI (BUG-11), so tooltip and context-menu clipping stay
UNVERIFIED.
