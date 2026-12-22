# LightCraft G0 spike results

Spike crate: `crates/rn-grade-spike` (standalone Cargo workspace; depends on
`~/src/lightcraft/crates/*` at commit
`6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025`; not a member of the Render Night
workspace). Full output: `docs/evidence/grade-g0/spike-log.txt`.
Evidence images in `docs/evidence/grade-g0/`.

## Reproduce

```sh
cd crates/rn-grade-spike
export CARGO_TARGET_DIR=$HOME/.cache/cargo-target/rn-grade-spike
export CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_RELEASE_LTO=off
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_BUILD_JOBS=4
cargo build --release
RN_REPO=/mnt/SSD_Storage/Coding/Render-Night \
  $CARGO_TARGET_DIR/release/rn-grade-spike docs/evidence/grade-g0
```

`cargo build --release` first build: 4m29s. Target dir: 814 MB. Full spike run:
~27 s (includes CPU/GPU renders and 24-frame temporal audit).

Offline check: `cargo vendor --locked /tmp/vendor-offline/vendor` produced a
262 MB vendor tree (exit 0). A release rebuild with `--offline --locked`, an
empty `CARGO_HOME` and a separate target dir succeeded in 6m47s (exit 0). Log:
`docs/evidence/grade-g0/offline-build.txt`.

## Fixtures: what is real vs test data

Render Night's repo has no real production EEVEE/Cycles render:
`docs/evidence/f3/cycles-frame-0001.png` and
`docs/evidence/phase-t/eevee/frame_0001.png` are 32x32 mock images (white cube
on black). The large fixtures under `test-sequences/` are synthetic colour-bar
frames (`FRAME 0001/0002/...`) at 1920x1080 and 3840x2160, plus
`test-sequences/exr/frame_0001.exr` (1920x1080, 24.9 MB). The spike used these
as the only full-resolution Render Night PNG/EXR inputs available. G1/G6 must
repeat checks on real EEVEE/Cycles frames.

## Results

### Device and fallback

- GPU available: true; adapter `Quadro M5000M (Vulkan)`; no unavailable reason.
- `gpu::set_enabled(false)` → `available=false`,
  reason `disabled by the GPU rendering preference (app.gpu)`,
  `gpu::try_render` returns `NotTried`; CPU fallback renders 1280x720 in
  45.7 ms; `set_enabled(true)` restores; `begin_shutdown()` +
  `wait_idle(10s)` = true.

### Identity (default settings, ProcessVersion(28))

- 32x32 ICC-tagged mocks (`cycles-frame-0001.png`, `frame_0001.png`):
  CPU vs decoded sRGB max diff 0/255, 0 differing pixels; GPU max diff 0;
  PNG encode→decode max diff 0.
- 1080p untagged synthetic PNG: CPU max diff 1/255 on 5,266/2,073,600 pixels
  (0.25 %), GPU 5,338 pixels, PNG round trip max diff 1. Not bit-exact.
  Decision: rn-grade pass-through for untouched 8-bit output (ADR section 6).

Evidence: `identity-1080p-cpu-512.png`.

### PNG timing and CPU/GPU agreement

| Case | Decode ms | CPU ms | GPU cold ms | GPU warm ms | CPU vs GPU | Differing pixels |
| --- | ---: | --- | ---: | --- | --- | --- |
| 1080p frame 1 default | 17.8 | 71.3, 71.0, 71.5 | 1699.5 | 1732.8, 1732.2, 1734.3 | max 1/255 | 74/2,073,600 |
| 1080p frame 2 default | 18.7 | 73.2, 71.7, 72.6 | 1735.2 | 1768.0, 1746.6, 1753.3 | max 1/255 | 49/2,073,600 |
| 4K frame 1 default | 78.5 | 285.9, 280.7, 281.2 | 215.1 | 83.3, 82.4, 80.2 | max 1/255 | 168/8,294,400 |
| 1080p graded (contrast +20, highlights −35, shadows +30, vibrance +25, clarity +20, dehaze +15, grain 30) | — | 332.9 | — | 1792.6 | max 1/255 | 1409/2,073,600 |

`LIGHTCRAFT_PROFILE=1` shows the 1080p GPU time in `gpu sample` (~1686 ms;
32x32 ~1 ms, 4K ~34 ms) and device buffers growing ~23 MB per repeated 1080p
render without a stage cache. Recorded as an open GPU issue (ADR section 7).

