# Known limitations

Current truth for `main` after the Phase F4 merge, plus the Dec 2026
overhaul branches (`rn/oh-perf`, `rn/oh-viewer`, `rn/oh-wiring`).
Nothing here is a hidden stub: every control in Settings, History, Queue, Job
Settings, the Render Presets Manager and the top bar has a real handler, or is
visibly disabled with a tooltip.

## Wiring, dead controls and settings persistence (`rn/oh-wiring`)

- **Settings page controls are wired and persist.** Every field writes
  `settings.json` in the app data folder and is read on the next start:
  Default Samples, Default Resolution %, Compute Device Preference, Crash
  Retry Policy, Background Worker Threads, RAM Frame Cache Budget (GB),
  Completion Volume, Mute Audio Alerts, Default Action When Queue Finishes
  (including `Close App`), Cancel Countdown Duration, Pre-Flight Mode and the
  new Viewer Default Proxy. `+ Locate Blender Executable…` opens the native
  picker. Old values that no longer match a dropdown option fall back to a
  valid one instead of showing an empty control.
- **History search and status filter** filter the list live, and the
  `N/M runs` chip and empty state follow the filtered set.
- **All Settings (RNA)** widgets now write the job override map. ENUM
  dropdowns, BOOLEAN checkboxes, INT/FLOAT fields and sliders, and STRING
  fields each call `set_job_override`. A property whose RNA type is not a
  settable scalar or enum (pointer, collection and similar) is shown disabled
  and labelled `read-only`, with a tooltip that says Blender will not accept it
  as an override. `Read-only` is inferred from the type because the inspect
  schema does not carry a `read_only` flag.
- **Frame Range mode** (Scene Default / Range / Single Frame) is now a visible
  selector in the Job Settings drawer instead of a hidden enum path.
- **Render Presets:** the Job Settings drawer has `Save as Preset…`; the Render
  Presets Manager has working Export JSON and Import JSON through the native
  file dialog, and Delete needs a second click (the button changes to
  `Confirm delete`).
- **Top bar:** the `! N warnings` chip switches to the Queue and opens the
  pre-flight banner. `Start Queue` is disabled with an explanatory tooltip when
  the queue is empty.
- **Copy details** on the Basic Mode dialog writes the failure reason and log
  path to the real system clipboard. It needs `wl-copy` or `xclip` on Linux;
  when neither exists the toast says the clipboard was not reachable. The
  Windows/macOS clipboard path is UNVERIFIED.
- **Stale copy:** the Preview dock says "Click to open in Sequence Viewer"; the
  Queue first-run hint is the new text and its dismissal persists; the
  shortcut sheet says Sequence Viewer. The DPX fallback decoder is untouched.
- Old screenshots in `docs/evidence/archive/f4-tools/e2e/` and
  `docs/evidence/archive/grade-g6/screenshots/` moved to `docs/evidence/archive/`
  because they show the pre-overhaul UI.
- **Remaining honest gaps:**
  - The Viewer Default Proxy value is stored and exposed; the decoder that
    consumes it is Agent 1's work (`rn/oh-perf`) and is merged at integration
    time. Until then the stored value has no effect on decoding.
  - Likewise, Background Worker Threads and the RAM Frame Cache Budget are
    stored; feeding the bounded worker pool and the frame caches is Agent 1's
    work.
  - Settings persistence was written before Agent 1's config fields landed. If
    both branches touch `state.rs`, the merge keeps one field per setting.
  - Every check for this branch ran headless (Xvfb) or as a unit/integration
    test. A live KDE desktop was not driven for these controls.

## Sequence Viewer merge (branch `rn/one-viewer`)

- Tools has exactly two cards: **Sequence Viewer** and **Render Presets
  Manager**. There is no separate Grade, Player or Converter entry point.
- The old player screen is only a fallback for image formats the grader cannot
  decode (for example DPX, scanned with `dpx` but not previewed by the viewer).
- PPM and other non-previewable sequences cannot be opened in the viewer; use
  PNG/JPEG/TIFF/EXR for view, grade and video export.
- Video files opened as **View Render** or from `render-night view <file>` are
  first extracted to PNG frames with ffmpeg under `<data>/viewer/`; a long
  video takes time to prepare and leaves those extracted frames in the app data
  folder (no cleanup yet). Without ffmpeg the app shows its normal missing-ffmpeg
  toast.
