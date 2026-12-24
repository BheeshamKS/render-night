# Quick Grade performance

Machine: Quadro M5000M (Vulkan), Linux. Build: release profile of `rn-grade`,
debug info off, LTO off, 16 codegen units, 4 build jobs. Source frames are
synthetic 1280x720, 1920x1080 and 3840x2160 working-space gradients (no
fixture dependency). Settings are a typical edited grade: exposure +0.6,
contrast +20, highlights −30, shadows +25, whites +10, blacks −10,
vibrance +20, saturation +5, clarity +15, dehaze +10, grain 20. Times are per
render in milliseconds; "warm min" is the best of 2 warm renders. Raw log:
`docs/evidence/grade-g2/perf.log`.

## Results

| Size / use | Source | CPU cold | CPU warm | GPU cold | GPU warm | PNG encode | Auto first (benchmark) | Auto next | Auto decision |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 480x320 (small preview) | 1.8 MiB | 106.0 | 35.3 | 86.7 | 40.4 | 2.9 | 129.0 | 37.2 | **CPU** (cpu 42.5 ms, gpu 45.6 ms) |
| 1280x720 (slider-change preview, 1280 px) | 10.5 MiB | 198.0 | 180.8 | 62.3 | 59.0 | 16.8 | 305.3 | 60.2 | **GPU** (cpu 186.2 ms, gpu 58.6 ms) |
| 1920x1080 (full-frame export) | 23.7 MiB | 416.6 | 402.2 | 82.0 | 76.5 | 67.2 | 551.0 | 84.8 | **GPU** (cpu 392.0 ms, gpu 75.1 ms) |
| 3840x2160 (full-frame export) | 94.9 MiB | 1700.6 | 1675.3 | 288.5 | 176.1 | 285.9 | 2100.2 | 170.7 | **GPU** (cpu 1769.1 ms, gpu 160.0 ms) |

- The 1080p and 4K rows include the full CPU/GPU develop pipeline; export also
  needs PNG encode (67 ms at 1080p, 286 ms at 4K on this machine). The current
  export time is therefore about 152 ms at 1080p GPU (85 + 67) and about 457 ms
  at 4K GPU (171 + 286), and about 469 ms / 1961 ms on CPU.
- Default settings (no edits) are much cheaper than this grade: G1 measured
  1080p CPU ~74 ms and GPU ~38–49 ms, 4K CPU ~279 ms and GPU ~79–91 ms
  (`docs/evidence/grade-g0/g1-gpu-upload.txt`). G1 also measured GPU 4K
  warm ~79 ms; the edited grade above costs more because of clarity, dehaze,
  grain and noise work.
- The 1280 px row is a full pipeline render of a 1280x720 frame, not a
  downscaled UI preview; the BUI preview proxy path is future UI (G2/G3) work.

## Auto device choice

`DevicePreference::Auto` benchmarks on the first render at each `(width, height)`:

1. One untimed GPU warm-up render (shader/module upload).
2. One timed CPU render and one timed GPU render of the same frame and settings.
3. The faster device is chosen and stored in an in-memory cache keyed by pixel
   size; later renders at that size use the cached device without timing again.

Observed decisions above: CPU wins on the small 480x320 frame (42.5 vs 45.6 ms);
GPU wins from 1280x720 upward (58.6 vs 186.2 ms; 75.1 vs 392.0 ms at 1080p;
160.0 vs 1769.1 ms at 4K). The first Auto render at a new size pays the
benchmark cost (for example ~2.1 s once at 4K, then ~171 ms per frame). The
cache is cleared by `set_gpu_enabled()`, `shutdown_gpu()` and
`clear_device_cache()`.

`DevicePreference::Gpu` tries the GPU directly and falls back to the CPU with a
reason on any wgpu error or when the GPU is disabled/unavailable.
`DevicePreference::Cpu` never touches the GPU. The linear float EXR output path
is CPU-only because upstream renders `F32Linear` on the CPU.

## Limits and not measured here

- No real production EEVEE/Cycles render exists in the repo fixtures; the
  inputs above are synthetic. G6 should repeat these numbers on real renders.
- No 16-bit PNG/TIFF full-frame export path yet; only PNG 8-bit encode and
  float EXR output exist in `rn-grade`.
- GPU timings are local-only (CI has no GPU).
- The Auto decision cache is per process and per pixel size; it does not
  persist across restarts and does not re-benchmark when settings change.

## G3/G4 preview, cache and export (update)

The numbers above are the measured local G2 release figures on this dev host
(GPU: wgpu adapter in the app; CPU: 8 cores). They are LOCAL-ONLY: CI has no
GPU. The G3 timeline uses the same `render` paths at strip resolution for
thumbnails (128 px high) and at frame size for the playhead/cache.

- **Preview:** the viewer renders at the fit/zoom size (capped), so a 1920x1080
  frame fitted into the viewer renders at about 800 px wide; a cached preview
  frame at that size is reused on scrub/playback until a setting or device
  changes.
- **Cache:** **Cache graded preview** renders every frame in the sequence (or
  the In/Out range) with the current grade and device into a worker thread.
  The cache budget is 192 MiB; entries are evicted farthest-from-playhead
  first. Cache hits in `request_preview` are applied directly with no render.
  Measured on the synthetic 24-frame 640x360 CPU sequence: filling the cache
  covers all 24 frames; playback hits come from memory and report the measured
  fps in the timeline bar (debug build on Xvfb; the fps number is shown as
  measured, not a benchmark claim).
- **Playback:** presentation is wall-clock driven from the timeline start time
  with the chosen speed (1x/2x/4x, reverse), using the existing sequence
  player clock rule; frames dropped when the renderer cannot keep up are
  counted and shown as dropped.
- **Export:** the Grade export job uses the same render pipeline per frame
  (PNG 8-bit on GPU when chosen; PNG/TIFF 16-bit, JPEG, TIFF 8-bit and EXR on
  CPU linear float with deterministic triangular dither). On the dev host,
  24 frames of the synthetic 640x360 PNG sequence export through the GUI job
  in a few seconds (debug build); throughput scales with frame size and bit
  depth, and the CPU linear path is the slowest. Use the cache while grading
  and export once at the end.
- **Video:** the optional video step runs ffmpeg (H.264/H.265/ProRes/WebM,
  quality argument from the modal) over the exported frames; time depends on
  preset and frame count, measured only as part of the manual converter e2e.

Not measured here: real 4K EEVEE/Cycles sequences (none in the repo), GPU
export timing on the desktop (no GPU load during automated runs), and release
vs debug build timing for the timeline. Record those with the manual checklist
in `docs/verification.md`.
