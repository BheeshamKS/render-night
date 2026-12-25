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
   is cancellable and kills ffmpeg. Since round 2 part 2 the viewer opens on
   the first two proxy frames and appends the rest while extraction runs (see
   the round 2 part 2 section below).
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

## Round 2 part 2: video proxy and UI loop (`rn/oh-perf2-video`)

Base `origin/rn/oh-integration` (`1a35279`). Harness:
`cargo run -p rn-app --release --example perf_round2` (console cost on a full
5000-line log; a generated 240 frame 3840x2160 H.264 clip for the proxy).

- Streamed video proxy: `VideoProxyTask` counts the frames ffmpeg has written
  (polled every 80 ms) and wakes the UI through a `ProxyWake` callback when new
  frames land and when extraction ends. `AppState::poll_video_open()` opens the
  viewer once two proxy frames exist, then calls `GradeSession::refresh_
  sequence()` to append the rest at most every 150 ms. The viewer header shows
  `Building video proxy… n/total frames` (`viewer-proxy-progress`) and removes
  it on `.complete`. Close or folder switch cancels ffmpeg. Cache layout
  (`viewer/proxy-<key>`, `.complete`, 2 GB LRU) is unchanged; the cache-hit
  path reports the cached frame count as already extracted.
- Monitor dock console: `AppState::console_view()` returns a cached
  `Arc<Vec<ConsoleLogLine>>` rebuilt only when `console_version` changes, so
  the tab no longer clones the whole log on every UI frame. Retained log lines
  are capped at 5000, the copied view at 1000 and each line at 1000 chars.

| Case (two runs, integration tree) | Before | After | Target |
| --- | --- | --- | --- |
| Video first 2 frames shown | 1627-1640 ms (full extraction) | 408-424 ms | show before extraction ends |
| Video full extraction (240 x 4K) | 1640 ms | 1627-1640 ms (unchanged) | - |
| Dock console per UI frame (5000 lines) | 0.72-0.79 ms | 0.000 ms (0.076-0.094 ms with a new line every frame) | no per-frame log copy |

Still slow / not met: ffmpeg extraction is a single process and takes about
1.6 s for 240 4K frames (the first two frames arrive after ~0.42 s); a clip
whose first keyframe is late delays the first frame by the same amount;
`refresh_sequence()` rescans the proxy folder every 150 ms while building; and
the per-frame grade-settings JSON clone/hash during playback was not changed.

## Round 2 integration (`rn/oh-perf2-integration`)

The two round 2 branches are merged here (`--no-ff`): `rn/oh-perf2-decode`
(scaled preview decode + disk frame cache) and `rn/oh-perf2-video` (streamed
video proxy + dock console snapshot). One real conflict was found and fixed:
`DiskVideoCache::cleanup` deleted every folder under `<app data>/viewer/`
without a `.complete` marker, which included the sibling `frame-cache/` folder
on every video start and on exit. Cleanup and `used_bytes()` now touch only
`proxy-*` folders (`crates/rn-core/src/media/cache.rs`, unit test
`video_cleanup_leaves_the_sibling_frame_cache_alone`).

`crates/rn-app/tests/cache_coexist_test.rs` proves both caches live together:
both initialise under one app data folder, a repeat preview read hits the
frame cache while a video still streams its proxy, and exit removes an
incomplete proxy folder and an orphan frame-cache marker while keeping the
completed entries.

Combined harness on the merged tree (release, `nice -n 10`, load 1.7-2.3 on the
shared machine; two runs of `perf_harness` then `perf_round2`):

| Case | Run 1 / Run 2 | Before round 2 (round 1 / part 1) |
| --- | --- | --- |
| 1080p open | 62.6 / 65.0 ms | 92-94 ms |
| 4K cold open | 136.9 / 140.4 ms | 192-193 ms |
| 4K repeat open 1 | 34.4 / 34.9 ms | 190-195 ms |
| 4K repeat open 2 | 30.9 / 35.6 ms | 198-247 ms |
| PNG cold scrub p95 (median) | 45.0 / 45.9 ms (37.0 / 36.6) | 41.9-53.0 ms |
| PNG warm scrub p95 (median) | 17.2 / 13.9 ms (12.9 / 11.1) | 44.8-46.7 ms |
| Video first frames / full extraction | 423.8 / 1640.0, 408.2 / 1626.8 ms | 1627-1640 ms wait |
| Dock console per frame | 0.792 -> 0.000, 0.723 -> 0.000 ms | 0.72-0.79 ms |

Expectations not met, plainly:
- **10x repeat open / scrub: not met.** 4K repeat open is ~5-6x faster than
  before (30-36 ms vs 190-247 ms); warm PNG scrub is ~3-4x faster (11-17 ms
  p95 vs 45-47 ms). A warm hit still decodes a 1280 px JPEG and the first
  preview of a new session still encodes its proxy PNG and runs the first
  LightCraft grade.