- Folder/file drop onto the window has no toolkit drag-drop event. The same
  input works through the folder picker, the desktop entry (`%F`), a positional
  GUI argument, `render-night view <path>`, and from finished job rows/toasts.
- The export modal's **Video only** mode runs ffmpeg on the **source** frames
  (not graded frames); to get a video of the grade use **Graded images** with
  **Also make a video file**.
- The interactive converter form (`ModalState::Converter`) and the old
  Sequence Player remain in code behind the scenes; their UI entry points are
  gone. Their unit tests still guard the job/player logic.

## Automatic ffmpeg/ffprobe setup (branch `rn/deps-auto`)

The user installs nothing. On start the app resolves each tool in this order:
`RN_FFMPEG_BIN` / `RN_FFPROBE_BIN` override, a working binary on `PATH`, then a
pinned static build in its own data folder (`<data>/tools/ffmpeg-<version>/`).
When nothing works, the converter modal shows a real button that downloads the
build: it writes only into that folder, calls the system `curl`, never a package
manager, never `sudo`.

- Pinned assets (fixed URL + SHA-256 + size in
  `crates/rn-core/src/deps/manifest.rs`): BtbN FFmpeg-Builds autobuild
  `2026-12-23-12-40` (`N-130592-g2f9b44c128`, GPL, ffmpeg + ffprobe) for Linux
  x86_64 and Windows x86_64; evermeet 9.1 for macOS x86_64; martin-riedl 9.1
  for macOS arm64.
- The download is verified against the pinned SHA-256 and unpacked into a
  temporary folder that is renamed into place, so a partial or damaged
  download never leaves a runnable-looking binary.
- The download needs `curl`, which ships with Linux, macOS and Windows 10+.
- Offline or a failed checksum: the modal says so in plain words, keeps a
  Retry button, and keeps the `sudo pacman -S ffmpeg` line as the last resort.
  Nothing fails silently.
- Limitations:
  - Only x86_64 Linux/Windows and x86_64/arm64 macOS are pinned. Any other
    platform (for example arm64 Linux) gets a clear "install ffmpeg with your
    package manager" message instead of a download.
  - A working `ffmpeg` on `PATH` is trusted as is; the app does not re-verify
    its version or its encoders beyond `ffmpeg -encoders`.
  - The ffprobe step is best effort: when only ffprobe fails, ffmpeg still
    works and only output probing is missing.
  - CI never downloads (the pinned host is third-party). The resolver,
    checksum, extraction and Retry states are unit-tested with a fake fetcher;
    the real download is proven locally, see
    [evidence/deps-auto](evidence/deps-auto/README.md).
  - The native folder picker still depends on the desktop's dialog backend
    (rfd/portal, zenity or kdialog). That is a system component and is not
    downloaded by the app; the picker shows its install hint when none exists.

## Layout lint and clipping fixes (merged from `rn/f4-layout`)

The 0.1.0 manual-test clipping on the user's KDE desktop was reproduced on
private Xvfb and documented with the root causes in [f4-repro.md](f4-repro.md).
`rn/f4-layout` (now merged into `main`) adds
`render-night-gui --layout-lint` and fixes the bugs it found:

- **Layout lint:** `--layout-lint` checks 19 screen states (queue empty, queue
  with 3 jobs, job editor, render metrics, dock console, dock frame times,
  Settings, Settings + dock, Keyboard Shortcuts, History, Tools, context menu,
  tooltip, Sequence Player, converter, converter-no-ffmpeg, modal, toast,
  selected + toast) over a size x scale matrix
  and below-minimum sizes. Rules: control overlap, child outside parent, text
  overflow/wrap/ellipsis, paint outside the window, floating layer stacking
  (modal above page controls, toast over queue rows only and never the dock,
  tooltip never over a control, context menu below modals), and the resize
  hint. Reports: [f4-layout README](evidence/f4-layout/README.md).
  The reduced matrix (3 sizes x 2 scales) runs in CI; the full matrix
  (5 sizes x 4 scales) runs nightly.
- **Queue bulk bar / Job Settings overlap:** fixed. The bulk bar wraps to two
  rows at 1100x700 and 1280x800 and stays left of the drawer; the work area,
  queue/history lists and dock have `min_w/min_h(0)`.
- **Dock / Render Metrics clipping:** fixed. Render Metrics scrolls and wraps
  inside the 240 px dock, the preview image is 88 px high and the canvas clips
  its content; the expanded dock no longer covers Settings or the editor.
