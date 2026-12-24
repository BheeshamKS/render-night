# Render Night

> A fast local render queue and render manager for Blender on Linux, Windows and macOS — with a Blender-native look, one **Sequence Viewer** for previewing, colour grading and video export, and headless CLI. Built in pure Rust with BUI (`blenderui`).

Render Night runs background batch renders for Blender. It stays strictly headless: it **never** opens Blender's graphical interface to inspect or render, and it **never** modifies or saves your `.blend` files. Overrides, cameras and device settings are applied in memory during a run.

![Render Night Queue screen](docs/screenshots/readme-queue.png)
*The Queue: a completed render with Folder, View Sequence and View Render, plus queued jobs and the toolbar.*

---

## What Render Night does

- **Queue and render** `.blend` files in the background with per-frame progress, logs, pause/resume, stop and crash recovery.
- **Inspect and edit** jobs in the Job Settings drawer with in-memory RNA overrides. The file on disk is never changed.
- **Preview, grade and convert** finished sequences in one **Sequence Viewer** (formerly separate Sequence Player, Format & Proxy Converter and Quick Grade screens).
- **Export** graded image sequences or an ffmpeg video from the viewer, straight into the same queue.
- **Do it from the terminal** with `render-night` (queue, inspect, grade, view, doctor).

---

## Features

### Job queue and Job Settings editor

![Job Settings drawer](docs/screenshots/readme-editor.png)
*Job Settings drawer on a completed job: essentials up front, schema-driven RNA tree below.*

- Add one or many `.blend` files with the native file picker. Enable **Render Missing Frames Only** or configure frame ranges: Scene Default, Simple (start/end/step), Custom multi-range (for example `50-200, 200-300` or `1-50, 75, 120-240x2`) and Single Still.
- Image formats accept discontinuous frame ranges; video formats (FFmpeg, AVI) require continuous frames, and pre-flight warns when they do not match.
- **Essentials** in the Job Settings drawer: render engine, compute device, resolution and scale, frame range, Cycles/EEVEE samples, output folder and pattern, and an optional **Stitch to MP4 when finished** step.
- **All Settings** expands the schema-driven property tree built from the inspected file. Dropdown options (engines, formats, codecs, view transforms, looks, devices) come from the file's RNA enums, not hardcoded lists.
- Bulk bar: set Cycles/EEVEE, samples, resolution, reset overrides, remove or deselect selected jobs. Built-in presets (*Draft Cycles*, *Final Quality Cycles*, *EEVEE Fast Preview*, *Print 300 DPI*) and custom JSON presets are managed from **Tools → Render Presets Manager**.
- Crash recovery: after a Blender crash or out-of-memory failure, Render Night relaunches Blender, retries the failed frame, optionally falls back to CPU, and keeps the rest of the queue moving. Failed frames are isolated, not fatal.
- Pre-flight checks warn about missing textures, unwritable paths, low disk space, missing cameras, newer file versions and video range violations, with one-click quick fixes. The default policy never hard-blocks; configurable modes are *Never Block*, *Ask with Countdown* and *Strict*.
- Safe post-queue actions: Do Nothing, Sleep, Hibernate, Shutdown, Restart, Close App — always behind a configurable cancel countdown that disarms on any keystroke.
- Completion sound (the synthesized "to-DUNG" chime) and undo toasts for removing jobs.
- **Copy details** on the Basic Mode dialog puts the failure reason and the log file path on the real system clipboard (Wayland `wl-copy` or X11 `xclip`).
- **Save as Preset…** in the Job Settings drawer stores the job's overrides as a reusable Render Preset; the Render Presets Manager exports and imports them through the native file dialog, and Delete asks for a second click.

### Settings

Every control on the Settings page is live and every value is written to
`settings.json` in the app data folder, so it survives a restart:

- **+ Locate Blender Executable…** opens the native file picker and registers the binary.
- Default Samples (Cycles), Default Resolution %, Compute Device Preference and Crash Retry Policy.
- Background Worker Threads and RAM Frame Cache Budget (GB).
- Completion Volume and **Mute Audio Alerts**, live with **▶ Test Sound**.
- Default Action When Queue Finishes, including **Close App** to match the top bar, and the Cancel Countdown Duration.
- Pre-Flight Mode and **Clear Ignored** (drops every ignored code from every job).
- **Viewer Default Proxy** (`Auto`, `Full`, `Half`, `Quarter`) for the Sequence Viewer.
- The Queue first-run hint stays dismissed after the first close, across restarts.

