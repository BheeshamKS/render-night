# Render Night

> A high-performance local render queue desktop app for Blender with a Blender-native look, realtime sequence player, and headless CLI. Built in pure Rust with BUI (`blenderui`).

Render Night enables seamless background batch rendering for Blender. It operates strictly headlessly—it **never** opens Blender's graphical interface to inspect or render, and **NEVER** modifies or saves your `.blend` files. All scene overrides, cameras, and device configurations are applied strictly in-memory during execution.

---

## Interface Overview

![Render Night - Active Batch Render Queue](docs/screenshots/04-job-rendering-1280x800.png)
*Active batch render queue showing master-detail layout, device badges, real-time monitor dock, and frame sparkline.*

| Slide-Over Job Settings Drawer | Interactive Components Showcase |
| :---: | :---: |
| ![Properties Panel](docs/screenshots/06-properties-editor-open-1280x800.png) | ![Components Showcase](docs/screenshots/13-components-showcase-1280x800.png) |
| *Slide-over settings drawer with Essentials upfront and advanced RNA tree* | *Custom drag-to-scrub number fields, dropdowns, and toggles* |

---

## Key Features

- **Blender Discovery & Version Switching:**
  - Auto-discovers Blender installations across Windows, macOS, Linux, Steam, Flatpak, Snap, and custom locations.
  - Supports switching versions per queue or globally; locate custom binaries via native file picker (`rfd`).
- **Headless In-Memory Inspection & RNA Diff Overrides:**
  - Zero-GUI inspection extracting scenes, cameras, RNA metadata, and compute devices without modifying `.blend` files.
  - Schema-driven property drawer with 30+ high-value pinned controls (Cycles, EEVEE, EEVEE-Next, Workbench).
  - Engine-aware property tree hiding irrelevant controls.
  - Copy and paste overrides across jobs with automatic engine compatibility validation and Skip Report dialogs.
- **Production Presets:**
  - Built-in presets: *Draft Cycles*, *Final Quality Cycles*, *EEVEE Fast Preview*, *Print 300 DPI*.
  - Save, export, import, and apply custom RNA override presets as JSON.
- **Frame Range Parser & Image vs. Video Rule:**
  - Modes: *Scene Default*, *Simple* (start/end/step), *Custom*, and *Single Still*.
  - Custom multi-range parser: e.g. `50-200, 200-300`, `1-50, 75, 120-240x2` with deduplication and sorting.
  - **Rule**: Discontinuous multi-ranges are allowed for image formats. Video formats (FFmpeg, AVI) strictly require continuous sequential frames.
  - *Render Missing Frames Only*: Scans the target folder and skips already-rendered frames.
- **Crash Recovery & Resilience:**
  - When Blender crashes (e.g., CUDA/OptiX out of memory), Render Night automatically relaunches Blender afresh, reloads the file, retries the failed frame, optionally falls back to CPU, and isolates failed frames without aborting the queue.
  - Configurable retry limits and consecutive crash thresholds.
  - Resilient session restore via `unclean-shutdown.lock` and resume-after-crash dialog.
- **Pre-flight Validation & Quick Fixes:**
  - Pre-render validation detecting missing textures/assets, unwritable paths, low disk space, missing cameras, newer file versions, and video range violations.
  - One-click quick fixes (e.g., switch to continuous range, switch compute device to CPU).
  - Configurable pre-flight modes: *Never Block*, *Ask with Countdown (30s)*, or *Strict*.
- **Realtime Image Sequence Player (Pure Rust):**
  - High-performance playback engine driven by a monotonic clock (`frame = start + floor(((now - t0)/1000) * fps * speed)`), never a timer-per-frame.
  - Off-thread threadpool decoding supporting PNG, JPEG (`zune-jpeg`), and OpenEXR (`exr`) with bilinear downscaling at decode when source > display.
  - Memory-budgeted LRU RAM cache (configurable budget, default min 4 GB / 40% free RAM) and adaptive read-ahead ring buffer (~2.0s lookahead, nearest-neighbor outward spiral during scrubbing).
  - Realtime (drop frames to maintain temporal sync) vs. Every-frame playback toggle.
  - Transport & shuttle controls (`J`/`K`/`L` for 1x, 2x, 4x, 8x), speed multipliers, loop toggle, and In/Out markers (`I`, `O`, `Alt+X`).
  - Automated Intra-frame H.264 (GOP 1) video proxy fallback with sRGB tone-mapping when drop rate exceeds 5% or for heavy 32-bit EXR/HDR footage.
  - Live folder watching (`notify`) extending the timeline as active renders output new frames.
  - Zoom & pan (`F` to fit, `1` for 100%), checkerboard alpha background, and Performance HUD overlay (`S`).