- **Modal stacking:** fixed through a local patch to BUI 0.5.1
  (`vendor/blenderui`, see `PATCH.md`): kit controls covered by a later paint
  layer or cut by a clip are no longer painted. The Keyboard Shortcuts modal
  and other modals are clean over the Settings page.
- **Toast:** moved from top-centre to bottom-centre above the monitor dock, so
  it no longer covers the bulk bar buttons or the top queue row. It can still
  cover lower queue rows while visible (info toast about 4 s, warning about
  8 s, error until closed).
- **Below-minimum window:** below 1000x640 logical px the window shows
  "Window is too small" with the current size instead of the broken layout.
- **Scale 1.25 / 1.5 / 2.0:** at those scales many physical window sizes are
  below the 1000x640 logical minimum (for example 1100x700 at 1.5 is 733x467),
  so they show the resize hint. The sizes from the manual test at scale 1.0 are
  all lint-clean.

Limitations that remain:

- **Real-desktop layout is still UNVERIFIED.** Every lint run and screenshot
  used a private Xvfb, including the real-window lint mode. The user's KDE
  desktop has not been checked. Steps: [needs-user.md](needs-user.md) section 4.
- The lint checks geometry and paint order, not pixels. Visual regressions are
  covered by `tools/e2e/gui-e2e.py --mode verify` against the baselines in
  `tests/visual/baseline/`.
- The nightly full headless matrix job exists in `nightly.yml` but has not run
  yet. CI runs the reduced matrix.
- Real ffmpeg tests skip when ffmpeg is not installed. CI runners do not ship
  ffmpeg and never download it, so the real converter output (MP4 H.264/H.265,
  ProRes, WebM, 1280 px proxy, stitch to MP4) is proven locally only; CI checks
  the code paths that do not need ffmpeg. The app's own download has its own
  local proof in [evidence/deps-auto](evidence/deps-auto/README.md).
- **Stitch to MP4 when finished** (optional, off by default) is fixed at
  24 fps, H.264, CRF 18. The converter modal exposes fps and CRF; the stitch
  post-step does not.
- A converter job that was Active when the app quit comes back as Pending and
  converts again on restart.
- Headless lint opens one window per process (`tools/e2e/layout-lint.py`).
  Opening many headless windows in one process keeps each window's decoder
  threads and a state runtime alive, and BUI text layout of a later screen
  becomes very slow. The runner starts one process per screen; the real-window
  mode reuses one window on one state at a time.

## Tools page, Sequence Player and Converter (merged from `rn/f4-tools`)

Tools is reachable from the main screen: Tools is a top-level nav item and a
first-run Queue hint points to the Tools page. The Tools page has three real
cards: Sequence Player, Format & Proxy Converter and Render Presets Manager.
See [f4-tools.md](f4-tools.md) and [f4-tools-interface.md](f4-tools-interface.md).

| Tool | State | Notes |
| --- | --- | --- |
| Sequence Player | `AppState::open_sequence_player` exists, but nothing ever loads a frame folder into it, so it would open an empty player. | A "choose frame folder" step (native folder picker) plus loading the decoded frames, then an e2e that steps through real PNGs. |
| Format & Proxy Converter | The transcoder was never implemented: no ffmpeg call, no progress, no cancel, no output path. | An ffmpeg worker with a job queue entry, progress and cancel, and a fixture-based e2e. ffmpeg is already detected by `--doctor`. |
| Render Presets Manager | **Kept.** It is real: create, export, import and copy overrides, all driven by `state.presets`. | Nothing. |
| Quick Grade | **Kept (G2).** Opens a frame sequence in the Edit panel; edits stay in `.rn-grade/`. | Timeline playback (G3) and export (G4) are not built yet; see below. |