Controls that cannot act are not shown as live: `Start Queue` is disabled with
the tooltip "Add at least one .blend file to start" while the queue is empty, and
read-only RNA properties in **All Settings** are shown disabled with a read-only
tooltip.

### Real Blender and mock-blender runs

- Real Blender runs drive Blender 3.6 LTS, 4.2 LTS and 4.x/5.x headlessly; device reporting and `BLENDER_EEVEE` / `BLENDER_EEVEE_NEXT` differences are handled.
- `crates/rn-mock-blender` is a small mock Blender used by the unit, golden and end-to-end tests (`RN_BLENDER_BIN=/path/to/rn-mock-blender`). It writes PNG, JPEG and EXR frames, follows ranges and reports structured events, so the whole UI and queue can be tested without a GPU or a Blender install.

### History

![History screen](docs/screenshots/readme-history.png)
*History keeps finished runs; each row can be re-added, revealed, opened in the file manager, or opened in the Sequence Viewer.*

- Search by file, filter by status, reveal in the native file manager, re-add a finished job to the queue.
- Append-only JSONL history with automatic rotation at 1,000 entries.
- Finished rows offer **View Sequence** (frames) and **View Render** (video output) where they exist.

### Layout-verified UI

- `render-night-gui --layout-lint` checks screen states against a size and scale matrix for control overlap, clipping, text overflow, paint outside the window and floating-layer stacking.
- The reduced matrix runs in CI; the full matrix runs nightly.
- Visual baselines live in `tests/visual/baseline/` and are checked by `tools/e2e/gui-e2e.py --mode verify`.
- Below 1000 × 640 logical pixels the window shows a clear "Window is too small" box instead of a broken layout.

### Automatic dependency download (ffmpeg)

- You install nothing by hand. On start the app looks for ffmpeg/ffprobe in this order: `RN_FFMPEG_BIN` / `RN_FFPROBE_BIN` override, a working binary on `PATH`, then a pinned static build in Render Night's own data folder.
- When no ffmpeg is found, the export dialog offers a **Download ffmpeg automatically** button. It fetches a pinned URL, checks the pinned SHA-256 and size, and unpacks into Render Night's data folder with the system `curl`. No package manager, no `sudo`.
- Failures are plain and retryable; the distro install command is shown only as a last resort.
- `RN_AUTO_DEPS=off` turns automatic setup off (used by tests). `RN_FFMPEG_BIN` and `RN_FFPROBE_BIN` force specific binaries.
- Pinned builds: BtbN FFmpeg-Builds for Linux x86_64 and Windows x86_64, evermeet for macOS x86_64, martin-riedl for macOS arm64. Other platforms get a clear "install ffmpeg with your package manager" message.

### One Sequence Viewer: preview, grade, convert

![Sequence Viewer](docs/screenshots/readme-viewer.png)
*The Sequence Viewer on a 6-frame sequence: picture above, presets on the left, grade panel on the right, and the bottom control bar with transport, scrub timeline and timecode.*

Tools has two cards: **Sequence Viewer** and **Render Presets Manager**. There is no separate Grade, Player or Converter card.

- **Open a sequence or video** from Tools → Sequence Viewer → **Open Sequence…**, from **View Sequence** / **View Render** on a finished job row or finish toast, from the Preview dock frame, by passing a path to the GUI, from the desktop entry (`%F`), or with `render-night view <path>`.
- **Bottom control bar:** Play/Pause, J/K/L shuttle, Prev/Next stepping, Set In/Set Out on the left; the scrub timeline with filmstrip in the middle; timecode and frame/fps readout on the right. Keyboard stepping (Left/Right, Home/End) works too.
- **Picture above the bar** with Fit / 100 % zoom, pan, Original, Side by Side, Split before/after, clipping overlay and histogram.
- **Grade panel inside the viewer** uses the LightCraft engine (vendored 0.23.0, MIT OR Apache-2.0). Light, Color, Effects, Tone Curve, Detail and B&W controls, colour wheels, 8-band mixer, eyedropper, Auto, B&W toggle, A/B look slots, named versions stored in `.rn-grade/`, and 36 built-in presets plus user presets and favourites.
- **Timeline and graded playback:** filmstrip thumbnails rendered with the current grade (or original), draggable playhead, In/Out markers, measured playback fps, and a **Cache graded preview** button. The RAM budget comes from **Settings → Performance & Memory → RAM Frame Cache Budget (GB)**.
- Source frames are never modified. The grade sidecar and named versions stay in `.rn-grade/` inside the sequence folder.
- The old Sequence Player screen remains only as a fallback for image formats the grader cannot decode (for example DPX). Video files opened with **View Render** are extracted to PNG frames with ffmpeg under the app data folder before viewing.

