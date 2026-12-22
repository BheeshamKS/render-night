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
| Quick Grade | **Kept (G2).** Opens a frame sequence in the Edit panel; edits stay in `.rn-grade/`. | Timeline playback (G3) and export (G4) are not built yet; see below. |

The Tools tab shows Quick Grade and the presets manager, and names the two
removed tools so the limit is visible in the app, not only here.

## Output path previews

The preview in the job editor expands `{project}`, `{scene}` and `{camera}`
from the blend file name and the job overrides. A token inside a path that came
straight from the `.blend` is left for Blender, as the file intended.

## Clipping

Menus, dropdowns and tooltips were reported clipped by the user. The popup
layer fix is not done in this phase; the audit and baselines are still open.

## Quick Grade (G2)

The Edit panel edits a still frame sequence and previews at proxy size (640 px
max). The following are not in the G2 build:

| Missing | What it needs |
| --- | --- |
| Timeline, filmstrip, graded playback, fps readout | Phase G3 |
| Export frames/video, overwrite rules, resume | Phase G4 |
| Mixer targeted adjustment tools (drag on image) | A targeted-picker UI on the viewer and hit-testing by band; mixer rows work |
| Alt+Y / Alt+Shift+Y top/bottom compare | Extra viewer split layouts; Original, Y and Shift+Y work |
| Preset rename, move and custom groups | Preset manager UI; save/delete/favourite, Amount and `.lcpreset` import/export work |
| Auto Fix and Auto B&W buttons | UI buttons over existing engine Auto paths; Auto light/colour and Auto WB preset work |
| Point-curve presets | Curve preset storage/UI; RGB/R/G/B point and 8 parametric curves work |
| Verified profile looks | Built-in profile parameter review (G6); the dropdown stores the profile id and re-renders |
| Live desktop picker clicks | Folder/preset pickers use native dialogs; headless e2e uses automation test seams |
| GUI GPU preview validation | GPU is exercised in `rn-grade` tests; the headless preview run used CPU |