The Tools tab shows Quick Grade and the presets manager, and names the two
removed tools so the limit is visible in the app, not only here.
| Sequence Player | **Real.** Native folder picker loads a frame folder; prefix/digit-width/suffix pattern detection; decode pool, ring buffer, RAM cache; step, play/pause, scrub timeline, HUD, Fit/100%. Opens from Tools, Preview dock (frame click at that frame, and Choose Frames Folder), completion toast View Frames, History row, finished job row. | Real desktop native dialog is UNVERIFIED (e2e uses `RN_TEST_FOLDER` / `RN_TEST_FILES`). |
| Format & Proxy Converter | **Real.** ffmpeg job kind (`kind: convert`): MP4 H.264/H.265, ProRes, WebM and 1280 px H.264 proxy; native folder pickers (`pick_input_folder` / `pick_frame_folder`); progress and ETA; Stop cancels ffmpeg; persisted queue job; history entry; when no ffmpeg is found the modal offers its own pinned download (progress bar, Retry, distro command only as the last resort). The modal opens from the Tools card, the finish toast "Convert to video" and history Re-add. | Finds `ffmpeg` on PATH or downloads a pinned static build into the app data folder (see the automatic tools section above). The GUI offers only presets whose encoder the local ffmpeg lists. fps and CRF are the quality controls. Real desktop folder dialog is UNVERIFIED. |
| Stitch to MP4 when finished | **Working, optional, off by default.** Job Settings toggle `btn-toggle-stitch-mp4`; after a Blender job renders its frames, the same converter code path makes `<project>.mp4` in the output folder before the job is Done. | Fixed at 24 fps, H.264, CRF 18 (not editable per job). |
| Render Presets Manager | **Real.** Create, export, import and copy overrides, driven by `state.presets`. | Nothing. |

Quick Grade / the grading page is **not in this build** because base has no
Grade screen. `tools_view::QUICK_GRADE_ENTRY_AVAILABLE = false` reserves the
entry point; no Grade card or action is shown. `rn/grade-g0` was not touched.

## Output path previews

The preview in the job editor expands `{project}`, `{scene}` and `{camera}`
from the blend file name and the job overrides. A token inside a path that came
straight from the `.blend` is left for Blender, as the file intended.

## Popups, tooltips and context menu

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
The 2026-12-22 clipping audit ([notes](clipping-audit-2026-12-22.md),
[report](evidence/clipping-audit-2026-12-22/report.json)) covers only the
reachable dropdown popups at 1100x700, 1280x800 and 1920x1080.

- **Right-click context menu (BUG-11) fixed.** Right-click on a job row body
  or any painted row control opens a six-item menu clamped inside the window;
  Escape or a left click outside closes it. BUI kit `<button>` widgets swallow
  right-click and hover, so job row action buttons and modal close buttons are
  painted `div()` buttons. Menus exist only for job rows. Verified at 1280x800
  by `tools/e2e/menus-e2e.py` (24/24 checks); flip placement and tiny windows
  are unit-tested. See [evidence/f4-menus](evidence/f4-menus/README.md).
- **Tooltips.** BUI 0.5.1 has no tooltip widget, so icon-only buttons use a
  custom overlay (`crates/rn-app/src/ui/tooltip.rs`): 450 ms hover delay,
  placed below/above or beside the control, clamped inside the window with a
  6 px gap and never covering the control. A tooltip clears on pointer leave,
  on any mouse press, on window focus loss, on a key press, when its control is
  removed, and after a 5 s timeout (`153f6cc`). Tooltips exist only on
  icon-only buttons (toolbar overflow, row select tick, row remove, modal
  close); labelled buttons and kit `<select>` / checkbox widgets have none.
- The context menu and tooltip overlays used to be covered by page kit controls
  in the same way the modal was; the vendored BUI patch fixes that for kit
  controls under a floating layer. Both overlays are covered by layout-lint
  screen states (`context-menu`, `tooltip`) and by two rule-e checks from
  `rn/f4-tools`: `e:tooltip-covers-control` (the tooltip must not cover any
  interactive control) and `e:menu-above-modal` (the context menu must paint
  below modals).

## Resolved from the 0.1.0 manual test (2026-12-22)

The user ran the 0.1.0 GUI from `main` (`6c97ac3`) on a CachyOS KDE desktop.
Ground truth screenshots:
[Queue screen with Job Settings open](evidence/manual-ui-2026-12-22/01-queue-ui-clipping-job-settings.png),
[Settings screen with Keyboard Shortcuts sheet open](evidence/manual-ui-2026-12-22/02-settings-keyboard-shortcuts-clipping.png).