### Export: graded images or video only

| Graded images | Video only |
| :---: | :---: |
| ![Grade export modal, graded images](docs/screenshots/readme-export-images.png) | ![Export modal, video only](docs/screenshots/readme-export-video.png) |
| *Graded frames: format, device, fps, quality, optional video.* | *Video only: ffmpeg converts the source sequence.* |

- **Graded images** writes a new image sequence: PNG 8/16-bit, JPEG, TIFF 8/16-bit or EXR linear float, with deterministic triangular dither, a banding warning for strong 8-bit grades, and an optional **Also make a video file** step (MP4 H.264/H.265, ProRes 422, WebM, or 1280 px H.264 proxy).
- **Video only** runs the ffmpeg converter on the source frames as a real `convert` queue job. To get a video of the grade, use **Graded images** with **Also make a video file**.
- Both become normal queue jobs with progress, ETA, pause/resume, stop, persistence and history. An interrupted export resumes from the first missing frame. Output inside the source folder is refused.

### View Sequence and View Render on finished jobs

- A finished job row offers **Folder**, **View Sequence** (frames) and, when the job produced a video, **View Render** (the video). The finish toast offers the same actions.
- The viewer opens loaded with the grade panel ready. History rows offer the same entry points.

### CLI (`render-night`)

A standalone headless CLI is built from `crates/rn-cli`:

```bash
# Run a render queue definition file
render-night --queue queue.json [options]

# Inspect a .blend file and emit RNA metadata JSON
render-night inspect scene.blend [--blender <path|version|latest>]

# List discovered local Blender installations
render-night list-blenders

# Print a copyable diagnostics report
render-night --doctor

# Grade a rendered sequence (same LightCraft engine as the viewer)
render-night grade <input_dir> --settings v1 --out <dir> --format png16

# Open a sequence folder or video file in the Sequence Viewer
render-night view <folder-or-file>
```

CLI options for `--queue`:

- `--queue <path>`: Path to queue JSON file to execute.
- `--blender <spec>`: Specify executable path, version (e.g. `4.2`), or `latest`.
- `--post-action <none|sleep|hibernate|shutdown|restart|close_app>`: Safe power action after graceful completion.
- `--resume`: Scan output directory and resume unfinished queue from missing frames.
- `--preset <name>`: Apply a preset to all jobs in the queue.
- `--dry-run`: Run preflight checks and print terminal summary without launching Blender.

`render-night grade` takes `--settings <version|file.rngrade>`, `--out <dir>`, `--format png|png16|jpeg|tiff|tiff16|exr`, `--device auto|gpu|cpu`, `--fps`, `--jpeg-quality`, and optional `--video` with `--video-preset` and `--video-quality`. See [docs/grade-user-guide.md](docs/grade-user-guide.md) for the full guide.

Exit codes: `0` (success), `1` (render/grade failed or cancelled), `2` (bad command line arguments).

---

## Blender Version Support

Render Night supports:
- **Blender 4.2 LTS** and **4.x / 5.x** (including the `BLENDER_EEVEE_NEXT` engine).
- **Blender 3.6 LTS** through **3.0** (legacy `BLENDER_EEVEE` engine).
- Automatic version checks warn, without blocking, when a file was saved in a newer Blender version than the selected executable.

---

## Installation & Distribution Packages

Automated release packages are built for Windows, Linux and macOS:

| OS | Distribution Format | Architecture | Notes |
|:---|:---|:---|:---|
| **Windows** | NSIS Installer (`.exe`) | `x64` | Standard Windows setup wizard installing Desktop and Start Menu shortcuts. |
| **Windows** | Portable (`.zip`) | `x64` | Standalone portable bundle containing both `render-night-gui.exe` and `render-night.exe`. |
| **Linux** | AppImage (`.AppImage`) | `x86_64` | Standalone self-contained executable (`chmod +x`). |
| **Linux** | Debian (`.deb`) | `amd64` | **Debian / Ubuntu only.** Registers `render-night` and the desktop entry under `Graphics`. |
| **Linux** | Arch (`pkg.tar.zst`) | `x86_64` | **Arch / CachyOS.** Built with the repo's `PKGBUILD`; install with `pacman -U`. |
| **macOS** | DMG Disk Image (`.dmg`) | `arm64` (Apple Silicon) / `x64` (Intel) | Self-contained `.app` bundle with drag-to-Applications installer. |

### Linux (Debian / Ubuntu)

**The `.deb` is for Debian and Ubuntu only.** Do not install it on Arch, CachyOS,
Fedora or another non-Debian distribution: use the Arch package below, the
AppImage, or build from source.

