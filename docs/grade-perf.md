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