Evidence: `graded-1080p-gpu-512.png`, `graded-real-1080p-512.png` (512 px
downscales of spike outputs).

### Scene-linear handling

Input linear values `[0, 0.18, 0.5, 1, 2, 4]`:

| Mode | 8-bit sRGB output |
| --- | --- |
| default `raw=false` (display-referred) | `[0, 117, 187, 255, 255, 255]` (clips >1) |
| `raw=true` (camera-referred film shoulder) | `[0, 120, 183, 234, 248, 252]` |
| exposure +1 EV, `raw=false` | `[0, 161, 228, 255, 255, 255]` |
| exposure +1 EV, `raw=true` | `[0, 160, 234, 248, 252, 253]` |
| exposure −2 EV, `raw=false` | `[0, 59, 99, 136, 187, 255]` |

### EXR

- Fixture 24,900,872 bytes, 1920x1080 uncompressed B/G/R, linear RGB min 0.0
  max 1.0 mean 0.4983, non-finite 0.
- `lightcraft_codecs::sniff` → None; `lightcraft_codecs::decode` →
  `Err(unrecognised image format)`.
- `exr` crate reads it; converted linear sRGB → linear Rec.2020; pipeline
  renders: CPU 72.7 ms default, GPU 1719.1 ms, max diff 1/255 on 299 pixels;
  graded CPU 165.8 ms.
- Decision: rn-grade reads/writes EXR with the `exr` crate (ADR section 4).
  Evidence: `exr-default-960.png`, `exr-graded-960.png`.

### Temporal stability (24 noisy static frames, 480x320, ±0.004 linear noise)

From `spike-log.txt` (`-- d) temporal stability audit --`):

| Stage | Adjacent luma drift | Adjacent channel drift | Luma range | Mean per-pixel adjacent drift | Frame0 vs 23 max pixel diff |
| --- | ---: | ---: | ---: | ---: | ---: |
| Default | 0.010 | 0.014 | 0.011 | 1.152 | 22 |
| Dehaze +50 | 0.007 | 0.012 | 0.011 | 1.300 | 20 |
| Highlights −50 | 0.015 | 0.020 | 0.018 | 1.139 | 22 |
| NR colour 50 + luminance 50 | 0.010 | 0.013 | 0.012 | 0.403 | 17 |
| Clarity +40 / texture +20 | 0.009 | 0.014 | 0.011 | 1.579 | 23 |

Auto per-frame: WB temp range 3.00 K (12379–12382 K; tint 0); auto tone
exposure/contrast/highlights/shadows range 0.0000; auto B&W mix range 0.00.
Auto Fix per frame: luma drift 0.013, channel drift 0.023, range 0.017; Auto
Fix frozen from frame 0: 0.013 / 0.021 / 0.017. No large flicker at this noise
level; content analysis is recomputed every frame upstream and is frozen by
the G1 sequence-stable mode (patch 1).

Evidence: `temporal-dehaze-frame0.png`, `temporal-autofix-frame0.png`.

### Film grain

- `grain.seed` default 0; seed 0 twice byte-identical (`true`).
- Seed 0 vs seed 1: max diff 25/255, channels >1: 135,585, differing pixels
  71,562/153,600, mean abs diff 2.466 levels.
- GPU vs CPU grain: max diff 1/255 (seed 0: 11 differing pixels; seed 1: 16).
- Per-frame seed = frame number through the public settings field.

Evidence: `grain-seed0.png`, `grain-seed1.png`.

## Blockers and open items

1. GPU 1080p latency anomaly on Quadro M5000M (~1.7 s vs 71 ms CPU; 4K GPU is
   ~80 ms). Auto device selection must benchmark per resolution; patch 2 in ADR.
2. Upstream MSRV 1.95 vs repo CI `stable`; clean-chroot vendoring (262 MB
   vendor output; offline rebuild check) and license files must be added in G1.
3. No real production EEVEE/Cycles frame in the repo; large fixtures are
   synthetic. G1/G6 need real renders.
4. Identity is 1/255 off on untagged 1080p PNG; G1 adds pass-through.
5. Sequence-stable frozen analysis needs the upstream patch listed in ADR
   section 10.
