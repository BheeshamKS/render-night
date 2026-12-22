# ADR: Quick Grade engine built on LightCraft

- Status: G0 accepted; G1 skeleton landed (vendoring, licences, rn-grade skeleton, patch 2 applied, patch 1 stubbed; see section 12)
- Date: 2026-12-22
- Upstream: https://github.com/storytold/lightcraft
- Pinned commit: `6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025` (main, version 0.23.0, 2026-12-22, "Merge #3345 into main")
- Probe clone (outside repo): `~/src/lightcraft`
- Spike: `crates/rn-grade-spike` (standalone crate, not a workspace member)

## Context

Quick Grade needs a Lightroom/Lumetri-style editor for finished image
sequences. Render Night does not re-implement the grading maths: it reuses
LightCraft's engine crates behind a thin `rn-grade` adapter (G1), with a BUI
panel generated from LightCraft's own control list (G2).

This ADR records the G0 findings and the integration decisions. Evidence is in
`docs/evidence/grade-g0/` (log: `spike-log.txt`) and in `docs/lightcraft-spike.md`.

## 1. Upstream pin and license

| Item | Value |
| --- | --- |
| Repo | `https://github.com/storytold/lightcraft` |
| Commit | `6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025` |
| Version | 0.23.0 |
| License | `MIT OR Apache-2.0`, Copyright (c) 2026 ArtCraft Team and the LightCraft contributors |
| External git dep | `storytold/craft-libs` rev `ef61dfcc77558e2c2caea9664c19b35c31a54456` |
| Upstream MSRV | `rust-version = "1.95"`, edition 2024, resolver 3 |
| Local toolchain | `rustc 1.100.1 (20ddd0171 2026-11-25)` |
| BUI MSRV | 1.88 (`blenderui 0.5.1`) |
| Repo CI toolchain | `dtolnay/rust-toolchain@stable` |

No toolchain bump is needed on this machine. Risk: `stable` CI images older than
1.95 will fail once `rn-grade` lands; G1 must document/require Rust >= 1.95 (and
Arch/CachyOS `rust` must be at least that; current local 1.100.1 is fine).

License obligations (carried into G1/G6):

- Keep `LICENSE-MIT`, `LICENSE-APACHE` and `NOTICE` from upstream with the
  vendored tree; add LightCraft + craft-libs entries to `THIRD_PARTY_LICENSES`
  and notices (neither file exists on this branch yet; add them in G1 when the
  first vendored code enters the tree).
- Keep upstream file headers on unmodified files; modified files state that
  they were modified and why. Log every patch in
  `third_party/lightcraft/PATCHES.md` with upstream commit and rationale.
- Add `cargo-deny` config (allow MIT, Apache-2.0, BSD-2/3, ISC, Unicode-3.0,
  Zlib, MPL-2.0 as needed by wgpu stack; deny GPL/AGPL inside the dependency
  tree except our own crates). LightCraft's `crates/segment` is Apache-2.0 only
  and the SAM 3 weights are separately licensed; neither is in the chosen
  minimal set. Confirm no `lightcraft-segment` enters the G1 lock file.
- Never copy ArtCraft/LightCraft logos, wordmarks or brand assets
  (`docs/brand/`, `assets/brand/`). Text attribution only. Do not ship
  `docs/images/` showcase photos or Inter fonts unless actually used.

## 2. Crate layering and minimal set

Probe crate dependencies (path deps to the pinned clone):

`lightcraft-develop`, `lightcraft-color`, `lightcraft-geom`, `lightcraft-raster`,
`lightcraft-codecs` (`default-features = false, features = ["parallel"]`),
`lightcraft-pipeline`, `lightcraft-gpu`; plus `exr 1.73`, `serde_json 1`.

`cargo tree` evidence (recorded during G0):

- None of these pulls `lightcraft-engine`, `lightcraft-catalog`,
  `lightcraft-ui-egui`, `lightcraft-mcp`, `lightcraft-cli` or `lightcraft-segment`
  (no egui, no candle, no SAM 3).
- `lightcraft-gpu` adds `wgpu 30.0.1` and `lightcraft-faces`; no engine/catalog/ui.
- `lightcraft-develop` pulls only `craft-mime`, `lightcraft-geom`,
  `lightcraft-color`, `serde`, `serde_json`, `miniz_oxide`.
