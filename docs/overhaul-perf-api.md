# Overhaul perf API (Agent 1 / `rn/oh-perf`)

Public functions, types and config names that Agent 2 (viewer UI) and Agent 3
(Settings wiring) call. Everything here is on branch `rn/oh-perf`.

## Config (`rn_core::config`, re-exported as `rn_core::media::config`)

`config.json` in the app data folder. All fields have serde defaults, so old
or partial files load. Public names match Agent 2's `rn_core::config` API.

- `ViewerProxy { Auto, Full, Half, Quarter }` — `label()`, `key()`,
  `from_key(&str) -> ViewerProxy` (unknown = `Auto`), `source_scale()`,
  `ALL`.
- `SplitterDef { key, default, min, max }`, `SPLITTERS` (short keys:
  `monitor_dock_h`, `job_drawer_w`, `viewer_presets_w`, `viewer_edit_w`,
  `viewer_histogram_h`, `viewer_filmstrip_h`, `preview_metrics_h`),
  `splitter_def(key)`, `clamp_splitter(key, value, window_h)`.
- `AppConfig` fields: `viewer_default_proxy`, `worker_threads`,
  `ram_cache_budget_gb`, `hint_dismissed`, `splitter_monitor_dock_h`,
  `splitter_job_drawer_w`, `splitter_viewer_presets_w`,
  `splitter_viewer_edit_w`, `splitter_viewer_histogram_h`,
  `splitter_viewer_filmstrip_h`, `splitter_preview_metrics_h`.
  Methods: `config_path`, `load(dir)`, `save(dir)`, `splitter(key)`,
  `set_splitter(key, value, window_h)`, `reset_splitter(key)`,
  `clamp_for_window(window_h)`, `clamp_splitters_for_window(w, h)`,
  `effective_worker_threads()`, `ram_budget_bytes()`, `splitters()`.
  Long (`splitter_*`) and short keys are both accepted.
- Helpers: `default_worker_threads()` = `max(1, min(cores - 2, 4))`,
  `resolve_worker_threads(0 = auto)`, `system_ram_gb()`,
  `clamp_ram_budget_gb(gb)` (0.25 ..= min(4, ram/2)).

### AppState fields (in `crates/rn-app/src/state.rs`)

Uses the existing Settings field names (no parallel fields):

- `background_thread_limit: u32` — worker pool setting (0 = auto).
  `AppState::effective_worker_threads()` resolves it.
- `memory_cache_budget_gb: u32` — RAM frame cache budget.
  `AppState::ram_budget_bytes()` returns the clamped byte value.
- `viewer_default_proxy: String` — `"auto" | "full" | "half" | "quarter"`.
  `AppState::viewer_proxy_mode()` returns the enum.
- `tools_hint_dismissed: bool` — persisted via `hint_dismissed` in config.
- `ui_config: AppConfig` and `AppState::save_ui_config()` — used by Agent 2's
  splitters/viewer. `AppState::config_snapshot()` merges live fields.
- `AppState::apply_perf_settings()` — pushes worker count, RAM budget and
  proxy mode into the live decode pool, sequence player and grade session,
  then saves config. **Agent 3: call this from
  `set_background_thread_limit`, `set_ram_cache_budget_gb` and
  `set_viewer_default_proxy` after updating the fields.**
- Splitter helpers for code not using `ui_config`: `splitter_px(key)`,
  `set_splitter_px(key, px)`, `clamp_splitters_for_window(w, h)`.

## Proxy resolution (`rn_core::media`)

- `MAX_INTERACTIVE_EDGE = 1280`.
- `resolve_proxy_max_edge(mode, src_long_edge, viewport_edge, interactive)
  -> Option<u32>` — `None` = full source. `Auto`: fit viewport capped 1280
  while interactive, full source when settled. `Half`/`Quarter`: source long
  edge x 0.5 / x 0.25, capped 1280 while interactive. `Full`: full source.
- `resolve_preview_max_edge(mode, src_long, viewport_edge, interactive) -> u32`
  — grading preview buffer edge (interactive <= 640 px, settled <= 1280 px).
- `fit_scale(src_w, src_h, max_w, max_h) -> f32`.

## Worker pool and cancellation (`rn_core::media::pool`)

- `MediaPool` (`PoolHandle`): `new(workers)`, `from_config(worker_threads)`,
  `set_workers(n)` (live resize, 1..=16), `workers()`, `submit(lane, token,
  job)`, `drop_lane(lane)`, `pending()`, `wait_idle()`, `shutdown()`.
- `Lane { High, Medium, Low }` — workers pick High, then Medium, then Low;
  High/Medium submissions drop queued Low jobs.
