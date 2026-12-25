# Overhaul perf report (Agent 1 / `rn/oh-perf`)

## How the numbers were measured

- Machine: 8 logical cores, ~15 GB RAM, Linux desktop, 4K-capable GPU present.
- Binary: `cargo build --release -p rn-app --example perf_harness`, run under
  `nice -n 10`, no other build running. Harness source:
  `crates/rn-app/examples/perf_harness.rs`.
- Input: generated PNG sequences in the temp folder (deleted after the run):
  200 x 1920x1080 and 50 x 3840x2160. Nothing in the repo, `.rn-grade/` or the
  user's media is written.
- "Old" numbers are the pre-overhaul code paths that are still in the tree
  (`render_preview_sync` full decode+resize+grade+PNG encode+full histogram+
  full clipping overlay per slider tick, synchronous `SequencePlayer::
  seek_and_load`, full-buffer histogram). They were timed in the same process
  on the same input. The old binary was not rebuilt, and filmstrip "old" is a
  projection (old code requested one render job per frame in the sequence;
  measured single-render cost x frame count).

## Measured (release, this machine)

| Scenario | Target | Old path | New path | Result |
| --- | --- | --- | --- | --- |
| Open 200-frame 1080p sequence to first preview | < 200 ms | n/a (old open also kicked off every thumbnail) | 101 ms total (100 ms first preview) | pass |
| Open 50-frame 4K PNG sequence to first preview | < 200 ms | n/a | 243 ms total (242 ms first preview) | **over** target by ~43 ms (single 4K PNG decode + 960 px preview) |
| Filmstrip thumbnails after open | visible window only | 200 frames queued (projected 200 x 72 ms = ~14.5 s of background work) | 11-28 thumbs (visible slots + 4 lookahead), 160 px max, 512 LRU | pass |
| Slider drag frame (exposure, interactive) | < 50 ms avg | 69-73 ms avg | 18 ms avg, 19-24 ms max | pass (3.8x faster) |
| Preview proxy widths | — | always full-res download+decode | Quarter 480 px 16 ms, Half 640 px 18 ms, Auto 640 px 0.7 ms (cache hit), Full 1280 px 46 ms | pass |
| Histogram (640x360 RGBA) | <= 256 px wide | 230,400 px, all 4 channels (0.11 ms) | 25,680 px (<= 160 px wide after ceil step), skipped entirely when panel hidden | size target passes; wall time is sub-ms either way |
| Scrub p95 (1080p PNG) | < 50 ms p95, UI must not block | 33 ms synchronous on UI thread | UI submit 0.03 ms; async decode p95 59-74 ms | UI target passes; decode p95 **over** 50 ms on PNG (full PNG decode is required before downscale) |
| Playback clock 4x | 24 fps schedule, drop instead of lag | n/a | 96 presented, 0 dropped, frame 97 | pass |
| Idle CPU, paused, 60 Hz poll | ~0% | — | 0.00% of one core over 2 s (32 threads, all waiting) | pass |
| Source proxy cache after open+drag | budget-driven | 192 MiB fixed | 17.7 MB used of the 60% source share of 1536 MiB (budget 1.5 GB default, clamped to min(RAM/2, 4 GB)) | pass |
| Graded preview cache budget | follows `memory_cache_budget_gb` | fixed 1.5 GiB | 460 MiB (30% share) | pass |

Worker pool: `MediaPool` default on this 8-core box = `max(1, min(8-2, 4))` = 4
workers; settings `background_thread_limit = 0` means auto, a value 1..=16 is
applied live through `set_workers` without restarting playback.

## What changed per work-order step

1. **Proxy mode + viewport-scaled decode** (`rn_core::media::proxy`,
   `rn_core::config`, `player/decoder.rs`): `ViewerProxy` Auto/Full/Half/
   Quarter; Auto fits the viewport, capped at 1280 px while interacting and
   full source once settled; preview grading buffer <= 640 px interactive and
   <= 1280 px settled. Config plumbed with the pinned Settings field names
   (`background_thread_limit`, `memory_cache_budget_gb`, `viewer_default_proxy`
   String, `tools_hint_dismissed`). Doc: `docs/overhaul-perf-api.md`.
2. **Worker pool** (`rn_core::media::pool`): bounded `MediaPool` with High /
   Medium / Low lanes (High/Medium drop queued Low), live resize, cancel
   tokens and generation counters. Player decode pool uses it; grade preview,
   thumbnail and cache workers are 3 dedicated threads (bounded, idle when
   nothing is pending).