| Manual-test issue | Status | Evidence |
| --- | --- | --- |
| Notification toast ("Added 1 .blend file(s) to queue") stayed on screen | **Fixed** on `rn/f4-display`, merged in `rn/f4-integrate`. Info toasts auto-dismiss after about 4 s, warning after about 8 s, errors stay until closed; close button, click and Esc dismiss; at most 3 show, older ones collapse. Toasts first sat top-centre; on `rn/f4-layout` they sit bottom-centre above the dock and no longer cover the bulk bar or toolbar. The stack is a tight 420 px column: BUI 0.5.1 repaints the bounding box of an absolutely positioned overlay from the window background, so a transparent full-width wrapper erased the row title and nav badge on the first frame after "Add .blend" (fixed in `a46b88c`; baselines refreshed). | [after 5.5 s idle](evidence/f4-display/mock/02-toast-after-idle-5.5s.png), [demo toast bottom-centre](evidence/f4-layout/96dpi-1100x700/01-selected-toast.png), [e2e report](evidence/f4-display/mock/report.json), [unit log](evidence/f4-display/unit-f4-display.log) |
| Preview dock showed a placeholder instead of the frame | **Fixed** on `rn/f4-display`, merged. The dock shows the last finished frame (PNG/JPEG/WebP/BMP/TGA/TIFF natively, EXR tone-mapped and labelled); video shows a waiting text then an ffmpeg thumbnail after completion. No live sample buffer during a render; the image updates when a frame finishes. | [PNG](evidence/f4-display/mock/preview-png.png), [EXR](evidence/f4-display/mock/preview-exr.png), [real Blender frame](evidence/f4-display/mock/real/real-blender-preview.png), [README](evidence/f4-display/README.md) |
| Right-click context menu unreachable in BUI (BUG-11) | **Fixed** on `rn/f4-menus`, merged. | [evidence/f4-menus](evidence/f4-menus/README.md) |
| Heavy UI clipping and overlapping on Linux | **Fixed** (`rn/f4-layout`, merged), lint-clean on Xvfb; real desktop UNVERIFIED. | [f4-layout README](evidence/f4-layout/README.md), [f4-repro.md](f4-repro.md) |
| Tools page / grading page hard to find | **Tools fixed** (`rn/f4-tools`, merged: nav item, Queue hint, real card grid); grading is not in this build (no Grade screen, `rn/grade-g0` untouched). | [f4-tools.md](f4-tools.md), [Tools hint](evidence/archive/f4-tools/e2e/01-empty.png), [Tools cards](evidence/archive/f4-tools/e2e/01b-tools-cards.png) |

## Quick Grade (G2-G4, G6)

- **G5 is not included.** Masks, crop/reframe, Point Color and Calibration are
  not in this release.
- **No animation or dynamic masks.** The grade is static per sequence, or per
  clip range by exporting parts with different `.rn-grade` versions. Analysis
  stages (Auto, histogram-based helpers) are frozen per sequence so results
  are stable across frames.
- **G6 fixtures are small.** The repo has one real EEVEE frame (32x32) and one
  real Cycles frame; there is no real 24-frame EEVEE sequence. Preview,
  timeline, cache and export tests use the synthetic 24-frame sequence plus
  those real single frames. The preset review (`docs/grade-preset-review.md`)
  uses the same inputs; repeat it on real animation before tuning thresholds.
- **8-bit output can band.** Strong grades (heavy curves, pushed shadows) on
  8-bit sky/soft gradients can band. The export dialog warns; use PNG/TIFF
  16-bit or EXR to avoid it.
- **EXR and 16-bit are CPU-only.** They use the linear float path with
  deterministic triangular dither (seed = frame number); GPU preview and GPU
  8-bit PNG export use the display path, so pixels can differ from the CPU
  linear path by a few levels on extreme colours.
- **Auto device choice** benchmarks once per pixel size in memory and does not
  persist across restarts. Small frames (480x320) pick CPU.
- **Timeline thumbnails** decode at strip resolution; the viewer decodes the
  full frame for the playhead and on zoom. Full-frame 4K/8K EXR scrubbing on
  CPU without the cache can be slow; use **Cache graded preview**.
- **Cache budget is 192 MiB of RGBA8 thumbnail-like preview data.** Larger
  sequences only cache the parts around the playhead; cached parts are evicted
  farthest-from-playhead first and the cache clears on any edit or device
  change.
- **Video export** reuses the app's ffmpeg converter/ffprobe resolver. If
  ffmpeg is missing, the normal auto-download starts; without network the
  video step reports a clear error and the graded frames are still written.
  Video step has no separate progress bar inside the grade job (it shows as a
  finalising step).
- **J key.** Plain `J` toggles the clipping overlay when stopped and reverse
  shuttles only while playing (or with `Shift+J` from a stop), preserving the
  existing Grade clipping-overlay behaviour.