- `lightcraft-pipeline` pulls `lightcraft-{color,geom,raster,develop,film,raw,inpaint,meta}`
  plus `craft-libs` crates (`craft-develop`, `craft-develop-model`,
  `craft-cms-profile`, `craft-color`, `craft-color-transform`, `craft-geom`,
  `craft-raw`, `craft-tiff`, `craft-image-codecs`, `craft-jpeg`, ...). The raw
  and inpaint crates come along transitively even though Quick Grade only edits
  rendered frames; they are not exposed to our UI.
- `lightcraft-codecs` with default features off and `parallel` keeps PNG, JPEG
  and TIFF (plus camera-raw preview paths) but avoids the optional AVIF/JXL
  heavy codecs. PNG/JPEG/TIFF decode of Render Night test sequences was
  exercised through this build.

Cost of the minimal set (this machine, release, debug=0, LTO off, codegen units
16, 4 jobs):

| Measurement | Value |
| --- | --- |
| First `cargo build --release` of spike + deps | 4m29s |
| Spike target dir (`~/.cache/cargo-target/rn-grade-spike`) | 814 MB |
| Metadata/git fetch (`cargo metadata` on upstream) | ~2m46s |
| Cargo cache after fetch (registry + git) | ~1.6 GB + ~0.7 GB |
| `cargo vendor --locked` for the spike graph | 262 MB, exit 0 |
| Offline rebuild from vendor tree, empty `CARGO_HOME` | 6m47s, exit 0 |

No full LightCraft workspace build was attempted (disk/time rule). The upstream
checkout stays at `~/src/lightcraft`; its build artifacts live outside the repo.

## 3. Integration strategy: Option B (vendored copy)

Options considered:

- **Option A: pinned git dependency** on the upstream crates.
  Cargo resolves the upstream workspace and its `craft-libs` git rev directly.
  Simple to update, but needs network/git in every clean build, and cannot be
  patched without a fork + `[patch]` indirection.
- **Option B: vendored copy under `third_party/lightcraft/`** (git subtree of
  the needed crates at the pinned commit) with `PATCHES.md`, plus pinned
  `craft-libs` git rev, plus `cargo vendor --locked` for packaging.

**Decision: Option B.**

Why:

1. **Offline clean builds.** `packaging/arch/PKGBUILD` builds from a repo
   tarball (`cargo build --release --locked`) with `options=('!lto' '!debug')`.
   A vendored tree plus a checked/vendored dependency directory needs no git
   fetch in a clean chroot. The spike graph vendored cleanly at 262 MB
   (`cargo vendor --locked`, exit 0) and rebuilt offline with an empty
   `CARGO_HOME` against that vendor tree in 6m47s (exit 0;
   `docs/evidence/grade-g0/offline-build.txt`). `craft-libs` is
   still a pinned git rev in the lock file; packaging (G4/G6) vendors it with
   the same `cargo vendor` step so the build never fetches from the network.
   Known packaging cost: 262 MB vendor directory (`windows` crate ~111 MB is
   included by `cargo vendor` for all targets; can be pruned later or left as
   cargo requires).
2. **Patches are expected.** At least one upstream behaviour change is needed
   (frozen per-sequence analysis, see section 8). Patching a local copy is
   auditable in `PATCHES.md`; patching a git dependency requires a fork.
3. **License control.** Vendoring makes it explicit which files ship, where
   headers/notices live, and what `cargo-deny` scans. Brand assets are excluded
   by construction.
4. **No workspace coupling.** The spike proves the crates are usable outside
   LightCraft's workspace. In G1 the vendored tree keeps a trimmed upstream
   workspace manifest (or per-crate path deps) under `third_party/lightcraft/`
   and `rn-grade` depends on it by path. It is not added to Render Night's
   workspace members; its license and MSRV are checked separately.

Trade-off: updates are manual (re-subtree + re-apply `PATCHES.md`); G1 must
store the upstream SHA in the sidecar (already planned) and in `PATCHES.md`.

## 4. EXR handling

Finding (log `-- b) EXR handling --`):