- `CancelToken` — `new()`, `cancel()`, `is_cancelled()`; workers skip a
  cancelled job before it starts.
- `Generations { scrub, grade, thumbnail, video }` with
  `bump(Channel) -> u64`, `is_current(Channel, gen)`.
- `SequencePlayer` (`crates/rn-app/src/player`): `DecodePool::from_settings`,
  `set_worker_threads`, `set_proxy(mode, viewport_edge)`, `set_interactive`,
  `cancel_stale`, lanes via `dispatch_lane`; `SequencePlayer::with_limits`,
  `set_proxy_mode`, `set_ram_budget_bytes`, `scrub_to(frame)` (async,
  latest-wins), `seek_and_load` (legacy sync), `wants_redraw()`,
  `repaint_hint`.

## Caches (`rn_core::media::cache`)

- `SourceProxyCache` — key `SourceKey { source_id, frame, scale }`, bounded by
  `ram_cache_budget_gb`; never cleared by grade edits.
- `GradedPreviewCache` — key `GradedKey { source_id, frame, scale,
  grade_revision }`.
- `ThumbnailLru` — key `ThumbKey { frame_index, thumb_size,
  grade_mode_revision }`, cap `THUMBNAIL_LRU_CAP = 512`.
- `split_ram_budget(total) -> (source, graded, thumbs)` = 60/30/10 %.
- `DiskVideoCache` — root `<app data>/viewer/`, cap
  `DEFAULT_DISK_VIDEO_CAP_BYTES = 2 GB`, LRU eviction, stale/incomplete
  cleanup.

## Grade session (`crates/rn-app/src/grade`)

- `GradeSession.proxy: ViewerProxy` — set by the viewer `Proxy` dropdown.
- `GradeSession::set_proxy_mode(mode)`, `set_ram_budget_bytes(bytes)`,
  `set_viewport_edge(px)`.
- `set_filmstrip_viewport(start, visible)` — **Agent 2: call from the
  filmstrip paint/draw code with the visible slot range** so only those slots
  (+ `FILMSTRIP_LOOKAHEAD = 4`, max 64 per request) get thumbnails.
- `request_visible_thumbnails()`, `visible_thumb_indices()`,
  `poll_preview()` (also fires the 250 ms thumbnail debounce and 180 ms
  preview settle), `is_interacting()`, `preview_pending`, `graded`.
- Thumbnails are max `THUMB_MAX = 160` px (160x90 for 16:9), cached in
  `timeline.thumbnail_worker.thumbs` (bounded LRU). During a drag only the
  interactive 640 px proxy is graded; the settled preview is fetched after
  `SETTLE_DEBOUNCE_MS = 180` ms. Histogram is computed from a <= 256 px wide
  subsample and only when `show_histogram`; clipping overlay only when
  `show_clipping` (toggling either auto-triggers a fresh preview in
  `poll_preview`).

## Staged LightCraft pipeline (`rn_grade::staged`)

- `StagedRenderer::new()`, `render_bytes_cached(source_id, bytes,
  grade, options)`, `clear()`, `cached_bytes()`, `decode_count()`,
  `render_count()`, `last_dirty()`.
- `StageDirty { decode, preprocess, color, tone, spatial, finish }`,
  `stage_diff(prev, next) -> StageDirty`.

## Video (`rn_core::media::video`)

- `VideoProxyTask::start(app_data_dir, input)` — streamed 720p JPEG proxy
  (`VIDEO_PROXY_MAX_EDGE = 1280`) into the 2 GB bounded disk cache under
  `<app data>/viewer/proxy-<key>/`, reused when complete, ffmpeg child killed
  on `cancel()`.
- `probe_frame_count(path)`, `proxy_args(...)`,
  `video_proxy_cache_key(path)`, `cleanup_video_cache(app_data_dir)`
  (called on startup and exit), `video_cache_used_bytes(app_data_dir)`.
- `AppState::open_video_file`, `cancel_video_open`, `poll_video_open`
  (existing UI polling loop keeps working).

## Playback clock (`rn_core::media::clock`)

- `MonotonicClock::new(start, end, fps)`, `play(now)`, `pause()`,
  `seek(frame, now)`, `set_speed(speed)`, `tick(now) -> Tick { frame,
  changed, dropped }`, `drop_rate_pct()`.

## Perf harness

`crates/rn-app/examples/perf_harness.rs`:
`cargo run -p rn-app --release --example perf_harness -- [frames_1080p]
[frames_4k]`. Measured numbers are in `docs/overhaul-perf-report.md`.

## Round 2 additions (branch `rn/oh-perf2-decode`)

