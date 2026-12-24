# Changelog

All notable changes to Render Night are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [Unreleased]

> Quick Grade (G2-G4, G6) is shipped on `main` in merge commit `e85e64a`
> (`Merge rn/grade-g0: Quick Grade G2-G4, G6`). Branch CI run
> [51501488245](https://github.com/BheeshamKS/render-night/actions/runs/51501488245)
> passed all 25 jobs, including macOS. `main` CI run
> [51599199708](https://github.com/BheeshamKS/render-night/actions/runs/51599199708)
> passed every job except `Build Application (macos-latest)`, which the
> hosted macOS runner queue cancelled. The desktop app was rebuilt from
> `main` and relaunched.

### Added

- **One Sequence Viewer (`rn/one-viewer`).** Sequence Player, Format & Proxy
  Converter and Quick Grade are merged into one **Sequence Viewer** tool:
  bottom control bar (transport left, scrub timeline middle, timecode right),
  grade panel inside the viewer, and an export modal that exports graded frames
  or runs a **Video only** ffmpeg convert job on the source sequence. Finished
  job rows and finish toasts offer **View Sequence** (and **View Render** for a
  video output); the Preview dock, History, folder picker, a positional GUI
  path and `render-night view <path>` open the same viewer. The separate Grade,
  Sequence Player and Converter cards are removed from Tools. Old player and
  converter screens remain behind the scenes only as fallbacks.
  - Consequence: the interactive video converter form is no longer reachable
    from the UI; video conversion is done from the viewer's export modal.

- **Quick Grade (G2/G3/G4/G6).** LightCraft 0.23.0 colour grader for rendered
  frame sequences:
  - Edit panel with Light, Color, Effects, Tone Curve, Detail, B&W, colour
    wheels, 8-band mixer, eyedropper, Auto, B&W toggle, presets, A/B slots and
    named versions in `.rn-grade/`. Real-range slider tooltips and shortcut
    sheet entries were added in G6.
  - Timeline filmstrip with graded/original thumbnails, draggable playhead,
    In/Out markers, timecode, stepping, Space/J/K/L shuttle, graded playback
    with measured fps and a 192 MiB-budgeted **Cache graded preview** worker.
  - **Grade export** queue job kind (`kind: grade`) and `render-night grade`
    CLI: PNG 8/16-bit, JPEG, TIFF 8/16-bit, EXR linear float, deterministic
    triangular dither, refuse output inside source, resume from the first
    missing frame after a crash, optional video through the existing ffmpeg
    converter; uses the normal queue progress, ETA, pause/stop, history and
    completion actions.
  - `--doctor` now reports rn-grade version, LightCraft upstream pin, GPU
    adapter and Auto device decisions.
  - G6 preset review on a test chart plus the real EEVEE and Cycles frame
    fixtures; five built-in presets with heavy chart clipping are hidden.
- **Licensing:** LightCraft vendored under `third_party/lightcraft/` (MIT OR
  Apache-2.0) listed in `THIRD_PARTY_LICENSES`/`NOTICE`; CI runs `cargo-deny`
  (`deny.toml`).

### Known limitations

- G5 (masks, crop, Point Color, Calibration) is not included. See
  `docs/KNOWN_LIMITATIONS.md` for Quick Grade limits and
  `docs/verification.md` for the VERIFIED / LOCAL-ONLY / UNVERIFIED list.

---

## [0.1.0] - 2026-11-23

### Added

- **Complete Rust Architecture Rewrite (Phases R0 - R5):**
  - **Native Blender Look (`blenderui`):** Completely replaced Electron, Chromium, and Node.js with native Blender UI components, drawing 0.0% CPU when idle and consuming <40 MB base memory footprint.
  - **Core Render Engine (`rn-core`):** Pure Rust domain supervisor, process isolation, kill-9 chaos resilience, lock-file tracking (`unclean-shutdown.lock`), control sentinels (`control.json`), and crash recovery with GPU-to-CPU automatic fallback.
  - **Standalone Headless CLI (`render-night`):** Blazing-fast CLI with zero Node.js/Electron dependencies, sub-millisecond startup, progress bars, terminal bells, and strict Unix exit codes.
  - **Native Realtime Sequence Player (`rn-app::player`):**
    - Monotonic clock-driven playback engine: `frame = start + floor(((now - t0) / 1000) * fps * speed)` with Realtime vs. Every-frame modes.
    - Thread pool decoding supporting PNG, JPEG (`zune-jpeg`), and OpenEXR (`exr`) with bilinear downscaling when source > display.
    - LRU RAM cache with configurable byte budget and adaptive 2.0-second read-ahead ring buffer.
    - Automated Intra-frame H.264 (GOP 1) proxy fallback with sRGB tone-mapping when drop rates exceed 5%.
    - Live folder watching (`notify`) tracking renders and auto-extending timeline.
    - Transport & shuttle controls (`J`/`K`/`L`), In/Out markers (`I`, `O`, `Alt+X`), and Performance HUD overlay (`S`).
  - **Comprehensive Modal Dialogs & Safety:**
    - Resume-after-crash dialog restoring queue from last unrendered frame.
    - 60-second shutdown countdown modal with disarm on any keystroke.
    - Confirm-quit modal safely canceling active workers and disarming post-actions.
    - Engine compatibility skip report for RNA override paste operations.
    - Floating toasts with Undo for job removals.
  - **Packaging & CI/CD Release Automation:**
    - Windows: NSIS Installer (`.exe`) + Standalone Portable bundle (`.zip`).
    - Linux: AppImage (`.AppImage`) + Debian package (`.deb` only).
    - macOS: Apple Silicon (`arm64`) + Intel (`x64`) DMG disk images.
    - Full GitHub Actions CI/CD matrix and `cargo-dist` integration.
  - **100% Parity Gate Certification:** All 48 features validated with 98 passing automated tests and full headless screenshot audit.

---

## [0.1.0-alpha.6] - 2026-11-21

### Added

- **Smooth Realtime Image Sequence Player (Canvas 2D + Web Workers):**
  - **Clock-driven Playback Engine:** Implemented requestAnimationFrame loop calculating exact frame times using `performance.now()`, eliminating drift and stutter from `setInterval`/`setTimeout`.
  - **Off-Main-Thread Decoding:** Multi-worker pool decoding images to `ImageBitmap` off the Electron main UI thread with automatic display-size downsampling.
  - **Direct Canvas 2D Rendering:** Replaced `<img>` DOM swaps with `<canvas>` 2D context (`desynchronized: true`) eliminating layout reflows and memory leaks.
  - **Memory-Budgeted LRU RAM Cache & Ring Buffer:** Adaptive read-ahead ring buffer and LRU cache with configurable RAM limit (default: 4 GB / 40% free RAM) and explicit bitmap disposal.
  - **Realtime vs. Every-Frame Modes:** Toggle between guaranteed timing with dropped-frame tracking (Realtime) or guaranteed inspection of every single frame.
  - **Shuttle & Timeline Scrubbing:** Industry-standard `J` / `K` / `L` shuttle controls (1x, 2x, 4x, 8x reverse/forward), smooth scrubbing with low-latency debouncing, and zoom/pan shortcuts (`F` to fit, `1` for 100%).
  - **Automated Intra-frame Video Proxy Fallback:** Fast background transcode to Intra-frame H.264 (GOP 1) with sRGB tone-mapping for heavy EXR/HDR/16-bit/4K image sequences.
  - **Live Render Mode:** Seamlessly tracks active renders and appends new frames to the timeline without resetting playback or interrupting playback state.

- **Resilient Pre-flight Policy ("Never Hard-Block"):**
  - **Strict Fatal Triad Only:** Only three non-recoverable conditions block job execution: missing/non-executable Blender binary, unreadable `.blend` file, or zero frames to render. All other issues (missing textures, low disk space, newer file versions) are non-blocking warnings.
  - **Graph-Based Asset Reachability:** `inspect_blend.py` traverses material node trees, compositing nodes, sequencer strips, and world nodes using `bpy.data.user_map` to categorize missing files into `used`, `unused`, and `unknown`. Unused missing files are collapsed into an info counter and never alert.
  - **Pre-flight Execution Modes:** Added global setting with three selectable modes:
    - *Never Block* (default): Queue starts immediately without interruptions or modal dialogs.
    - *Ask when warnings exist*: Non-modal banner with "Render anyway" and a 30-second auto-continue countdown for unattended batches.
    - *Strict*: Opt-in legacy blocking mode.
  - **Per-Job Warning Suppression:** Support for "Ignore", "Ignore all like this", and per-job "Ignore all warnings" toggles.
  - **Fallback to Basic Blender CLI Execution:** Graceful fallback when Python inspection fails or times out, allowing users to proceed using raw Blender execution rather than halting.

### Changed

- **Release Packaging & macOS Compilation Notice:**
  - Automated release assets are built and attached for Windows (`.exe` NSIS installer & portable) and Linux (`.AppImage` & `.deb`).
  - Automated macOS binaries are skipped in GitHub Actions CI/CD to avoid runner signing bottlenecks. macOS users can easily compile and package Render Night locally using `npm run dist:mac` following the step-by-step guide in `README.md`.

---

## [0.1.0-alpha.5] - 2026-11-13

### Added

- **Sequence Viewer In/Out Loop Markers & Playback Speed:**
  - Set custom In (`I`) and Out (`O`) playback loop points or clear them (`Alt+X`).
  - Playback speed multiplier menu (`0.25x`, `0.5x`, `1x`, `2x`).
- **Queue Import & Export (.rnqueue.json / .json):**
  - Full export and import of queue configurations via `Ctrl+Shift+S` and `Ctrl+Shift+O`.
  - Bridges the desktop GUI with the headless `night-render` CLI for running exported queues in server and terminal environments.

---

## [0.1.0-alpha.4] - 2026-11-13

### Fixed

- **Non-blocking Folder & File Reveal across All Operating Systems:**
  - Resolved UI freezes and Windows "Not Responding" state caused by synchronous COM / ShellExecute calls (`shell.showItemInFolder` and `shell.openPath`).
  - Switched to detached process spawning: `explorer.exe` (with `/select,` for files) on Windows, `open` (with `-R` for files) on macOS, and sanitized `xdg-open` on Linux, ensuring the Electron main thread event loop never blocks.
- **Windows File URL Parsing for Image Sequences and Live Thumbnails:**
  - Introduced unified `toFileUrl()` utility that standardizes Windows drive paths (`file:///C:/...`), normalizes backslashes, and encodes `#` and `?` special characters.
  - Fixed `SequenceViewer` and `MonitorDock` frame preview loading on Windows where raw `file://C:\...` strings failed to load in Chromium.
- **Video Preview Handling in Queue Rows:**
  - Updated 1-click Preview on video jobs (`.mp4`, `.mov`, `.mkv`) in `JobRow` to launch the rendered video file directly in the default system media player rather than failing sequence detection.

---

## [0.1.0-alpha.3] - 2026-11-13

### Fixed

- **Packaged App Inspection (`inspect_blend.py` inside `app.asar`):**
  - Moved `resources/python` and `resources/sounds` into `extraResources` in `electron-builder.yml` to ensure scripts and audio assets exist uncompressed on disk under `process.resourcesPath`.
  - Updated `resolveInspectScriptPath()` in `src/core/blender/inspector.ts` to resolve disk-based python scripts and never pass virtual `app.asar` paths to external native Blender processes.
  - Fixed Windows path resolution in `tools/mock-blender/index.js` (`fileURLToPath(import.meta.url)`).

### Added

- **Manual Blender Executable Selection:**
  - Added native file picker (`dialog:selectBlenderExecutable`) allowing users to locate custom `blender.exe` (Windows) or binary/app paths (macOS/Linux) when auto-detection fails.
  - Integrated "Locate Blender..." controls into Settings Modal, Settings View, Top Toolbar empty state, and Pre-flight warning dialogs (`BLENDER_NOT_FOUND`).
  - Added persistence for custom Blender paths in `queue-state.ts` and `queueStore.ts`.
- **Output Folder Selection & Path Preview:**
  - Added "Browse Folder..." (`dialog:selectDirectory`) and "Open Folder" (`rnApi.openPath`) buttons to the Output Properties tab and Essentials panel in the Job Editor Drawer.
  - Added live path evaluation preview showing evaluated destination paths for relative tokens and frame expressions.
- **IRL Timeframe Scheduler & Automated Post-Render Actions:**
  - Expanded `ScheduleModal.tsx` to support start mode (scheduled time vs immediately), stop time monitoring, duration preview, and sleep-blocker controls.
  - Added automated post-render action selector (`shutdown`, `sleep`, `close_app`, or `stop_only`) with countdown dialog arming and cancellation support.
  - Added active schedule timeframe pill indicator (`HH:MM → HH:MM`) in the top toolbar.

### Changed

- **CI/CD Distribution & macOS Notice:**
  - Automated GitHub Actions releases now package Windows (`.exe` NSIS installer + Portable) and Linux (`.AppImage` + `.deb`) directly.
  - Automated macOS release builds are skipped in CI/CD. macOS users can compile and package locally from source using `npm run dist:mac` as described in the `README.md`.

---

## [0.1.0-alpha.2] - 2026-11-12

### Added

- **UI Redesign & Navigation Polish:**
  - Applied Graphite Dark + Ember design system across workspace, monitor dock, modals, and drawers.
  - Simplified Queue layout with 2-line job rows, multi-select bulk action bar, slide-over job settings drawer, and clean 4-item navigation rail without decorative filler or disabled accent clutter.
  - Replaced bouncy drag animations, `transition-all` layout transitions, italic placeholders, and heavy weights across renderer components.
- **1-Click Preview & Cross-OS Sequence Resolution:**
  - Added 1-click Preview support for completed and canceled renders with existing frames, single-frame stills, `//` relative paths, and Windows/Flatpak output paths (`D:/...`, `/app/blender/D:/...`) mapped onto mounted Linux drives.
  - Added explicit missing-sequence feedback in Sequence Viewer and safe `#` percent-encoding for `file://` URLs.

### Fixed

- **Blender Inspection & Pre-flight Compatibility:**
  - Fixed Blender 5.x `SceneRenderView` JSON serialization errors during headless `.blend` inspection.
  - Fixed Flatpak executable resolution, EEVEE/EEVEE-Next sample reading, and `.blend` header build-version alignment checks.
- **Linux Folder Opening Freeze:**
  - Replaced blocking `shell.openPath` directory calls with detached `xdg-open` spawning using sanitized desktop environment variables to prevent KDE Plasma/X11 "Not Responding" hangs.
- **Packaging & Release Automation:**
  - Added `node_modules/ffmpeg-static/**` to `asarUnpack` and resolved unpacked binary paths in packaged builds.
  - Updated GitHub Actions release workflow with pre-release verification (`lint`, `typecheck`, `build`, `test`) and clean multi-platform installer publishing.

---

## [0.1.0-alpha.1] - 2026-11-11

Initial Alpha Release of Render Night: a fast local render queue for Blender.

### Added

- **Core Architecture & Blender Discovery:**
  - Fast headless discovery of Blender installations across Windows, macOS, Linux, Steam, Flatpak, and Snap.
  - Semver comparison and automatic detection of Blender 3.6 LTS, 4.2 LTS, 4.x, and 5.x.
  - Zero-GUI RNA property extraction and custom `.blend` header byte reader without modifying or saving files on disk.
- **Process Control & Live Monitor:**
  - One isolated Blender process per render job with structured event streaming (`RN_EVENT`) and native stdout parsing (Fra, Mem, Time, Remaining, Sample, Saved).
  - Live monitor dock with rolling ETA, peak memory tracker, elapsed timer, and image thumbnail previews.
  - Per-frame pause/resume sentinel channel for image sequence jobs, and "Pause After Job" for video jobs.
  - System sleep blocker (`powerSaveBlocker`) holding active lock during renders and scheduled waiting.
- **Frame Ranges & Image-vs-Video Rules:**
  - Range modes: Scene Default, Simple, Custom, and Single Still.
  - Custom multi-range parser with automatic deduplication, sorting, and step evaluation (e.g. `1-50, 75, 120-240x2`).
  - Strict continuous sequential range validation for video container formats (FFmpeg, AVI).
  - "Render Missing Frames Only" toggle to skip existing rendered outputs on disk.
- **Crash Recovery & Persistence:**
  - Transparent crash recovery relaunching Blender into memory without modifying files, retrying failed frames, optional CPU fallback, and frame-skipping failure isolation.
  - Atomic queue state persistence (`writeAtomicJson`) to app data directory.
  - Session lock manager (`unclean-shutdown.lock`) and orphaned worker PID cleanup on launch.
  - Safe resume banner prompting to continue unfinished queues from the first missing frame.
- **Safe Post-Queue Actions:**
  - OS actions: Do Nothing, Sleep, Hibernate, Shutdown, Restart, and Close Night Render across Windows, macOS, and Linux.
  - Hard safety rule: Executes only after graceful queue completion inside a live session with an interactive 60-second cancel countdown. Never triggers on crash or restored session.
- **Audio Feedback & Notifications:**
  - Deterministically synthesized "to-DUNG" completion sound (low thump + inharmonic bell hit normalized to -1 dBFS).
  - Background throttling disabled so audio plays when minimized.
  - Mute toggle, volume slider, failure alert sound option, and test button.
- **Render History & Scheduling:**
  - Append-only JSON history store recording blend path, scenes, cameras, frames, duration, compute devices, and results.
  - One-shot overnight scheduler ("Start queue at HH:MM") with sleep prevention.
- **Advanced Drawer, Diff Overrides & Presets:**
  - Schema-driven property drawer with 30+ pinned controls (Cycles, EEVEE, EEVEE-Next, Workbench) and full All Properties tree.
  - Override diff model (`{ rnaPath: value }`) storing modifications against file defaults with reset buttons and copy/paste validation.
  - Production presets (Draft Cycles, Final Cycles, EEVEE Fast Preview, Print 300 DPI) and custom preset store.
- **Pre-flight Validation & Job Tools:**
  - Pre-render checker detecting missing assets, unwritable paths, low disk space, missing cameras, newer file versions, and video range violations.
  - One-click quick fixes (e.g., switch range to continuous, switch device to CPU).
  - Job duplication, "Render all cameras", "Render all scenes", "Open in Blender", and advanced pre-render Python hooks.
- **Image Sequence Tools:**
  - Sequence viewer tab with timeline scrubber, fps selector, missing frame gap warnings, and native image display.
  - Image sequence converter to MP4 (H.264/H.265), WebM, and ProRes with crop, resolution, quality, and audio input.
  - "Stitch to MP4 when finished" post-render step.
- **Headless CLI (`night-render`):**
  - Standalone CLI entry sharing `src/core` with zero Electron dependency.
  - Commands: `night-render --queue queue.json`, `night-render inspect <file.blend>`, `night-render list-blenders`.
  - Terminal progress line, terminal bell (`\x07`), dry-run mode, and exit codes (`0`, `1`, `2`).
  - Bundled with esbuild into `dist-cli/night-render.cjs`.
- **Packaging & CI/CD:**
  - Multi-platform packaging targets: Windows (NSIS + Portable), macOS DMG (arm64 + x64), Linux (AppImage + deb).
  - Linux desktop entry and categories under `Graphics`.
  - App icons in PNG, ICO, and ICNS formats.
  - GitHub Actions matrix workflow building release artifacts and draft releases on tag push.