- `lightcraft-codecs::sniff` returns `None` for EXR; `decode` returns
  `Err(unrecognised image format)`. Upstream's own codecs crate does not open EXR.
- Its lower git dependency `craft-image-codecs` does have an `exr` feature and
  can decode OpenEXR, but it is not wired through `lightcraft-codecs`.
- Render Night fixture `test-sequences/exr/frame_0001.exr`
  (24,900,872 bytes, 1920x1080, uncompressed B/G/R, no chromaticities, linear
  RGB min 0.0 max 1.0 mean 0.4983, non-finite 0) reads fine with the `exr`
  crate 1.73.

Decision:

- **Input EXR:** `rn-grade` reads EXR with the `exr` crate (linear float RGB),
  applies linear Rec.709/sRGB → linear Rec.2020 (D65) through
  `lightcraft_color::SRGB.to_space(&REC2020)` (the pipeline working space), and
  feeds the pipeline as linear float (`Rgb32f`). No upstream EXR patch needed.
- **Headroom decision:** by default (`raw=false`, display-referred source) the
  pipeline clips linear values > 1.0 at default settings; export to 8-bit must
  clip accordingly. For EXR in/out, treat EXR input as scene-linear display
  referred to sRGB primaries; if the user wants highlight headroom, either
  lower exposure or use `raw=true` (film shoulder) — record this in the user
  guide and test both. Measured default output for linear input
  `[0, 0.18, 0.5, 1, 2, 4]`: `raw=false` → sRGB 8-bit `[0,117,187,255,255,255]`;
  `raw=true` → `[0,120,183,234,248,252]`; `raw=true` +1 EV →
  `[0,160,234,248,252,253]`.
- **Output EXR:** `rn-grade` writes linear float EXR with the `exr` crate from
  the pipeline's linear working output (before display transform), not through
  upstream. 8-bit/16-bit PNG/JPEG/TIFF output uses upstream's sRGB encode path.

## 5. `.cube` LUT support

Supported upstream: `lightcraft-pipeline` has a 3D LUT module
(`crates/pipeline/src/lut.rs` re-exporting `craft_develop::lut::Lut3d`, plus
`color_table.rs` and `finish.rs` cube field), `.cube` import for presets and
profiles, and `color_table_tests.rs`. Not required for G1 V1 UI, but available
for later and listed in the port matrix notes.

## 6. Identity test

Finding (log `-- c) identity --`, default `ProcessVersion(28)`):

- 32x32 ICC-tagged sRGB mocks (`docs/evidence/f3/cycles-frame-0001.png`,
  `docs/evidence/phase-t/eevee/frame_0001.png`): CPU and GPU output vs decoded
  sRGB max diff 0/255, 0 differing pixels; PNG encode→decode round trip exact.
- 1080p untagged synthetic frame `test-sequences/1080p_png/frame_0001.png`:
  CPU max diff 1/255 on 5,266 of 2,073,600 pixels (0.25%), GPU 5,338 pixels,
  PNG round trip 1/255. Not bit-exact.

Decision: G1 adds an rn-grade pass-through: when settings equal defaults and
the input is an 8-bit sRGB PNG/TIFF/JPEG (decoded pixels), encode the decoded
pixels directly (or verify a fixed-point sRGB path) so the identity test is
bit-exact for untouched 8-bit output. The upstream pipeline remains the
reference for edited settings (1/255 GPU/CPU agreement). Optional upstream
patch (not required): an identity fast path in the sRGB working-space
round trip. Recorded as rn-grade behaviour, not an upstream maths change.

## 7. GPU vs CPU benchmark

Machine: Quadro M5000M (Vulkan), 1920x1080 / 3840x2160 RGBA8, CPU = upstream
CPU pipeline, GPU = `lightcraft-gpu` wgpu compute path. Times are per render in
ms from `spike-log.txt` (release build; warm values repeated 3x; GPU first
call cold).