- `rn_app::decode` (`crates/rn-app/src/decode.rs`):
  - `decode_file_scaled(path, Option<edge>) -> Result<DecodedImage, String>`:
    decodes a frame at (at most) `edge` px on the long side. Checks the disk
    frame cache first (non-EXR, `edge > 0`), uses BUI (`blenderui-sys`
    `BK_imbuf_decode`) for JPEG sources and BUI-only formats, the `image`
    crate for PNG, and the `exr` crate for EXR (BUI 0.5.1 has no EXR decoder).
  - `encode_jpeg(w, h, rgba, quality) -> Option<Vec<u8>>`.
  - `DecodedImage { width, height, rgba, decoder, disk_hit, ms }` (`decoder`
    is `"disk-jpeg"`, `"bui"`, `"image"`, `"exr"`).
- `rn_app::frame_disk` (`crates/rn-app/src/frame_disk.rs`):
  - `init_cache_root(app_data_dir)` — sets `<app data>/viewer/frame-cache/`
    once per process and caps it at `memory_cache_budget_gb` clamped to
    192 MiB..2 GiB. Called from `GradeSession::open`, `AppState::new`.
  - `get_jpeg(path, edge)`, `submit_encode(path, edge, w, h, rgba)` (background
    writer), `flush_pending(timeout)`, `cleanup()` (startup/exit; called from
    `AppState::new` and `cleanup_viewer_on_exit`), `total_bytes()`,
    `entry_count()`, `bucket_edge(edge)` (320/480/640/960/1280), `cap_bytes()`.
  - Entries: `<key>.jpg` + `<key>.complete`; key = hash(path, mtime ns, size,
    edge bucket). LRU order is the `.complete` marker mtime.
- `FrameDecoder::decode_file_proxy` and the grade preview
  (`decode_source_cached`) both go through `decode_file_scaled`.

## Round 2 part 2 additions (branch `rn/oh-perf2-video`)

- `rn_core::media::video::VideoProxyTask`: `start_with_wake(app_data_dir,
  input, Option<ProxyWake>)`, `extracted_frames()`, `total_frames()`,
  `is_finished()`; the cache-hit path counts the cached frames and reports
  finished at once. `ProxyWake = Arc<dyn Fn() + Send + Sync>`.
- `GradeSession::refresh_sequence() -> bool` rescans the sequence folder and
  appends frames that appeared (used while a video proxy builds).
- `AppState` (crates/rn-app/src/state.rs): `video_build`, `video_build_progress`,
  `poll_video_open()` (opens the viewer at 2 frames, then appends at most every
  150 ms), `cancel_video_open()` cancels pending and building tasks,
  `console_view() -> Arc<Vec<ConsoleLogLine>>` (cached snapshot, rebuilt only
  when a line arrives; `CONSOLE_VIEW_LINES = 1000`, `MAX_CONSOLE_LINES = 5000`,
  `MAX_CONSOLE_LINE_CHARS = 1000`).
- UI ids: `viewer-proxy-progress` in the viewer header.
- Automation: `open_grade` accepts a video file path and `grade` JSON has
  `video_build`; `crates/rn-app/examples/perf_round2.rs` measures dock console
  and video first-frame timings.

## Round 2 integration (`rn/oh-perf2-integration`)

- Both caches share `<app data>/viewer/`: the video proxy folders
  (`proxy-<key>/`) and the disk frame cache (`frame-cache/`).
  `DiskVideoCache::cleanup` and `used_bytes()` now only consider `proxy-*`
  folders, so the frame cache is never deleted or counted against the 2 GB
  video cap.
- `init_cache_root` / `cleanup_video_cache` / `frame_disk::cleanup` all run at
  startup (`AppState::new`) and exit (`cleanup_viewer_on_exit`).

## Round 3 additions (`rn/oh-perf2-integration`, video wait and per-frame work)

- `rn_core::media::video::proxy_args`: `fast_bilinear` scale, `-an`, `-q:v 5`.
- `probe_frame_count` tries `stream=nb_frames` first (container header) and
  falls back to `nb_read_packets`; `VideoProxyTask` runs it on a helper thread
  and publishes the count through `total_frames()`, which can be `None` for the
  first frames. The extraction worker counts written frames every 25 ms.
- `GradeSession::append_proxy_frames(count)` grows the frame list from the
  worker's count by name; `refresh_sequence()` runs once when the proxy is
  complete. `AppState::poll_video_open` uses both; the 150 ms rescan is gone.
- `GradeSession::preview_cache` / `preview_hash()`: the preview settings and
  their hash are cached and rebuilt only when the grade, the wheel eyes or the
  device preference change. `request_preview_with_mode` returns before any
  settings work while a playback preview is in flight.