**Requirements:** x86_64, glibc 2.35 or newer (Ubuntu 22.04 / Pop!_OS 22.04 or newer).

```bash
sudo apt install ./render-night_0.1.0_amd64.deb
render-night-gui
```

The package declares the libraries it loads (`libx11-6`, `libasound2` or `libasound2t64`,
`libgl1`, `libxcursor1`, `libxi6`, `libxrandr2`, `libxinerama1`, and
`xdg-desktop-portal | zenity`), so `apt` refuses an installation that could not start.
`Recommends` adds `xdg-desktop-portal-gtk` (the native file chooser) and `ffmpeg`.
If `ffmpeg` is missing, Render Night can download a pinned ffmpeg build itself (see
**Automatic dependency download** above).

AppImage:

```bash
chmod +x Render-Night-0.1.0-x86_64.AppImage
./Render-Night-0.1.0-x86_64.AppImage
# without FUSE (containers, locked-down systems):
./Render-Night-0.1.0-x86_64.AppImage --appimage-extract-and-run
```

**AppImage on Arch / CachyOS:** the AppImage needs FUSE 2, which Arch does not
install by default. Install it once:

```bash
sudo pacman -S fuse2
```

If you do not want FUSE 2, the AppImage still runs with
`--appimage-extract-and-run`.

### Arch Linux / CachyOS

Build the native package from this checkout. `makepkg` refuses to run as root,
so use your normal user:

```bash
packaging/arch/build-arch-package.sh
sudo pacman -U target/arch/render-night-*-x86_64.pkg.tar.zst
render-night-gui
```

The build uses `cargo build --release --locked` and installs both binaries, the
desktop entry, the icon, the Python scripts and the completion sound.

Installed dependencies: `libx11`, `libxext`, `libxcursor`, `libxi`, `libxrandr`,
`libxinerama`, `libgl`, `alsa-lib`.

Optional packages (`pacman -S --needed`):

| Package | What it adds |
| --- | --- |
| `blender` | the renderer Render Night drives |
| `zenity` / `kdialog` | native file picker on GTK / KDE |
| `xdg-desktop-portal` + `xdg-desktop-portal-gtk` or `-kde` | native file picker through the portal |
| `ffmpeg` | not required: the app can download a pinned build itself, or use one on `PATH` |
| `pipewire-alsa` | audio output on a PipeWire session (needed for the completion sound) |
| `xorg-xwayland` | run the GUI on a Wayland session |

Run from source without packaging:

```bash
sudo pacman -S --needed base-devel rust cargo cmake ninja pkgconf \
  libx11 libxext libxcursor libxi libxrandr libxinerama libgl alsa-lib
cargo build --release --locked
./target/release/render-night-gui
```

On Wayland the GUI runs through XWayland. `render-night --doctor` prints the
session it found (`Wayland (XWayland available)`, `X11` or headless) and the
audio backend it found (for example `alsa via rodio/cpal`). If XWayland is
missing, install `xorg-xwayland`.

You can also use the AppImage on Arch (see the FUSE 2 note above).

**File chooser:** Render Night uses the native dialog only: the desktop portal, then
`zenity`, then `kdialog`. There is no in-app browser. If no native chooser is installed, a
toast names the command for your distro (for example
`sudo pacman -S xdg-desktop-portal xdg-desktop-portal-gtk zenity`). The output folder has
its own native folder picker, and the field still accepts a typed path.

**Diagnostics:**

```bash
render-night --doctor    # copyable report: version + SHA, Blender installs, scripts,
                         # file-picker tiers, audio device, GPU, storage, log paths
```

Logs live in `~/.local/share/render-night/logs/` (`event-trace.log`, `panic.log`).

**Reporting a bug:** include the `--doctor` report, `render-night --version`, your distro
and session (X11/Wayland), and the last lines of `event-trace.log`.

**Platform status for this alpha:**

| Platform | Package install | GUI interaction |
| --- | --- | --- |
| Debian / Ubuntu | tested in a clean container (`.deb` and AppImage) | tested headless in CI |
| Arch / CachyOS | CI builds and installs in a clean Arch container; local package verified on CachyOS on 2026-12-22 (extracted and isolated pacman root; system-wide `pacman -U` not run locally) | headless X11 checks in CI and locally; Stage H passed against the local Arch package |
| Windows | build only | not tested |
| macOS | build only | not tested |

