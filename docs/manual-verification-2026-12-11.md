# Manual verification - CachyOS, Quadro M5000M, Blender 5.3.0

Status: **UNVERIFIED** (original checklist). The checks that were done on
2026-12-22 are recorded in
[hardware-verification-2026-12-22.md](hardware-verification-2026-12-22.md);
this file stays as the checklist template. Fill in the results, add screenshots
and logs under `docs/evidence/manual-2026-12-11/`, commit, and then change the
matching rows in `docs/verification.md`.

A claim gets VERIFIED only when this file and the evidence it links exist.

## Machine

| Item | Value |
| --- | --- |
| Distribution | CachyOS (Arch based) |
| GPU | NVIDIA Quadro M5000M |
| Blender | 5.3.0 (source of the executable: fill in: pacman, Flatpak, AUR, other) |
| Session | fill in: X11 or Wayland (`echo "$XDG_SESSION_TYPE"`) |

## 0. Prepare

```bash
cd ~/Render-Night            # replace with the checkout path
git log -1 --oneline         # record this commit in the report

# Build the native package from this commit
packaging/arch/build-arch-package.sh

# Check the package reports the same version and SHA as the checkout
packaging/arch/verify-arch-package.sh target/arch/render-night-*.pkg.tar.zst

# Install it
sudo pacman -U target/arch/render-night-*.pkg.tar.zst
```

Expected: `verify-arch-package: OK`, then pacman installs `render-night`.

```bash
mkdir -p docs/evidence/manual-2026-12-11
```

## 1. Doctor report

```bash
render-night --doctor 2>&1 | tee docs/evidence/manual-2026-12-11/doctor.txt
```

Check these lines and write the answers here:

- [ ] `Session:` says `X11`, or `Wayland (XWayland available)` on a Wayland session.
- [ ] `Audio Backend:` names a backend (for example `alsa via rodio/cpal`).
- [ ] `Audio Device Output:` says `Available` and names the device. If it says
      `Silent Fallback`, write down whether the chime still played in step 4.
- [ ] `## 1. Blender Installations` lists Blender 5.3.0 and the path it found.

Note the audio backend here: ______________________________

## 2. Device badge in the GUI

```bash
render-night-gui &
sleep 3
import -window root docs/evidence/manual-2026-12-11/01-gui-launch.png
```

- [ ] The window fills the frame; there is no white or unpainted area.
- [ ] Add a `.blend` file with `+ Add .blend`.
- [ ] The device badge shows a real device (for example `Quadro M5000M`) and not
      "CPU only" or an unknown device.

Which badge did you see: ______________________________

## 3. Cycles render started from the GUI

- [ ] In the job's settings drawer, set the engine to **Cycles**.
- [ ] Set a short range (for example frames 1-3).
- [ ] Press **Start Queue**.
- [ ] The frames render, the progress moves, and the job finishes without errors.

```bash
import -window root docs/evidence/manual-2026-12-11/02-render-finished.png
render-night --version > docs/evidence/manual-2026-12-11/version.txt
tail -50 ~/.local/share/render-night/logs/event-trace.log \
  > docs/evidence/manual-2026-12-11/event-trace.log
```

Notes on the Cycles run (frames, time, device used): ______________

## 4. Completion sound ("to-DUNG")

- [ ] With the volume audible, the chime plays when the queue finishes.
- [ ] It plays through PipeWire (the backend named in step 1 is used).

If it does not play, write the exact message from the log:

```
grep -i -E 'audio|sound|alsa|pipewire' ~/.local/share/render-night/logs/event-trace.log
```

## 5. Wayland (only if this session is Wayland)

```bash
echo "$XDG_SESSION_TYPE $WAYLAND_DISPLAY $DISPLAY"
```

- [ ] `render-night --doctor` reports `Wayland (XWayland available)`.
- [ ] The GUI opens and can be resized.
- [ ] `pacman -Q xorg-xwayland` shows the package is installed.

## 6. AppImage on Arch (optional)

```bash
sudo pacman -S --needed fuse2
chmod +x Render-Night-0.1.0-alpha.7-x86_64.AppImage
./Render-Night-0.1.0-alpha.7-x86_64.AppImage
# and without FUSE:
./Render-Night-0.1.0-alpha.7-x86_64.AppImage --appimage-extract-and-run
```

- [ ] Both commands start the GUI.

## 7. Report back

1. Tick the boxes above and fill in the blanks.
2. Commit this file and the evidence folder.
3. In `docs/verification.md`, change only the rows this evidence proves from
   UNVERIFIED to VERIFIED, and link the evidence file next to each.
4. Run `tools/check-docs.sh` before pushing.