- **Preset list.** Five built-in LightCraft presets are hidden after the G6
  review (`docs/grade-preset-review.md`); their definitions remain in the
  vendored engine and user/imported presets are never filtered.
- **`--doctor` grade lines** report the app's rn-grade version, upstream pin,
  adapter and Auto decisions; they do not run a GPU render benchmark.
- **GUI export e2e** runs on Xvfb with the CPU device and the mock Blender; the
  GPU export path and real desktop window are covered by local runs only.
- **Hosted macOS runner queue cancellation.** On the `main` CI run
  [51599199708](https://github.com/BheeshamKS/render-night/actions/runs/51599199708)
  (merge `e85e64a`), `Build Application (macos-latest)` was cancelled again by
  the hosted macOS runner queue. The same job passed on rerun in branch run
  [51501488245](https://github.com/BheeshamKS/render-night/actions/runs/51501488245)
  (25/25 jobs success), so this is a runner-availability limit, not a build
  failure. It was not chased further.

## Preview decode and disk frame cache (perf round 2, `rn/oh-perf2-decode`)

- **BUI 0.5.1 has no EXR decoder.** Its `BKImBuf` decoders cover PNG, GIF, BMP,
  TGA, QOI, JPEG, WebP, Radiance HDR, PNM and SVG only. EXR previews still use
  the `exr` crate (full buffer, CPU-only).
- **PNG still decodes at full size before downscaling.** Neither the `image`
  crate nor BUI's Wuffs build decodes PNG directly at a smaller size; BUI's PNG
  path measured about 2x slower than the `image` crate here (1080p: 60 ms vs
  24 ms), so PNG stays on `image` with one RGBA buffer and a tight nearest
  downscale. A cold PNG scrub is about 36-40 ms median; JPEG DCT scaling is
  used where the source is JPEG.
- **Disk frame cache** lives in `<app data>/viewer/frame-cache/` as small JPEGs
  (quality 88; 320/480/640/960/1280 px edges) keyed by source path, mtime,
  size and edge. It is capped at `memory_cache_budget_gb` clamped to 192 MiB ..
  2 GiB. An entry is written by one background writer thread, so a scrub back
  to the same frame within a few milliseconds of the first one can miss.
- **Repeat speedups are moderate, not 10x:** warm scrub is about 11-17 ms p95
  (~3-4x over cold), and re-opening a 4K sequence is about 31-36 ms (~5-6x),
  because the first preview still encodes its proxy PNG and runs the first
  grade for the new session.

## Video proxy, dock console and merged caches (perf round 2, `rn/oh-perf2-video` and `rn/oh-perf2-integration`)

- **Video proxy still extracts the whole clip with one ffmpeg process.** The
  viewer shows the first two frames at about 0.42 s, but a 240 frame 4K clip
  takes about 1.6 s to finish. A clip whose first keyframe is late shows its
  first frame only after that keyframe is extracted.
- **The frame list is rescanned every 150 ms while a proxy builds.**
  `GradeSession::refresh_sequence()` walks the proxy folder during the build;
  it is cheap for typical clips but grows with the frame count.
- **Per-frame grade settings JSON clone/hash during playback was not changed.**
  It was suspected but not measured in round 2.
- **Both disk caches share `<app data>/viewer/`.** The frame cache is
  `frame-cache/`, the video proxies are `proxy-<key>/`; video cleanup only
  removes `proxy-*` folders now (it used to delete the sibling `frame-cache/`
  folder when the two branches were merged).
- **Not tested on a real Wayland session or on Windows.** All e2e runs use
  Xvfb (X11).

## Video proxy speed (perf round 3, `rn/oh-perf2-integration`)

- **First proxy frame is about 230 ms, not under 200.** ffmpeg start is about
  70 ms, opening and parsing a 4K input about 100 ms, then the first decode and
  JPEG encode. `-threads 4` reaches 167-209 ms but makes the full extraction
  about 10% slower, so default threads stay.
- **Full extraction of a 240 frame 4K clip is about 1073-1104 ms, not under
  800.** The 4K H.264 decode alone is 750-869 ms with every core. A second
  ffmpeg process on the two halves measured 1492-2397 ms (slower), and VAAPI
  decode measured 1309-1330 ms (the frame download costs more than the decode
  saves). A faster path needs a hardware decoder that can hand frames back
  cheaply, or a proxy at a smaller edge.
- **Proxy edge stays 1280 px.** A smaller edge would cut the JPEG encode but
  not the 4K decode, which is the real cost.