Real-hardware checks on 2026-12-22 used CachyOS, an NVIDIA Quadro M5000M,
Blender 5.3.1 and PipeWire 1.6.12. The GUI device badge (`GPU · Quadro M5000M`),
a Cycles render started from the GUI and the PipeWire completion sound are
verified with screenshots, logs and audio captures; see
[docs/hardware-verification-2026-12-22.md](docs/hardware-verification-2026-12-22.md).
The host session is Wayland and `--doctor` detects XWayland; GUI checks ran on a
private Xvfb X11 display, so the live Wayland desktop GUI stays UNVERIFIED.
Windows and macOS are still build-only and not tested on real machines.

### macOS Experimental Notes & Gatekeeper Notice

Pre-built macOS binaries are signed ad-hoc. On first launch:
1. Double-click the downloaded `.dmg` and drag `Render Night.app` into `Applications`.
2. **Right-click** (or Control-click) `Render Night.app` in `/Applications` and select **Open**.
3. In the Gatekeeper security dialog, click **Open**.
4. Subsequent launches can occur directly from Spotlight or Launchpad.

---

## Settings

![Settings screen](docs/screenshots/readme-settings.png)
*Settings: Blender installs, rendering defaults, performance and memory, sound, and post-queue safety.*

**Tools** holds two cards: **Sequence Viewer** and **Render Presets Manager**.

![Tools screen](docs/screenshots/readme-tools.png)
*Tools: the single Sequence Viewer card and Render Presets Manager.*

---

## Known limits

Not everything is finished. The current list of limits and what is missing is in
[docs/KNOWN_LIMITATIONS.md](docs/KNOWN_LIMITATIONS.md). Examples:

- Grading G5 (masks, crop, Point Color, Calibration) is not included.
- PPM and other non-previewable sequences cannot be opened in the Sequence Viewer; use PNG, JPEG, TIFF or EXR.
- Drag-and-drop onto the window is not supported by the toolkit; use the picker, the desktop entry, `render-night view <path>`, or the finished job buttons.
- The Windows and macOS GUI is build-only and not tested on real machines.
- Exported video opened with View Render is extracted to PNG frames in the app data folder, with no cleanup yet.

---

## Quick Grade / Sequence Viewer guide

The colour grader is the grade panel inside the Sequence Viewer. It uses the vendored
LightCraft 0.23.0 engine (upstream commit
`6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025`, MIT OR Apache-2.0) from
`third_party/lightcraft/`; see [THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES) and
[NOTICE](NOTICE).

- Open **Tools → Sequence Viewer → Open Sequence…** or a finished job's **View Sequence** / **View Render**.
- Edit with presets, Light, Color, Effects, Tone Curve, Detail and B&W controls, colour wheels, A/B slots and named versions in `.rn-grade/`.
- Export graded frames or a video through the **Export…** modal or the CLI (`render-night grade`).

See [docs/grade-user-guide.md](docs/grade-user-guide.md) and
[docs/grade-perf.md](docs/grade-perf.md) for the full guide and performance notes.

---

## Development & Building from Source

Render Night is written in pure Rust (2021 edition) and uses Cargo workspaces.

### Prerequisites

- **Rust toolchain:** 1.80+ (`rustup default stable`)
- **Linux dependencies:**
  ```bash
  # Debian / Ubuntu
  sudo apt-get install -y libx11-dev libgl1-mesa-dev libxext-dev libxcursor-dev libxinerama-dev libxi-dev libxrandr-dev libasound2-dev
  # Arch / CachyOS
  sudo pacman -S --needed libx11 libxext libxcursor libxi libxrandr libxinerama libgl alsa-lib
  ```
- **macOS / Windows:** No external C library dependencies required (bundled in toolchain).

### Build Commands

```bash
# Check compilation across all workspace crates
cargo check --workspace

# Run the workspace unit, integration, golden and property tests
cargo test --workspace

# Check formatting and clippy lints
cargo fmt --check
cargo clippy --all-targets -- -D warnings

# Build release binaries
cargo build --release --bin render-night --bin render-night-gui

# Run interactive desktop GUI
cargo run --bin render-night-gui

# Run headless CLI
cargo run --bin render-night -- list-blenders
```

For GUI end-to-end and visual tests, run through `tools/quiet-run.sh` on a private
Xvfb display (see `tools/e2e/gui-e2e.py` and `tools/e2e/layout-lint.py`).
`tools/e2e/readme-shots.py` captures the screenshots in this README from the real
build.

---

## License

Render Night is licensed under the [GNU General Public License v3.0 or later (GPL-3.0-or-later)](LICENSE).
Third-party component licensing terms (Blender, FFmpeg, LightCraft) are documented in [`docs/LICENSES.md`](docs/LICENSES.md), [THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES) and [NOTICE](NOTICE).