| Input / settings | Decode | CPU ms | GPU cold ms | GPU warm ms | CPU vs GPU | Differing pixels |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| 1080p frame 1, defaults | 17.8 | 71.3, 71.0, 71.5 | 1699.5 | 1732.8, 1732.2, 1734.3 | max 1/255 | 74 / 2,073,600 |
| 1080p frame 2, defaults | 18.7 | 73.2, 71.7, 72.6 | 1735.2 | 1768.0, 1746.6, 1753.3 | max 1/255 | 49 / 2,073,600 |
| 4K frame 1, defaults | 78.5 | 285.9, 280.7, 281.2 | 215.1 | 83.3, 82.4, 80.2 | max 1/255 | 168 / 8,294,400 |
| 1080p graded (contrast +20, highlights −35, shadows +30, vibrance +25, clarity +20, dehaze +15, grain 30) | — | 332.9 | — | 1792.6 | max 1/255 | 1409 / 2,073,600 |
| 1080p EXR defaults (via exr adapter) | — | 72.7 | — | 1719.1 | max 1/255 | 299 / 2,073,600 |
| 480x320 mode (profiling) | — | CPU path | — | ~63 | — | — |

CPU fallback proof (`-- f) CPU fallback --`): `gpu::set_enabled(false)` makes
`available=false` with reason `disabled by the GPU rendering preference
(app.gpu)`; `gpu::try_render` returns `NotTried`; CPU renders 1280x720 in
45.7 ms; `set_enabled(true)` restores availability; `begin_shutdown()` +
`wait_idle(10s)` returns true.

**Measured anomaly (blocker for GPU at 1080p on this GPU):** 1080p GPU renders
take ~1.7 s per frame (cold and warm), while 4K GPU takes ~80 ms warm and CPU
1080p takes ~71 ms. `LIGHTCRAFT_PROFILE=1` shows the time in the `gpu sample`
stage (~1686 ms; ~1 ms at 32x32, ~34 ms at 4K), with device buffers growing
~23 MB per repeated 1080p render when no stage cache is passed. Cause is not
yet isolated (source upload/staging path in wgpu on Quadro M5000M); see patch
list. **G1 update:** isolated and fixed in the vendored GPU crate by patch 2
(oversized staging buffer for 1-64 MiB uploads): 1080p GPU is now ~49 ms cold /
~38 ms warm, faster than the ~74 ms CPU path. See section 12 and
`third_party/lightcraft/PATCHES.md`. Consequences:

- Auto device selection must benchmark per resolution on the user's machine
  and cache the decision (G1). On this machine Auto picks CPU for 1080p and GPU
  for 4K.
- GPU 1080p is not a blocker for G0 go; it is a blocker for claiming GPU is
  always faster. G1 must re-test with a persistent stage cache and/or the
  upload patch before enabling GPU at 1080p by default.

## 8. Temporal stability audit

Stages that analyse image content (from upstream source):

| Stage | Where | Analysis |
| --- | --- | --- |
| Auto WB / Auto tone / Auto B&W | `pipeline/src/auto.rs` (512 px proxy), `craft_develop::auto` | per-frame statistics |
| Auto Fix | `auto.rs` (WB + tone in one step) | per-frame statistics |
| Dehaze airlight | `pipeline/src/local.rs` (`frame_airlight` at 384 px proxy, `airlight`) | per-frame estimation |
| V18+ Highlights/Shadows range | `pipeline/src/hs_range.rs` (`wanted`, `frame_range`) | per-frame tonal range |
| Noise reduction / colour noise | `pipeline/src/lib.rs` (`colour_noise`, `black_noise`) | per-frame noise model/fixed tiles |
| Lens blur subject estimate | `pipeline/src/lib.rs` (`lens_blur::subject_estimate`) | content |
| Lateral CA estimate | `pipeline/src/optics.rs` (`estimate_lateral_ca`) | content |
| Content masks | luminance/colour range, Sky/Subject/Background heuristics | content |
| Local tone map | from DNG/ProRAW metadata, not image statistics | metadata only |

Spike test: 480x320 static colour-chart scene, 24 consecutive frames, per-frame
linear noise ±0.004, default settings plus each stage. Metrics in 8-bit levels
from `spike-log.txt` (`-- d) temporal stability audit --`):