3. **Latest-frame-wins cancellation**: scrub/grade/thumbnail/video each bump
   their generation and cancel stale tokens; pooled workers skip cancelled
   jobs; filmstrip and cache workers replace their queued job with the newest
   one; video proxy kills the ffmpeg child on cancel and on close.
4. **Caches** (`rn_core::media::cache`): `SourceProxyCache` (60% of budget,
   never cleared by grade edits), `GradedPreviewCache` (30%), `ThumbnailLru`
   (10%, cap 512 entries), all sized from `memory_cache_budget_gb` with the old
   192 MiB as a floor. Video disk cache bounded at 2 GB with LRU eviction.
5. **Virtualized filmstrip + debounced thumbs** (`grade/timeline.rs`,
   `grade/mod.rs`): thumbnails max 160 px (`THUMB_MAX`, 160x90 for 16:9), only
   the visible slot range +/- 4 lookahead (max 64 per job) is ever requested;
   the visible window follows the playhead when the UI has not set one; 250 ms
   debounce on scroll/zoom/frame change; thumbnails settle with the 180 ms
   preview-settle debounce.
6. **Video proxy** (`rn_core::media::video`, `state.rs`): video is decoded once
   into a 720p (<= 1280 px) JPEG sequence under
   `<app data>/viewer/proxy-<key>/` with a `.complete` marker, 2 GB LRU cap,
   stale/incomplete directory cleanup on startup and exit; `open_video_file`
   is cancellable and kills ffmpeg. The viewer still waits for extraction
   before opening the timeline (no streaming playback yet).
7. **Staged LightCraft pipeline + lazy histogram/clipping + idle discipline**:
   `rn_grade::StagedRenderer` with `StageDirty` flags, source decode cache and
   stage cache; interactive drags grade the 640 px proxy buffer from the
   source proxy cache; histogram is computed from a <= 256 px subsample only
   when the panel is shown; clipping overlay only when clipping is on;
   toggling either triggers a fresh preview automatically; the sequence tick
   thread stops waking the UI when the frame did not change (120 ms sleep);
   preview timer is a single shared thread that exits with the handle; console
   log ring buffer stays capped at 100k entries in state.
8. **Perf harness**: `crates/rn-app/examples/perf_harness.rs` (numbers above).

## Verification status and gaps

- Automated: `cargo fmt --check`, `cargo clippy -p rn-core -p rn-grade
  -p rn-app --tests -- -D warnings`, `cargo test -p rn-core --lib` (95),
  `cargo test -p rn-grade --lib` (13), `rn-app` `grade_timeline_test` (5) and
  `r4_sequence_player_test` (11) are clean.
- Not verified: live desktop interaction. All work was done in quiet mode and
  Xvfb-only testing; no window was opened on the real display, so visual
  smoothness, file-dialog video open end to end and real GPU grading were not
  watched by a human.
- Not measured on EXR: the preview path uses the `image` crate, which does not
  decode EXR, so the harness used PNG frames for 1080p/4K. EXR timeline decode
  goes through the rn-grade export path and was not timed here.
- UI items owned by Agent 2 that the backend now supports but cannot be
  changed from this branch: filmstrip paint must call
  `GradeSession::set_filmstrip_viewport(start, visible)` and
  `GradeSession::set_viewport_edge(px)` / set `g.proxy` on dropdown changes;
  the monitor dock should draw only visible console rows (the 100k ring buffer
  is already in state); grade playback should call `poll_preview()` from the
  existing redraw so the settle debounce fires.
- Settings wiring (Agent 3): call `AppState::apply_perf_settings()` after
  changing `background_thread_limit`, `memory_cache_budget_gb` or
  `viewer_default_proxy`.
- Known unrelated pre-existing failure:
  `state::device_badge_tests::inspect_result_sets_the_real_gpu_name_on_the_badge`
  expects a literal RTX 4090 string and is hardware-dependent.
- `crates/rn-app/src/player/**`, `crates/rn-app/src/grade/**` and
  `crates/rn-app/tests/r4_sequence_player_test.rs` were edited even though
  they sit outside the strict `rn-core`/`rn-grade` ownership; they are the
  consumer side of the new engine and are listed here for the merge owner.

## Round 2 part 1: preview decode path and disk frame cache (`rn/oh-perf2-decode`)