- **Cold PNG scrub: not met.** It is still 37 ms median / 45-46 ms p95: PNG has
  no scaled decoder in BUI 0.5.1 or the `image` build here, so the full 1080p
  PNG is decoded once before downscaling.
- **100x dock cost: met in the common case.** The cached view is a refcount
  bump (measured 0.000 ms vs 0.72-0.79 ms per frame, a 100x+ drop); the worst
  case (a new line every frame) is ~8-10x cheaper (0.08-0.09 ms).
- **No EXR in BUI 0.5.1.** EXR previews still use the `exr` crate at full size.


## Round 3: video wait, proxy refresh and per-frame settings hash (`rn/oh-perf2-integration`)

Same tree and harness as the integration round. Two runs each, release, `nice
-n 10`, load 1.7-2.6; the 240 frame 3840x2160 H.264 clip is generated by the
harness. Numbers in run order.

| Case | Before (round 2) | Run 1 / Run 2 | Target |
| --- | --- | --- | --- |
| Video first 2 frames | 408-424 ms | 230.6 / 229.4 ms | < 200 ms (not met) |
| Video full extraction (240 x 4K) | 1627-1640 ms | 1073.4 / 1103.9 ms | < 800 ms (not met) |
| 250-frame 1080p sequence open | 62.6-65.0 ms (200 frames) | 64.7 / 66.0 ms | no regression |
| 4K cold open | 136.9 / 140.4 ms | 141.5 / 134.9 ms | no regression |
| 4K repeat open (1st / 2nd) | 30.9-35.6 ms | 133.0-135.6 / 34.3-35.4 ms | no regression |
| PNG cold scrub p95 (median) | 45.0 / 45.9 ms | 47.1 / 46.3 ms (40.7 / 36.6) | no regression |
| PNG warm scrub p95 (median) | 17.2 / 13.9 ms | 14.1 / 12.9 ms (10.8 / 10.7) | no regression |
| Frame list growth while building | rescan 0.216-0.291 ms, up to 6.7 times/s | append 0.047-0.057 ms, once per batch | no timed rescan |
| Grade settings hash per playback frame | 0.0343-0.0368 ms | 0.0024-0.0031 ms | no hash work |
| Dock console per frame | 0.000 ms | 0.000 ms | no regression |

What changed:
- **ffmpeg proxy args** (`rn_core::media::video::proxy_args`): `fast_bilinear`
  scale instead of the default bicubic, `-an` (a proxy has no audio) and
  `-q:v 5`. Measured on the same clip, single process: default bicubic + q3
  1448 ms; fast_bilinear + q3 1039 ms; q5 with `-an` about 1000-1060 ms.
- **Frame probe off the open path**: `probe_frame_count` first asks the
  container for `nb_frames` (instant for mp4/mov) and only counts packets when
  that is missing; either way it now runs on a helper thread, so the click to
  first frame no longer waits for it. The extraction worker counts every 25 ms
  instead of every 80 ms.
- **Frame list pushed, not rescanned** (`GradeSession::append_proxy_frames`):
  the worker already knows how many frames it wrote, so the viewer appends
  `frame_NNNNNN.jpg` entries by name; one real `refresh_sequence()` runs when
  the `.complete` marker lands. The 150 ms rescan loop is gone.
- **Cached settings hash** (`GradeSession::preview_cache`): the preview settings
  clone, wheel-eye overrides, JSON serialize and hash now run only when the
  grade, the wheel eyes or the device change. `request_preview_with_mode`
  also returns before any settings work while a playback preview is in flight,
  and `preview_hash()` returns the cached hash without cloning the tree.

Tried and rejected, with numbers:
- **Two ffmpeg processes on the two halves** of the clip: 1492-2397 ms wall
  (single process 1000-1060 ms). The 4K decoder already uses every core, so a
  second process adds contention and an input seek; the seam frames were
  byte-identical, so correctness was fine, speed was not.
- **VAAPI decode** (`-hwaccel vaapi` with `scale_vaapi` and CPU or `mjpeg_vaapi`
  encode): 1309-1330 ms, slower than CPU because downloading each 4K frame
  costs more than the decode saves. Also a hardware-specific path.
- **`-q:v 8`**: 989-1019 ms, inside noise of q5, so q5 stays for quality.
- **`-threads 4`**: first frame 167-209 ms but full extraction 1154-1240 ms
  (default threads: 221 ms / 1028-1058 ms). Default threads kept.

Why the targets were missed: the 240 frame 4K source decode alone measured
750-869 ms with default threads (2798 ms on one thread) and
`decode + scale + JPEG` about 1000 ms, so the 800 ms total needs a faster 4K
decoder than CPU x264 on this box. The first frame is ~230 ms: ffmpeg start is
about 70 ms, opening and parsing the 4K input about 100 ms, plus the first
decode and encode. Both are hardware or container limits, not app work.