| Stage | Max adjacent luma drift | Max adjacent channel drift | Luma range | Mean per-pixel adjacent drift | Frame0 vs 23 max pixel diff |
| --- | ---: | ---: | ---: | ---: | ---: |
| Default (no analysis) | 0.010 | 0.014 | 0.011 | 1.152 | 22 |
| Dehaze +50 | 0.007 | 0.012 | 0.011 | 1.300 | 20 |
| Highlights −50 (V18+ range) | 0.015 | 0.020 | 0.018 | 1.139 | 22 |
| NR colour 50 + luminance 50 | 0.010 | 0.013 | 0.012 | 0.403 | 17 |
| Clarity +40 / texture +20 | 0.009 | 0.014 | 0.011 | 1.579 | 23 |

Per-frame Auto results: Auto WB temp range 3.00 K
(12379–12382 K, tint 0); Auto tone exposure/contrast/highlights/shadows range
0.0000; Auto B&W mix range 0.00. Auto Fix per frame: luma drift 0.013, channel
drift 0.023, range 0.017 (frozen from frame 0: 0.013 / 0.021 / 0.017 — the test
noise level is too low to make Auto tone visibly flicker, but Auto WB varies
with noise and content stages are not guaranteed stable on real moving
footage).

Findings and decisions:

- No large flicker at this noise level; however the frame-to-frame metrics
  reflect noise floor (default mean per-pixel adjacent drift 1.15). Content
  analysis (AirLight, hs_range, NR noise fit, Auto WB/tone/B&W) is recomputed
  every frame by upstream; it *can* flicker on real noisy/moving content.
- **G1 adds "sequence-stable mode" (default on):** compute analysis parameters
  once from a reference frame (or smoothed window) and freeze them for the
  sequence. This requires the upstream patch described in section 10.
  Auto WB/tone/B&W and Auto Fix use the frozen plan; dehaze/hs_range/NR use
  frozen parameters; content masks stay static (G5).
- Flicker test in G1: 24 noisy static frames with a stronger scheduler noise
  range and a real EEVEE fixture; thresholds documented in the test, with the
  failing stage named.

## 9. Film grain seeding

- `Grain { amount, size, roughness, seed }` (`develop/src/settings.rs:1066`,
  default seed 0). Seed is passed to crystal/value grain
  (`pipeline/src/finish.rs`, `bridge.rs:182`), deterministic and
  image-independent; upstream server/UI never changes it.
