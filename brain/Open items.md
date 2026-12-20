# Open items

## From `docs/verification.md`

- Stage H automation harness for real-OS-input e2e on packaged artifacts is not implemented.
- Draft release `v0.1.0-alpha.7` has no tag and no release.
- GUI device badge on real hardware is UNVERIFIED.
- Cycles render started from GUI is UNVERIFIED.
- Completion sound through PipeWire is UNVERIFIED.
- Real-Blender CI does not yet use the packaged `.deb` with Cycles-CPU fixtures.
- EEVEE render in CI on a GPU is out of scope and unverified.
- Menus, dropdowns and tooltips clipping (Stage 4 clipping audit) has no screenshots and is UNVERIFIED.
- 48-feature parity matrix in `docs/rust/parity.md` is a checklist, not evidence.

## From `docs/KNOWN_LIMITATIONS.md`

- Sequence Player is removed from Tools: needs a frame-folder picker, frame loading and an e2e with real PNGs.
- Format & Proxy Converter is removed from Tools: needs an ffmpeg worker, job queue entry, progress, cancel and fixture e2e.
- Popup layer clipping fix is not done; audit and baselines are open.
- Output path preview leaves tokens from a `.blend` for Blender to expand.

## From `docs/manual-verification-2026-12-11.md`

- Human must run the checklist on CachyOS with Blender 5.3.0, add evidence under `docs/evidence/manual-2026-12-11/`, then promote rows in `docs/verification.md`.
- Wayland check (`xorg-xwayland`) and optional AppImage-on-Arch check are still unticked.

## From `fixed.md` (branch `fix/ship-working-app`, 2026-11-29)

- BUG-06 / UI-42: emoji glyphs render as tofu; needs vector glyphs.
- UI-44: file-browser empty-state buttons paint over the modal.
- BUG-15/16/17: some tools, settings controls and About section were inert; Phase F3 removed dead tools and wired some controls, so recheck against current code.
- BUG-11: right-click context menu not available in BUI yet.
- BUG-18: toasts never expire (`expires_at` written, never read).
- BUG-19 / UI-53: duplicate `btn-toggle-dock` id, Expand dock inert.
- UI-46: shortcuts modal opens once, then does not reopen.
- BUG-03 residual: resume under the mock does not continue frames (mock ignores `control.json`); needs real Blender check.
- UI-39 / UI-52 / UI-56–58: polish items (About clipping, monitor bar, type scale, radii, contrast).
- UI-54 root: no minimum window size enforced (BUI 0.5.1 resize bug).

## From TODOs and stale docs

- `packaging/arch/aur/render-night-bin/PKGBUILD` line 39: `sha256sums=('SKIP')` TODO to fill real release checksum before publishing.
- `docs/RELEASING.md` still describes electron-builder / `npm run dist` and version `0.1.0-alpha.6`; it is stale for the Rust build.
- `PROJECT.md` milestone statuses (M2 IN_PROGRESS, M3–M7 PLANNED) are stale against the code.
- README says Arch package is built and tested only by CI and not installed on a real Arch machine by the maintainer; Windows and macOS are build-only, not tested.
- `docs/verification.md` still lists "Arch package installs with `sudo pacman -U` on a clean Arch container | UNVERIFIED", while the newest commit marks the Arch package and container jobs verified; check and update the table.