Base `origin/rn/oh-integration` (`1a35279`). Harness: `perf_harness.rs` (new
cases `open_4k_cold`, `open_4k_repeat_1/2`, `scrub_png_cold`, `scrub_png_warm`).
All runs: release build, `nice -n 10`, generated 200x1080p and 50x4K PNG frames
in a temp folder. Two runs before and two after, in table order. The machine
was shared with another agent's builds: the "before" pair was re-run when load
was ~1-2; one "after" run hit a load spike (its numbers are marked).

| Case | Before run 1 / run 2 | After run 1 / run 2 | Target |
| --- | --- | --- | --- |
| 1080p open (to first preview) | 92.3 / 93.7 ms | 66.0 / 58.3 ms | no regression (was 101 ms in round 1) |
| 4K cold open | 192.7 / 191.6 ms | 128.4 / 123.3 ms | < 200 ms (met) |
| 4K repeat open 1 | 194.6 /190.2 ms | 30.3 / 30.7 ms | ~10x |
| 4K repeat open 2 | 197.6 / 246.6 ms | 31.1 / 43.5 ms | ~10x |
| PNG cold scrub p95 | 53.0 / 41.9 ms | 49.0 / 51.1 ms | < 50 ms (borderline) |
| PNG cold scrub median | 41.3 / 38.5 ms | 38.5 / 36.3 ms | - |
| PNG warm scrub p95 | 44.8 / 46.7 ms | 10.7 / 12.8 ms | < 16 ms (met) |
| PNG warm scrub median | 33.2 / 39.8 ms | 10.7 / 10.8 ms | - |
| Repeat speedup (median / p95) | 1.0-1.2x / 0.9-1.2x | 3.4-3.6x / 4.0-4.6x | ~10x (not met) |
| Idle CPU (paused, 60 Hz poll) | 6.5 / 7.5 % | 0.5 / 0.0 % | no regression |
| Drag avg (new pipeline) | 39.0 / 32.4 ms | 16.8 / 16.9 ms | no regression |
| Preview Full 1280 (warm) | 44.4 / 41.9 ms | 22.8 / 22.2 ms | - |

Run conditions: the "before" pair was run with load average ~1.5-2. The final
"after" pair was run at load average 0.73 right after the e2e gates. An earlier
"after" pair on the same code, taken while another agent's builds pushed load
to 2-3 with one spike, gave 65.2/61.6 ms (1080p open), 123.7/426.1 ms (4K cold),
38.7/85.8 and 39.4/188.4 ms (4K repeat 1/2), 47.4/42.7 ms cold scrub p95,
14.1/12.9 ms warm scrub p95, 0.5/0.0 % idle CPU; those runs are kept in
`docs/progress-log.md` and are treated as load-affected, not as the result.

What BUI 0.5.1 exposes (checked in the vendored wrapper and the `blenderui-sys`
0.5.1 C sources): `Image::decode(bytes, max_w, max_h)` wraps
`BK_imbuf_decode`, which fits the result inside max_w x max_h. Formats: PNG,
GIF, BMP, TGA, QOI (Wuffs), JPEG (libjpeg-turbo, DCT scaling at decode, no
SIMD), WebP, Radiance HDR, PNM, SVG. **There is no EXR decoder in BUI 0.5.1**,
so EXR previews still go through the `exr` crate. Measured microbenchmarks
(release, ms): BUI PNG 1080p->1280 60.8 vs `image` 24.3; BUI PNG 4K->640 206.9
vs `image` 100.8; BUI cached JPEG 1280 12.5 vs `image` 7.7 vs zune 5.3; JPEG
encode 1280x720 32.8 ms. So BUI is used for JPEG sources (DCT scaling) and the
formats `image` is not built with here; PNG uses `image` (one RGBA buffer,
nearest downscale), and the small-frame JPEG encode/write runs on a background
writer thread.

Still slow / not met:
- Repeat scrub is ~3.3x, not 10x: a warm hit still decodes the 1280 px cached
  JPEG (7-8 ms) plus player dispatch and bookkeeping (about 4 ms).
- Repeat 4K open is ~39 ms (~5x), not 10x: first preview still encodes a proxy
  PNG and runs the first LightCraft grade for the new session (~25 ms floor
  outside the decoder).
- PNG has no scaled decoder in the pinned decoders (Wuffs and `image`/png both
  decode full size), so a cold PNG scrub still decodes the full 1080p PNG once
  before downscaling; that is the ~36-40 ms median.
- EXR decode is unchanged (`exr` crate, full buffer, CPU-only), because BUI
  0.5.1 cannot read EXR.