- Spike: seed 0 twice is byte-identical (`true`); seed 0 vs 1 max diff 25/255,
  135,585 channels >1, 71,562/153,600 pixels differ, mean abs diff 2.466;
  GPU vs CPU grain max diff 1/255 (11 and 16 differing pixels of 16.
- Decision: **per-frame seed = frame number**, set through the public settings
  field in `rn-grade` before each frame render (deterministic, no upstream
  patch). `seed` is hidden from the editable control list (not a user slider);
  it is part of the grade settings sidecar/render plan.

## 10. Expected upstream patches (to log in PATCHES.md during G1)

| # | Patch | Why | Type |
| --- | --- | --- | --- |
| 1 | Frozen-analysis rendering entry point: accept a precomputed plan (Auto WB/tone/B&W results, dehaze airlight, V18+ highlight/shadow range, NR noise model, Auto Fix) and skip per-frame re-analysis when provided | Sequence-stable mode; avoids flicker on real sequences | Upstream patch (pipeline) |
| 2 | GPU 1080p upload/staging: fix `gpu sample` ~1.7 s on Quadro M5000M (G1: isolated to uncached <=64 MiB staging; fixed with oversized staging buffer; stage cache still used) | GPU usable at 1080p | **Applied in G1** (`third_party/lightcraft/PATCHES.md`, `crates/gpu/src/ctx.rs`) |
| 3 | Identity fast path (optional upstream; rn-grade pass-through by default) | Bit-exact untouched 8-bit PNG round trip | rn-grade adapter, optional upstream |
| 4 | EXR input/output adapter (`exr` crate, linear Rec.709 → Rec.2020, EXR writer) | Upstream codecs has no EXR | rn-grade adapter, no upstream patch |
| 5 | Per-frame grain seed = frame number | Film grain must change per frame | Settings field already exists; no patch |
| 6 | `.cube` LUT access (already upstream) | Later UI feature | None |
| 7 | License/notice + cargo-deny wiring for vendored `third_party/lightcraft/` | Compliance | Repo files, not upstream |

## 11. Go / no-go

**GO for G1, with conditions:**

- CPU path works and agrees with GPU within 1/255 on PNG and EXR inputs;
  GPU cold/warm agreement verified.
- `.cube` LUT support exists upstream; EXR path defined via `exr` crate;
  identity needs the rn-grade pass-through described in section 6.
- Temporal audit: no blocker at test noise, but sequence-stable mode must be
  implemented in G1 (patch 1) and verified with a stronger flicker test.
- Grain per-frame seeding is available via the existing `seed` field.
- Conditions/risks: GPU 1080p latency anomaly on Quadro M5000M (Auto must pick
  per resolution; patch 2); upstream MSRV 1.95 and clean-chroot vendoring
  (`cargo vendor` 262 MB) must be handled in G1/G4; no real production
  EEVEE/Cycles render exists in the repo fixtures (only 32x32 mocks and
  synthetic test sequences), so G1/G6 must use fresh real renders for final
  checks.
- No hard blocker found. Installed LightCraft app (0.23.0, running) was not
  clicked; source code and the spike were used for behaviour. Upstream docs
  (parity checklist, gaps, control protocol) were skimmed for scope and
  licensing only.

  ## 12. G1 skeleton status (2026-12-22)

  - **Vendoring:** LightCraft 0.23.0 at `6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025`
    is vendored under `third_party/lightcraft/` (12 crates: develop, color, geom,
    raster, codecs with `parallel`, pipeline, gpu, faces, film, inpaint, meta,
    raw; 4,418,707 bytes / 4.2 MiB, 250 files; `craft-libs` pinned rev
    `ef61dfcc77558e2c2caea9664c19b35c31a54456`). Trims and patches are logged in
    `third_party/lightcraft/PATCHES.md`; `LICENSE-MIT`, `LICENSE-APACHE` and
    `NOTICE` are kept unchanged. No brand assets, docs images, fonts or
    `lightcraft-segment` crates are vendored (the lock has no segment crate).
  - **Licences/MSRV:** root `THIRD_PARTY_LICENSES`, `NOTICE`, `deny.toml`, a
    `cargo-deny` CI job (`check licenses bans sources`; CI workflow only, no
    release jobs touched), and `rust-version = "1.95"` on the root workspace and
    `rn-grade-spike`. Local `cargo-deny 0.22.3` run passes licenses, bans and
    sources (log `docs/evidence/grade-g0/g1-tests.txt`); BUI's GPL-3.0-or-later
    crates and our own workspace crates are explicit exceptions.
  - **GPU anomaly (patch 2, applied):** the ~1.7 s 1080p render was the CPU copy
    into wgpu's staging buffer: allocations up to 64 MiB use an uncached host
    block on this driver (~38 MB/s), while >64 MiB allocations are cached
    (threshold measured between 63.3 and 64.3 MiB). `Gpu::upload` now uses a
    staging buffer just over 64 MiB for aligned 1-64 MiB uploads. Before/after
    (Quadro M5000M Vulkan, ms, cold/warm): 1080p 1732/1742 -> 49/38 (CPU 74);
    720p 782/756 -> 36/40 (CPU 39); 1440p 1732/1701 -> 52/52 (CPU 129);
    4K 87/82 -> 91/79 (CPU 279); 480x320 144/128 -> 52/34 (CPU 8, still CPU
    territory). Full log: `docs/evidence/grade-g0/g1-gpu-upload.txt`. Trade-off:
    a transient staging buffer of at least 64 MiB + 4 KiB per 1-64 MiB upload
    (pooling is a possible follow-up).
  - **rn-grade API (skeleton):** `render_working`, `render_bytes`, `render_file`
    (8-bit sRGB output), `render_exr_bytes`, `render_file_to_exr` (linear float
    EXR output, CPU only because upstream `F32Linear` is CPU-only), `encode_png`,
    `set_gpu_enabled`, `gpu_available`, `gpu_adapter_name`,
    `gpu_unavailable_reason`, `shutdown_gpu`; types `DevicePreference{Auto,Gpu,Cpu}`,
    `DeviceUsed{Cpu,Gpu}`, `RenderOptions{device,sequence_stable,plan}`,
    `RenderOutcome{image,device_used,fallback_reason,identity_pass_through}`,
    `InputKind`, `GradeError`, `SequenceStablePlan` (`from_reference`, `apply`,
    freezes Auto WB via public API; dehaze airlight / V18+ hs_range / NR noise
    model are `TODO(patch-1)`). EXR input is linear sRGB/Rec.709 -> linear
    Rec.2020; EXR output is linear target primaries 0..1 and default settings
    clip values > 1. Identity pass-through is bit-exact for touched-default
    8-bit standard inputs and is bypassed when a sequence plan is active. CPU
    fallback with `set_gpu_enabled(false)` is proven in tests with reason
    `disabled by the GPU rendering preference (app.gpu)`.
  - **Checks:** `cargo fmt --check` (root), `cargo clippy --all-targets -- -D
    warnings` (0 warnings) and `cargo test -p rn-grade` (2 unit + 9 integration,
    all pass) pass; see `docs/evidence/grade-g0/g1-tests.txt`. Initial rn-grade
    test build took 1m33s in the shared target; final incremental clippy 6.4s,
    tests 0.76s. Disk guard OK (target 6.6 GB, free 73 GB).
  - **Not done yet in G1 (unverified/next):** versioned `GradeSettings` wrapper,
    sidecars (`.rn-grade/v1.json`, named versions/A-B), migrations, preset
    import/export, sequence discovery, Auto device benchmark/cache per
    resolution, committed performance report (`docs/grade-perf.md`), stronger
    flicker test with real EEVEE frames, patch 1 implementation, GPU tests are
    local-only (no GPU in CI), cargo-deny advisories are not enabled in the CI
    job, and no UI was built or viewed (G2+).

## 13. G2 engine items (2026-12-22)

- **GradeSettings (versioned wrapper):** `crates/rn-grade/src/settings.rs`.
  JSON shape `{ schema_version: 1, upstream_commit, settings: <upstream
  DevelopSettings> }`; serde + schemars (`GradeSettings::json_schema()`; the
  nested develop settings field is a documented object because upstream types
  do not derive JsonSchema; the control contract is
  `docs/lightcraft-controls.json`). v0 migration accepts a bare upstream
  settings object or `{ upstream_commit, settings }` without
  `schema_version`; unknown newer versions are rejected. `.save`/`.load` and
  `from_json`/`to_json` round-trip. Errors gain `Settings`, `Sidecar`,
  `Preset`, `Sequence` variants.
- **Sidecar (`crates/rn-grade/src/sidecar.rs`):**
  `<sequence_dir>/.rn-grade/<name>.json` (`v1.json`, `v2.json`, ...) each holds
  `{ schema_version: 1, name, upstream_commit, a: GradeSettings, b: GradeSettings|null,
  active: "a"|"b" }`. `GradeSidecar` has `load`, `save`, `list_versions`,
  `next_version_name`, `create_version`, `save_settings(name, slot, grade)`,
  `set_active`, `try_load`; version names are validated (no path traversal).
  Legacy v0 files (bare grade/settings or unversioned `a`/`b`) migrate on read.
  Source frames are never modified; only `.rn-grade/` is written.
- **Auto device benchmark and cache (`device.rs`, `lib.rs`):** on the first Auto
  render at a `(width, height)`, the GPU gets one untimed warm-up, then CPU and
  GPU are timed once each; the faster device is cached for that resolution and
  reused without re-timing. `device_decision(w, h)`, `device_decisions()` and
  `clear_device_cache()` expose the cache; `set_gpu_enabled` and `shutdown_gpu`
  clear it. GPU unavailable/failure reports the CPU fallback reason and caches
  the CPU decision for that size. Measured with the edited grade in
  `docs/grade-perf.md`: 480x320 picks CPU (42.5 vs 45.6 ms), 1280x720 picks GPU
  (58.6 vs 186.2 ms), 1080p GPU (75.1 vs 392.0 ms), 4K GPU (160.0 vs 1769.1
  ms). Benchmark cost is paid once per size (e.g. ~2.1 s once at 4K).
- **Sequence discovery, grain seed, presets:** `discover.rs` scans a folder for
  PNG/JPEG/TIFF/EXR frames (case-insensitive), skips hidden files and
  `.rn-grade`, extracts trailing frame numbers, sorts numbered then unnumbered
  naturally, tolerates non-ASCII and odd names, and reports missing frame
  ranges. `RenderOptions.frame_number` sets `grain.seed` per frame (same frame
  identical, different frames differ). `presets.rs` reads/writes LightCraft
  `.lcpreset` (wrapper/array/bare forms, `lightcraft.preset` format) using
  upstream `Preset::apply_on` for amount 0..200 %, and our `.rngrade` grade
  file (`render-night.grade`, version 1, pin + GradeSettings); legacy v0 import
  is accepted. Native picker UI is G2 UI work, not built here. Grade
  convenience render functions take `GradeSettings`.
- **Tests/checks:** `cargo test -p rn-grade` has 3 unit + 9 integration tests
  (`tests/engine.rs`) + 7 settings/sidecar tests + 7 sequence/preset/flicker/
  grain tests + 2 Auto/fallback tests, all pass locally; `cargo fmt --check`
  and `cargo clippy --all-targets -- -D warnings` pass; `cargo-deny check
  licenses bans sources` passes; logs in
  `docs/evidence/grade-g2/checks.txt`. Performance log:
  `docs/evidence/grade-g2/perf.log` and `docs/grade-perf.md`.
- **Not done / later (G3+):** BUI edit panel, timeline/playback, CLI, export
  job/video; LightCraft's 41 built-in presets (they live in the unvendored
  engine crate); patch 1 frozen dehaze/hs_range/NR (only Auto WB is frozen in
  the flicker test; dehaze/hs/extras still per-frame); golden images; real
  EEVEE/Cycles fixtures; 16-bit PNG/TIFF export; Auto benchmark is not
  persisted and does not re-time when settings change; UI not viewed.

