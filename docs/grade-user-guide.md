# Quick Grade user guide

Quick Grade is the colour grader inside Render Night. It grades a folder of
rendered frames (PNG, JPEG, TIFF or EXR sequence) with the vendored LightCraft
0.23.0 engine, shows a live preview and a timeline filmstrip, and exports a
graded image sequence (plus an optional video) through the normal queue.

## Open it

Quick Grade lives inside the merged **Sequence Viewer** (one tool for viewing,
grading and converting; there is no separate Grade, Player or Converter card).

1. Go to **Tools → Sequence Viewer → Open Sequence…**, or click **View Sequence**
   (or **View Render** for a video output) on a finished job row or its finish
   toast, or click the Preview dock frame. From a terminal use
   `render-night view <folder-or-file>`.
2. Pick the folder that holds the rendered frames with the native folder
   picker. Quick Grade discovers the numbered sequence and reports missing
   frames (gaps) without touching the source files.

The viewer has a bottom control bar: transport on the left (Play/Pause, J/K/L,
Prev/Next, Set In/Out), the scrub timeline in the middle, and timecode on the
right. **Export…** exports graded frames, or **Video only** runs the ffmpeg
converter on the source sequence.

![Grade screen](evidence/archive/grade-g6/screenshots/grade-edit.png)

## Edit

- **Left column:** presets grouped by style, Amount 0-200 %, favourites, user
  presets, import/export of `.lcpreset` files.
- **Centre:** viewer with zoom/pan (Fit, 100 %), histogram, clipping overlay
  (`J`), before/after (`\`), side-by-side (`Y`) and split (`Shift+Y`).
- **Right column:** Light, Color, Effects, Tone Curve, Detail and B&W sections.
  Every slider shows its real range; hover a slider for a tooltip with range,
  default and reset hint. Double-click a slider or value to reset it, type a
  value in the number field, drag a point on the tone curve or double-click a
  point to delete it.
- **Colour wheels:** drag to set hue/saturation, use the eye to bypass a wheel.
- **Undo/redo:** Ctrl/Cmd+Z and Ctrl/Cmd+Shift+Z (or the toolbar buttons).
- **A/B and versions:** slots A and B keep two looks; named versions (v1, v2,
  ...) are saved in `.rn-grade/vN.json` inside the sequence folder. Only that
  sidecar folder is written next to the frames; source frame bytes are never
  changed.

## Timeline and graded playback

Below the viewer is the timeline bar:

- Filmstrip thumbnails are rendered with the current grade (toggle **Timeline:
  Graded / Original**).
- Click or drag on the filmstrip to scrub. Step with Left/Right, jump to the
  In/Out point with Home/End.
- **Set In** / **Set Out** (keys `I` / `O`) restrict stepping and playback to a
  range; `X` clears both markers.
- **Play** or `Space` toggles playback; `K` stops, `L` cycles forward shuttle
  1x/2x/4x, and `J` cycles reverse shuttle while playing (`Shift+J` from a
  stop). When stopped, plain `J` still toggles the clipping overlay, like the
  LightCraft/Sequence Player shortcut.
- Playback shows frames presented per second and dropped frames. **Cache
  graded preview** renders the whole sequence into a RAM cache (192 MiB budget,
  parts farthest from the playhead are evicted first) so playback and scrubbing
  use cached frames. Changing any slider or the device clears the cache and
  renders the new look; the cache never rebuilds stale settings.
- Timecode is shown as `HH:MM:SS:FF` at 24 fps.

![Timeline with cached preview](evidence/archive/grade-g6/screenshots/grade-timeline.png)

## Device choice (GPU vs CPU)

The device menu has **Auto**, **GPU** and **CPU**. Auto benchmarks CPU and GPU
once per frame size, caches the faster device and uses the CPU on small frames
(480x320) or when the GPU is unavailable; see [grade-perf.md](grade-perf.md).
PNG 8-bit export uses the same display pipeline as the preview (GPU when
chosen). PNG/TIFF 16-bit, JPEG, TIFF 8-bit and EXR use the CPU linear float
path with deterministic triangular dither (seed = frame number), so exported
pixels stay within 2/255 of the preview on the same look. EXR is scene-linear
output.

## Export ("Grade export" job)

Click **Export…** in the Grade toolbar:

![Grade export modal](evidence/archive/grade-g6/screenshots/grade-export-modal.png)

- **Output folder:** defaults to a sibling folder `<source>_graded`. The app
  refuses any folder equal to or inside the source folder.
- **Format:** PNG 8-bit (default), PNG 16-bit, JPEG, TIFF 8-bit, TIFF 16-bit or
  EXR (linear float). A banding warning is shown for heavy grades on 8-bit
  output; it never blocks.
- **Render device:** Auto / GPU / CPU.
- **Also make a video file:** runs the app's existing ffmpeg converter on the
  graded sequence (MP4 H.264/H.265, ProRes, WebM or proxy preset). ffmpeg is
  resolved through the app's normal ffmpeg/ffprobe lookup, including the
  automatic download added on `main`.
- **Add to Queue** or **Add & Start** creates a real `grade` queue job with
  progress, ETA, pause/resume, stop, persistence, history and the normal sound
  and post-queue actions. If the app or CLI is killed, the job resumes from the
  first missing output frame; frames already written are skipped and temporary
  `.part` files are never left as final frames.

![Queue with grade job](evidence/archive/grade-g6/screenshots/grade-export-queue.png)

## CLI

```bash
render-night grade <input_dir> --settings <version|file.rngrade> [--preset NAME] \
  --out <dir> [--format png|png16|jpeg|tiff|tiff16|exr] [--device auto|gpu|cpu] \
  [--video mp4] [--video-preset mp4_h264|mp4_h265|prores|webm|proxy] \
  [--video-quality 18] [--jpeg-quality 92] [--fps 24]
```

- `--settings v1` reads `.rn-grade/v1.json` from the source folder;
  `--settings /path/look.rngrade` reads a `.rngrade` file.
- `--out` defaults to the sibling `<source>_graded` folder and may not be the
  source folder or inside it.
- Exit code 0 means all frames (and the video, when asked) were written; 1 is
  a failure or cancel; 2 is a usage error.

## Shortcuts

Open the shortcut sheet with `?`. Quick Grade shortcuts: Space (play/pause), K
(stop), L (forward shuttle 1x/2x/4x), J while playing / Shift+J (reverse
shuttle), Left/Right (step), Home/End (In/Out), I/O/X (set In, set Out, clear),
`\` (before/after), Y / Shift+Y (compare modes), Ctrl/Cmd+Z and
Ctrl/Cmd+Shift+Z (undo/redo), Ctrl/Cmd+0 (fit, Alt for 100 %), Escape (close
popup/session controls).

## What is not in this version (G5)

Masks, crop, Point Color and Calibration are not included. Animation and
dynamic masks are not supported; analysis stages are frozen per sequence by
sequence-stable mode.
