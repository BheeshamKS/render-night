# LightCraft vendoring and patches

- Upstream: https://github.com/storytold/lightcraft
- Pinned commit: `6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025` (version 0.23.0)
- License: `MIT OR Apache-2.0`, Copyright (c) 2026 ArtCraft Team and the
  LightCraft contributors. `LICENSE-MIT`, `LICENSE-APACHE` and `NOTICE` are kept
  unchanged beside this file.
- `craft-libs` dependency: git `https://github.com/storytold/craft-libs`, rev
  `ef61dfcc77558e2c2caea9664c19b35c31a54456` (pinned in the trimmed workspace
  `Cargo.toml`; vendored by `cargo vendor` for packaging).
- Decision record: `docs/adr/grade-lightcraft.md` (Option B).

## Vendored subset and trims

Only the crates Quick Grade needs are vendored, under `crates/`:

| Crate | Size | Notes |
| --- | ---: | --- |
| `codecs` | 400K | built with `default-features = false, features = ["parallel"]` (no AVIF/JXL) |
| `color` | 44K | |
| `develop` | 292K | |
| `faces` | 324K | pulled by `lightcraft-gpu` |
| `film` | 252K | pulled by `pipeline` |
| `geom` | 128K | |
| `gpu` | 932K | wgpu compute path; modified, see patch 2 |
| `inpaint` | 8.0K | pulled by `pipeline` |
| `meta` | 192K | pulled by `pipeline` |
| `pipeline` | 1.6M | |
| `raster` | 132K | |
| `raw` | 440K | pulled by `pipeline` (exposes no RAW UI) |

Total vendored tree: 4,418,707 bytes (4.2 MiB, 250 files).

Trims applied when copying from upstream (no source maths changed by the trims):

1. Each crate keeps only `Cargo.toml`, `src/` and `README*`; upstream
   integration tests, examples, benches, proptest fixtures and dev-only
   dependencies are dropped. Unit-test modules inside `src/` remain as upstream
   source (not compiled when `rn-grade` builds). All `[dev-dependencies]`
   sections are removed from the vendored manifests because several point to
   non-vendored crates.
2. Workspace `third_party/lightcraft/Cargo.toml` is trimmed to these 12 members.
   It keeps upstream `[workspace.dependencies]` (including the pinned
   `craft-libs` rev) and `[workspace.package]`; upstream `[patch.crates-io]` and
   profiles are dropped. A `check-cfg` allow for the removed gpu features
   `denoise` and `sam` is added to `[workspace.lints.rust]`.
3. `crates/gpu/Cargo.toml`: the `[[example]]` block (`sam3_backbone_bench`) and
   the optional `lightcraft-denoise` / `lightcraft-segment` dependencies and
   their `denoise` / `sam` features are removed (those crates are not vendored;
   the default feature set does not use them).
4. Not vendored at all: `lightcraft-engine`, `lightcraft-catalog`,
   `lightcraft-ui-egui`, `lightcraft-mcp`, `lightcraft-cli`,
   `lightcraft-segment` (Apache-2.0-only, SAM 3 weights), upstream `docs/`,
   `docs/images/` showcase photos, `assets/` including Inter fonts and brand
   logos/wordmarks. No ArtCraft/LightCraft brand assets are copied.

## Patch 2 (applied): GPU upload staging for 1–64 MiB on Vulkan

- File: `crates/gpu/src/ctx.rs` (`Gpu::upload`), marked modified at the top of
  the file.
- Symptom (G0): on the Quadro M5000M (Vulkan), a 1920x1080 GPU render took
  ~1.7 s while 4K took ~85 ms and the CPU took ~72 ms. `LIGHTCRAFT_PROFILE=1`
  put the time in the `gpu sample` stage; per-stage upload timing put it in the
  CPU copy into wgpu's staging buffer: ~38 MB/s for host-visible allocations up
  to 64 MiB.
- Cause: wgpu 30 / gpu-allocator 0.28 serves `CpuToGpu` buffers up to 64 MiB
  from its 64 MiB host memory block; on this driver that block is mapped
  uncached. Allocations just over 64 MiB use cached memory and copy at RAM
  speed (measured threshold: 63.3 MiB slow, 64.3 MiB fast; 4K is 94.9 MiB).
  `queue.write_buffer()` uses the same staging path, so it has the same cost.
- Fix: for aligned uploads from 1 MiB to 64 MiB, allocate a staging buffer of
  `max(size, 64 MiB + COPY_BUFFER_ALIGNMENT)` with `MAP_WRITE | COPY_SRC` and
  `mapped_at_creation: true`, copy on the calling thread, unmap, then submit a
  `copy_buffer_to_buffer` into the real buffer. Uploads below 1 MiB (tile/LUT/
  SAT buffers) and above 64 MiB keep the existing wgpu staging path (already
  cheap or already cached). On allocation/map failure the patch records the
  same `OutOfMemory` failure as the original path.
- Cost/trade-off: each 1–64 MiB upload now creates a transient staging buffer
  (at least 64 MiB + 4 KiB, freed after the copy completes). This is a small
  local patch; a pooled persistent staging buffer would avoid the per-upload
  allocation and is a possible follow-up.
- Numbers (release build, Quadro M5000M Vulkan, `rn-grade-spike` GPU probe,
  per render in ms; full log `docs/evidence/grade-g0/g1-gpu-upload.txt`):

  | Resolution | Source | CPU | GPU before (cold / warm) | GPU after (cold / warm) | Cache warm before / after |
  | --- | ---: | ---: | --- | --- | --- |
  | 480x320 | 1.8 MiB | 7.8 | 144.1 / 127.5 | 52.1 / 34.2 | 4.1 / 3.9 |
  | 1280x720 | 10.5 MiB | 39.3 | 781.9 / 755.8 | 36.1 / 40.3 | 8.3 / 8.0 |
  | 1920x1080 | 23.7 MiB | 74.2 | 1732.1 / 1741.9 | 49.2 / 38.4 | 21.9 / 10.1 |
  | 2560x1440 | 42.2 MiB | 128.8 | 1732.0 / 1700.8 | 52.2 / 52.1 | 35.6 / 14.3 |
  | 3840x2160 | 94.9 MiB | 275.4 | 87.5 / 82.1 | 90.6 / 78.9 | 28.6 / 27.5 |

  (Before column is the pre-patch probe; after column is the same probe with
  the patch compiled in. CPU numbers are from the respective run.)

## Patch 1 (planned, NOT applied): frozen-analysis entry point

- Status: stub only. No upstream source change yet; tracked by
  `TODO(patch-1)` in `crates/rn-grade/src/sequence.rs`.
- Why: LightCraft is a photo editor and re-analyses content per frame (dehaze
  airlight `pipeline::local::frame_airlight`, V18+ highlight/shadow range
  `pipeline::hs_range::wanted`, noise model `pipeline::colour_noise` /
  `black_noise`, Auto WB/tone/B&W/Auto Fix). On a sequence this can flicker.
- Current G1 skeleton: `rn-grade::SequenceStablePlan` freezes Auto WB through
  the existing public API (`WbMode::Auto` resolved to `Custom` from one
  reference frame) and records the reference Auto tone / Auto B&W values.
  Dehaze airlight, hs_range and NR noise model still recompute per frame.
- Planned patch: a `lightcraft-pipeline` render entry point that accepts a
  precomputed plan (frozen analysis values) and skips per-frame re-analysis when
  it is supplied. Not merged into upstream code in G1.