## 14. G2 UI status (2026-12-22)

- **Panel:** `crates/rn-app/src/ui/grade_edit.rs` renders the Edit view from
  `rn_grade::controls::CONTROLS` and the generated `builtin_presets.json` /
  `profiles.json` (41 presets in 10 groups, 22 profiles). No ranges, defaults
  or preset lists are typed in the panel. `crates/rn-app/src/grade/mod.rs`
  owns `GradeSession` (settings, preview state, undo/redo, clipboard,
  versions, A/B, user presets, sidecar, keys) and
  `crates/rn-app/src/grade/preview.rs` runs the proxy preview worker
  (640 px max, latest-wins, `Applying...` only past 100 ms, device from the
  Auto/GPU/CPU dropdown). Sidecar writes remain under `<sequence>/.rn-grade/`;
  source frames are untouched.
- **Widgets:** custom BUI canvases for sliders' tracks, point curves
  (RGB/R/G/B), three color wheels and the viewer. Because BUI runs listeners
  while the frame is lent out (`window.bounds_of` returns `None`), each
  canvas records its painted `Bounds` into a shared map in `GradeSession`;
  listeners read that map. Slider resets are double-click or the section /
  reset-all buttons; an inline reset button was removed because it shifted
  the slider width after the first edit.
- **Session behaviour:** one undo step per drag, typed values, Shift fine
  drag, double-click reset, group copy/paste, named versions and A/B slots,
  Auto light/colour, Auto WB preset, WB eyedropper, B&W treatment/mix,
  clipping overlay, histogram, Original, Y side-by-side, Shift+Y split,
  zoom/pan/fit and the shortcut subset listed in the port matrix. The
  relative Temp control snaps in 1-unit steps (not upstream's 50 K step).
- **G2 limits:** mixer targeted pickers, Alt+Y top/bottom compare, preset
  rename/move/new-group management, Auto Fix/Auto B&W, point-curve presets,
  and verified profile looks are not built or reviewed in G2 (G5/G6 or
  later). The headless e2e uses native-picker test seams for folder and
  preset paths; live desktop dialog clicks are not verified. GPU preview in
  the GUI was not exercised in the headless run.
- **Evidence:** `docs/evidence/grade-g2/ui.md`, `ui-e2e.log` (90 checks),
  `visual-verify.log` (3 sizes), `checks-ui.txt`, `workspace-tests.log`.
  Baselines are in `tests/visual/baseline/` for Tools, Quick Grade and Copy
  Settings at 1100x700, 1280x800 and 1920x1080.
