# Real-hardware verification - 2026-12-22

Local checks on the CachyOS (Arch based) host with an NVIDIA Quadro M5000M,
Blender 5.3.1 and PipeWire 1.6.12. Host details are in
[host.txt](evidence/hardware-2026-12-22/host.txt). The debug build reported
`sha d5f7941` (merged UI commits); the app code is the same as the Arch package
built from head `591db67` for Stage H.

The GUI checks use a private Xvfb X server through `tools/e2e/xvfb-session.sh`,
so they never touch the user's desktop. Real Blender is passed with
`RN_BLENDER_BIN=/usr/bin/blender`. The test blend is a Cycles scene saved with
factory startup (32x32, 1 sample, frames 1-3, default `{scene}_{camera}_####.png`
output).

| Check | Result | Evidence |
| --- | --- | --- |
| GPU badge shows the real device `GPU · Quadro M5000M` | VERIFIED | [screenshot](evidence/hardware-2026-12-22/02-queued-badge.png), `device` field in [queue-state.json](evidence/hardware-2026-12-22/queue-state.json) |
| Cycles render started from the GUI completes | VERIFIED | [job log](evidence/hardware-2026-12-22/job-1_1.log), [history](evidence/hardware-2026-12-22/history.jsonl), [done screen](evidence/hardware-2026-12-22/04-done.png), [frames](evidence/hardware-2026-12-22/render/) |
| Completion sound plays through PipeWire | VERIFIED | [sound analysis](evidence/hardware-2026-12-22/sound-analysis.txt), [queue-sound.wav](evidence/hardware-2026-12-22/queue-sound.wav) |
| Test Sound button plays the chime | VERIFIED | [sound analysis](evidence/hardware-2026-12-22/sound-analysis.txt), [button screenshot](evidence/hardware-2026-12-22/06-settings-test-sound.png), [test-sound.wav](evidence/hardware-2026-12-22/test-sound.wav) |
| `--doctor` detects the Wayland session and XWayland | VERIFIED | [doctor.txt](evidence/hardware-2026-12-22/doctor.txt), [host.txt](evidence/hardware-2026-12-22/host.txt) (`xorg-xwayland 26.1.0-1.1`) |
| GUI opens and resizes on the live Wayland desktop | UNVERIFIED | X11/Xvfb was used for the GUI checks; XWayland is installed and detected by `--doctor`, but the live desktop was not driven |

## GPU badge

The inspector returned three devices: Quadro M5000M OPTIX, the CPU, and Quadro
M5000M CUDA. `apply_inspect_result` picks the first non-CPU device and writes
`GPU · Quadro M5000M` to the job. The screenshot shows the short badge next to
the job row without touching the row edge. The queue-state file has the same
value on the finished job.

## Cycles render from the GUI

The job was added through the automation socket (not the native file picker),
then started with a real X11 click on **Start Queue**. The app used
`/usr/bin/blender` directly.

- `device_report` in [job-1_1.log](evidence/hardware-2026-12-22/job-1_1.log):
  `mode: GPU`, `engine: CYCLES`, `fallbackToCpu: false`, GPU devices
  `Quadro M5000M` CUDA and OPTIX both `use: true`.
- `computeDeviceType` is `NONE` because the queue engine passes
  `device_preferences: None`; Blender still selected GPU mode because the GPU
  devices were enabled. This is recorded honestly, not claimed as an explicit
  OptiX/CUDA preference.
- Frames 1-3 were saved as valid 32x32 PNGs in about 1.4 s; history shows
  `result: completed`, `engine: CYCLES`, device
  `GPU (Quadro M5000M, ...)`, 3 frames. See
  [history.jsonl](evidence/hardware-2026-12-22/history.jsonl).

## Completion sound

The default sink was `alsa_output.pci-0000_00_1f.3.analog-stereo` (PipeWire
monitor node 53). Recording with `pw-record --target <numeric monitor id>` gave
silence before the event, then the to-DUNG burst and decay, then silence. Peak
23,363 (16-bit PCM), RMS 1,834.5 over 9.771 s. The Test Sound button (wired in
this pass) gave peak 23,363, RMS 3,660.9 over 2.453 s. Both envelopes start with
zeros; the completion sound burst starts after the queue finishes.

Note: passing the monitor source name instead of its numeric node ID made
`pw-record` fall back to the noisy analog input. That earlier capture was
discarded and is not used as evidence.

## Wayland

`--doctor` reports `Session: Wayland (XWayland available)` and
`pacman -Q xorg-xwayland` reports `xorg-xwayland 26.1.0-1.1`. The live Wayland
desktop GUI check stays UNVERIFIED because the GUI checks ran on a private Xvfb
X11 display; no window was opened on the user's live session.