- **Safe Post-Queue Actions:**
  - Selectable actions: *Do Nothing*, *Sleep*, *Hibernate*, *Shutdown*, *Restart*, *Close App*.
  - **Hard Safety Rule**: Followed by a visible 60-second cancel countdown modal with disarm on any keystroke. Restored sessions strictly disarm post-actions.
- **Audio Feedback:**
  - Signature synthesized "to-DUNG" chime via `rodio` upon completion. Background playback works reliably across all platforms.
- **History View:**
  - Search, filter by status, reveal in native file manager, and re-add completed jobs to the queue.
  - Append-only JSONL history logging with automatic rotation at 1,000 entries.

---

## Headless CLI (`render-night`)

Render Night includes a zero-GUI standalone CLI compiled from `crates/rn-cli`:

```bash
# Run a render queue definition file
render-night --queue queue.json [options]

# Inspect a .blend file and emit RNA metadata JSON
render-night inspect scene.blend [--blender <path|version|latest>]

# List discovered local Blender installations
render-night list-blenders
```

### CLI Options

- `--queue <path>`: Path to queue JSON file to execute.
- `--blender <spec>`: Specify executable path, version (e.g. `4.2`), or `latest`.
- `--post-action <none|sleep|hibernate|shutdown|restart|close_app>`: Safe power action after graceful completion.
- `--resume`: Scan output directory and resume unfinished queue from missing frames.
- `--preset <name>`: Apply a preset to all jobs in the queue.
- `--dry-run`: Run preflight checks and print terminal summary without launching Blender.

Exit codes: `0` (Success), `1` (Render failed / error), `2` (Bad command line arguments).

---

## Blender Version Support

Render Night supports:
- **Blender 4.2 LTS** and **4.x / 5.x** (including new `BLENDER_EEVEE_NEXT` architecture).
- **Blender 3.6 LTS** through **3.0** (with legacy `BLENDER_EEVEE` engine support).
- Automatic forward and backward version compatibility checks with non-blocking warnings when files were saved in newer versions than the selected executable.

---

## Installation & Distribution Packages

Automated release packages are built for Windows, Linux, and macOS:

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
| `ffmpeg` | H.264 proxy for the sequence player |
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
4. Subsequent launches can be performed directly from Spotlight or Launchpad.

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

---

## Quick Grade

Render Night includes **Quick Grade**, a LightCraft-based colour grader for
rendered image sequences:

- Open it from **Tools → Grade a Sequence…** or the **Grade** action on a finish
  toast; pick the frames folder with the native picker.
- Edit with Light, Color, Effects, Tone Curve, Detail and B&W controls, colour
  wheels, presets (36 built-in after the G6 review, plus user presets and
  favourites), A/B slots and named versions stored in `.rn-grade/`.
- Timeline filmstrip with graded thumbnails, draggable playhead, In/Out
  markers, timecode, stepping, J/K/L shuttle, graded playback with measured fps
  and a RAM-budgeted **Cache graded preview** button.
- Export a **Grade export** queue job (PNG 8/16-bit, JPEG, TIFF 8/16-bit, EXR,
  optional video through the existing ffmpeg converter) or use the CLI:

  ```bash
  render-night grade <input_dir> --settings v1 --out <dir> --format png16
  ```

Source frames are never modified, output inside the source folder is refused,
and an interrupted export resumes from the first missing frame. See
[docs/grade-user-guide.md](docs/grade-user-guide.md) and
[docs/grade-perf.md](docs/grade-perf.md).

LightCraft 0.23.0 (upstream commit `6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025`,
MIT OR Apache-2.0) is vendored under `third_party/lightcraft/`; see
[THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES) and [NOTICE](NOTICE).

---

## License

Render Night is licensed under the [GNU General Public License v3.0 or later (GPL-3.0-or-later)](LICENSE).
Third-party component licensing terms (Blender and FFmpeg) are documented in [`docs/LICENSES.md`](docs/LICENSES.md).
