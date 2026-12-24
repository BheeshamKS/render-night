# Render Night — Visual Overview (UI brief for review)

Commit: `01e8d5d` (main, 2026-12-24). This document is written from the UI source (`crates/rn-app/src/ui/**`, `crates/rn-app/src/state.rs`, `crates/rn-app/src/tool_kinds.rs`, `crates/rn-app/src/layout_lint.rs`) and from the current visual baselines in `tests/visual/baseline/` and `docs/evidence/` (F4 layout, Tools/Sequence Viewer, Grade G6). Where an old doc or old screenshot disagrees with the code, this brief follows the code and says so.

---

## 1. What Render Night is

Render Night is a local render queue desktop app for Blender, written in Rust with the BUI toolkit. It inspects `.blend` files headlessly, lets you queue jobs with in-memory overrides, runs Blender in the background, shows per-frame progress and logs, and can play a completion sound and run a safe post-queue power action with a cancel countdown. Never opens Blender's GUI, never saves the `.blend`. It also includes a merged **Sequence Viewer** that views, grades (via LightCraft) and exports rendered image sequences and videos.

---

## 2. Main window shell and screen map

The window minimum is **1000 × 640** logical px. Below that, the whole window is replaced by a centred box: **"Window is too small"** and **"Resize the window to at least 1000 x 640 (now W x H)."**

Screen order in the app:

1. **Main shell** (always visible except when the Sequence Viewer or fallback Sequence Player is open)
2. **Queue** (default nav item; empty state, job list, bulk bar, preflight banner, first-run Tools hint)
3. **Job Settings** slide-over drawer (opened from a job row or context menu; called "Editor" in older docs)
4. **Monitor dock** (collapsed slim bar by default; expanded dock with Preview / Frame Times / Console & Log tabs)
5. **Login-free overlays:** context menu, toasts, tooltips
6. **Tools** (2 cards)
7. **Sequence Viewer** (merged Quick Grade screen; replaces nav + page, hides dock)
8. **Sequence Player** (fallback full screen only for formats the grader cannot decode)
9. **Export modal** (from Sequence Viewer)
10. **History**
11. **Settings**
12. **Dialogs:** Keyboard Shortcuts, Job Warnings, Basic Mode Details, Incompatible Overrides Skipped, Resume After Crash, Shutdown Countdown, Confirm Quit, System Diagnostics, Render Presets Manager, Format & Proxy Converter (legacy reachable path)

### 2.1 Main shell wireframes

**Normal page (e.g. Queue):**

```
TOP BAR:   [RENDER NIGHT v0.1.0] | [+ Add .blend] [▶ Start Queue / || Pause / ▶ Resume / Stopping…] [Stop?]        [When finished: ▼] [! N warnings?] [⋮]
LEFT RAIL: [Queue (N)]
           [History]
           [Tools]
           [Settings]
MAIN AREA: (active page)
BOTTOM:    [● Queue idle or job name]              [Frame: --] [Samples: --] [ETA: --]      [▲ Expand Monitor Dock]
```

**Overlays (painted above the page):**

```
(layer order bottom → top)
page → context menu (z 30) → toasts (z 40, bottom-centre above dock) → modal layer (z 50, dim overlay) → tooltip overlay
```

**Sequence Viewer open:**

```
TOP BAR:   same global toolbar as above (still visible)
MAIN AREA: Sequence Viewer fills the area under the toolbar; nav rail and page are replaced; monitor dock is hidden
```

**Sequence Player fallback open:**

```
TOP BAR:   same global toolbar as above
MAIN AREA: "SEQUENCE PLAYER" screen; nav rail and dock hidden
```

There is **no "Grade"**, **no "Converter"**, and **no "Sequence Player"** card in Tools anymore. Tools has exactly two cards: **Sequence Viewer** and **Render Presets Manager** (current baseline `tests/visual/baseline/tools-1280x800.png`). The old `docs/evidence/f4-tools/e2e/01b-tools-cards.png` screenshot still shows three old cards and is stale.

---

## 3. Queue screen

### 3.1 Wireframes

**Empty queue:**

```
TOP BAR:  RENDER NIGHT v0.1.0 | + Add .blend  ▶ Start Queue                 When finished: [Do nothing ▼]  ⋮
LEFT:     Queue 1(0) / History / Tools / Settings
MAIN:     ┌ (first-run tools hint, dismissible) "New: the Tools page has Sequence Viewer for preview, grade and video export, plus Render Presets Manager."  [Open Tools] [×] ┐
          │ (dashed drop zone)                                                                                                    |
          │                  [icon]                                                                                                 |
          │                  Add Blender projects to render                                                                        |
          │                  Opens your system's file browser to pick .blend files                                                |
          │                  [Choose .blend files…]                                                                                 |
          └─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
BOTTOM:   ● Queue Idle                              Frame: --  Samples: --  ETA: --                    [▲ Expand Monitor Dock]
```

**Queue with jobs and one job selected (bulk bar appears; Job Settings drawer optional on right):**

```
TOP BAR:  RENDER NIGHT v0.1.0 | + Add .blend  ▶ Start Queue                 When finished: [Do nothing ▼]  ⋮
LEFT:     Queue (N) / History / Tools / Settings
MAIN:     (preflight warnings banner if any)
          (first-run tools hint if not dismissed)
          [✓ 1 job(s) selected]   [Set Cycles] [Set EEVEE] [Samples: 256] [Res: 100%] [Reset Overrides] [Remove Selected] [Deselect]
          ┌ job row ───────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
          │ [ ] filename.blend                                         [Queued] [GPU · RTX 4090] [N modified]       [Edit] [×]   │
          │     Scene: … | Frames: … | … | Output: …                                               [Folder] [View Sequence] [View Render?] │
          │ (4 px progress bar at bottom edge when Active/Paused/Done/Failed)                                                         │
          └──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
                                                       ┌ Job Settings drawer (380 px, right) ─────────────────────┐
                                                       │ Job Settings                                    [Close]  │
                                                       │ Target: filename.blend                                    │
                                                       │ ESSENTIALS ... (see 5)                                    │
                                                       └──────────────────────────────────────────────────────────┘
BOTTOM:   ● Queue Idle                              Frame: --  Samples: --  ETA: --                    [▲ Expand Monitor Dock]
TOAST:    bottom-centre above dock:  "Added 1 .blend file(s) to queue"                                  [×]
```

**Job context menu (right-click any job row body/control):**

```
positioned at pointer, clamped inside window, 190 × 200
┌──────────────────────┐
│ Edit Job Settings    │
│ Duplicate Job        │
│ Copy Overrides       │
│ Paste Overrides      │
│ Reveal in Folder     │
│ ──────────────────── │
│ Remove Job           │
└──────────────────────┘
```

### 3.2 Queue controls table

| Control label (exact) | Where it sits | What it does | Enabled / disabled |
| --- | --- | --- | --- |
| `RENDER NIGHT` | Top bar, far left | App wordmark | Static |
| `v0.1.0` | Top bar next to wordmark | Version badge from `CARGO_PKG_VERSION` | Static |
| `+ Add .blend` | Top bar, left | Native `.blend` multi-file picker; adds jobs and shows toast `Added N .blend file(s) to queue` | Always clickable; a second picker while one is open shows toast `A file picker is already open.` |
| `▶ Start Queue` | Top bar, left | Starts the queue: pre-check for Blender, dispatches jobs. If a job is still `Inspecting`, start is deferred until inspection ends | Shown when queue is Idle/Done; **no click handler when the queue has 0 jobs** (looks enabled, does nothing) |
| `\|\| Pause` | Top bar, same slot | Pauses a running queue (ignored within 400 ms of start to avoid double-click pause) | Shown only while `Running` |
| `▶ Resume` | Top bar, same slot | Resumes a paused queue | Shown only while `Paused` |
| `Stopping…` | Top bar, same slot | Label only while stopping | Shown only while `Stopping`; no action |
| `Stop` | Top bar, left of the status cluster | Stops the active job/queue | Shown only while `Running` or `Paused` |
| `When finished:` label | Top bar, right group | Label for the post-action dropdown | Static |
| `Do nothing` / `Sleep` / `Hibernate` / `Shutdown` / `Restart` / `Close App` | Top bar dropdown (`dropdown-when-finished`) | Sets the post-queue power action. On completion a 60 s (default) cancel countdown modal appears; any key cancels | Always enabled |
| `! N warnings` | Top bar, right of dropdown | Shows total preflight warning count | Visible only when warnings exist; display-only (no click handler) |
| `⋮` (3 dots) | Top bar, far right | Opens the **Keyboard Shortcuts** modal. Tooltip (450 ms hover): `Keyboard shortcuts (?)` | Always enabled |
| `Queue` + count badge | Nav rail, top | Switches to Queue page; badge shows number of jobs | Always enabled; active item has blue border |
| `History` | Nav rail, 2nd | Switches to History page | Always enabled |
| `Tools` | Nav rail, 3rd | Switches to Tools page | Always enabled |
| `Settings` | Nav rail, 4th | Switches to Settings page | Always enabled |
| `New: the Tools page has Sequence Viewer for preview, grade and video export, plus Render Presets Manager.` | Queue page, top first-run hint (`tools-hint`) | Informational text. Matches the two Tools cards: Sequence Viewer and Render Presets Manager | Visible until dismissed (`×`) |
| `Open Tools` | Hint row, right | Switches to Tools page | Always enabled |
| `×` (hint) | Hint row, far right | Dismisses the hint for the session | Always enabled |
| `Add Blender projects to render` / `Opens your system's file browser to pick .blend files` | Empty queue dashed box | Static copy; the box is styled like a drop zone but drag-and-drop is **not supported** | Static |
| `Choose .blend files…` | Empty queue box | Same as `+ Add .blend` | Always enabled |
| Preflight banner: `! N pre-flight warning(s) detected. Queue will proceed automatically.` or `[!] N blocking issue(s) and M warning(s) detected.` + optional `· Auto-continuing in Ns...` | Queue page above list | Shows preflight result; rendered only when there is a report with warnings/errors and the banner is not dismissed | Visible while warnings/errors exist |
| `Render Anyway` | Preflight banner, top-right | Clears blocking preflight and starts the queue | Always enabled when banner visible |
| `Dismiss` | Preflight banner, top-right | Hides the banner (does not delete warnings) | Always enabled when banner visible |
| Up to 3 warning rows: `[CODE] job name: message` | Preflight banner body | Lists warnings | Static |
| `Fix: <label>` | Warning row, right | Applies the warning's quick fix (e.g. switch to CPU or continuous range) | Only when the warning has a quick fix |
| `Ignore` | Warning row, right | Ignores that warning id and re-runs preflight | Always enabled |
| `✓ N job(s) selected` | Bulk bar, left | Selection count | Visible only while ≥1 job selected |
| `Set Cycles` | Bulk bar, right | Sets engine override `CYCLES` on all selected jobs | Visible when selection > 0 |
| `Set EEVEE` | Bulk bar, right | Sets engine override `BLENDER_EEVEE_NEXT` on all selected jobs | Visible when selection > 0 |
| `Samples: 256` | Bulk bar, right | Sets Cycles samples to 256 on selected jobs (label is fixed, not the current value) | Visible when selection > 0 |
| `Res: 100%` | Bulk bar, right | Sets resolution percentage to 100 on selected jobs (fixed label) | Visible when selection > 0 |
| `Reset Overrides` | Bulk bar, right | Clears overrides on selected jobs | Visible when selection > 0 |
| `Remove Selected` | Bulk bar, right | Removes selected jobs, shows Undo toast | Visible when selection > 0 |
| `Deselect` | Bulk bar, right | Clears selection | Visible when selection > 0 |
| Job row tick box (`✓` or blank) | Job row, line 1, far left | Toggles row selection; tooltip `Select job` | Job Queued/Completed etc. — always |
| Job filename | Job row, line 1 | Truncated filename; right-click opens context menu | Static |
| Status chip | Job row, line 1 | One of: `Queued`, `⟳ Inspecting`, `Rendering` / `Converting` / `Grading`, `Paused`, `Completed`, `Failed`, `Failed (no frames produced)`, `Canceled` | Static |
| Device badge | Job row, line 1 | Device text (default `GPU` if unknown); green for GPU/convert jobs, grey for CPU | Static |
| `⚡ Basic mode` | Job row, line 1 | Opens **Basic Mode** details modal | Only when job is in Basic mode |
| `! N warning(s)` | Job row, line 1 | Opens **Pre-Flight Warnings** modal for that job | Only when that job has warnings |
| `N modified` | Job row, line 1 | Count of overrides in the job diff | Only when job has overrides |
| `Resume from frame N` | Job row, line 1 | Re-queues failed job from last frame + 1 (or range start) | Only when status is `Failed` |
| `Edit` | Job row, line 1, right | Opens Job Settings drawer for this job | Always |
| `×` (remove) | Job row, line 1, far right | Removes job with Undo toast; tooltip `Remove job` | Always |
| Effective settings summary line | Job row, line 2 | Read-only text, e.g. `Scene: Scene | Frames: 1..250 (250 f) | 1920x1080 (100%) | Cycles · GPU · RTX 4090 (128 spl) | Output: //render/` | Static |
| `Folder` | Job row, line 2, right | Reveals job output folder in the native file manager | Only when job is `Completed` |
| `View Sequence` | Job row, line 2, right | Opens frames folder in Sequence Viewer (or video if no frames) | Only when job is `Completed` |
| `View Render` | Job row, line 2, right | Opens the job's video output in Sequence Viewer | Only when job is `Completed` and a video file exists |
| Progress bar | Job row, bottom edge (4 px) | Job progress; green while active, red on failed, dim on done/paused | Shown only for Active/Paused/Done/Failed; hidden while Queued |
| Toast message | Bottom-centre above dock | Info ~4 s, warning ~8 s, error until closed; max 3 recent; older collapse into `N older notification(s) — click to clear` | Click toast or `×` or Esc (top toast) dismisses |
| Toast action buttons | Inside toast, e.g. `Undo`, `Open Folder`, `View Sequence`, `View Render` | Runs the action (undo removal, reveal folder, open viewer) | Only when the toast has actions |
| Toast `×` | Inside toast, far right | Dismisses that toast | Always |

### 3.3 Job context menu controls table

Opens on right-click on a job row body or painted row control. Clamped inside the window. Esc or any left click outside closes it. Menu items are buttons.

| Control label | Where | What it does | Enabled |
| --- | --- | --- | --- |
| `Edit Job Settings` | Menu item 1 | Opens Job Settings drawer | Always |
| `Duplicate Job` | Menu item 2 | Duplicates job | Always |
| `Copy Overrides` | Menu item 3 | Copies job overrides to internal clipboard | Always |
| `Paste Overrides` | Menu item 4 | Pastes overrides; incompatible keys show **Incompatible Overrides Skipped** modal | Always |
| `Reveal in Folder` | Menu item 5 | Reveals `.blend` in native file manager | Always |
| `Remove Job` | Menu item after separator | Removes job with Undo toast | Always |

### 3.4 Monitor dock (collapsed and expanded)

**Collapsed slim bar (default, 34 px):**

```
[●] Active job name or "Queue Idle"            Frame: x/y  Sample: a/b  ETA: mm:ss                 [▲ Expand Monitor Dock]
```

**Expanded dock (240 px):**

```
[Preview] [Frame Times] [Console & Log]      Active: <job name>                             [▼ Collapse Dock]
┌ Preview tab ────────────────────────────────────────────────┐ ┌ Render Metrics ┐
│  [image, object-fit contain, 88 px high, clickable]          │ │ Render Metrics │
│  "Last finished frame" / "Video preview (first frame, …)"    │ │ Job: …         │
│  "Frame N of M · file · Sample a/b"                          │ │ Resolution: …  │
│  "Click to open in Sequence Player"                          │ │ Engine: …      │
│  or empty: "Waiting for the first frame" + [Choose Frames Folder…] [View Frames] │ │ Sample a/b │
└──────────────────────────────────────────────────────────────┘ └────────────────┘
Frame Times tab: sparkline of frame durations (failed frames marked)
Console & Log tab: scrolling monospace rows  "[STDOUT] line" / "[STDERR] line" (errors red)
```

| Control label | Where | What it does | Enabled / disabled |
| --- | --- | --- | --- |
| Status dot | Slim bar, left | Green running, orange paused, grey idle | Static |
| Job name / `Queue Idle` | Slim bar, left | Active job name or idle text | Static |
| `Frame: --` / `Frame x/y` | Slim bar, centre | Current frame | Static |
| `Samples: --` / `Sample a/b` | Slim bar, centre | Current sample | Static |
| `ETA: --` / `ETA: mm ss` | Slim bar, centre | ETA | Static |
| `▲ Expand Monitor Dock` | Slim bar, right | Expands dock | Always |
| `Preview` | Expanded dock tab | Preview tab (default) | Always |
| `Frame Times` | Expanded dock tab | Sparkline tab | Always |
| `Console & Log` | Expanded dock tab | Log tab | Always |
| `Active: <job name>` | Dock header, middle | Active job name | Static |
| `▼ Collapse Dock` | Dock header, right | Collapses dock to slim bar | Always |
| `Choose Frames Folder…` | Preview tab empty state | Opens native folder picker → Sequence Viewer | Only shown when no preview image exists |
| `View Frames` | Preview tab empty state | Opens last finished frames folder in Sequence Viewer | Only when a last-finished-folder exists |
| Preview image | Preview tab left | Loads last finished frame (PNG/JPEG/WebP/BMP/TGA/TIFF or tone-mapped EXR); click opens the viewer at that frame; label `Last finished frame` or `Video preview (first frame, extracted with ffmpeg)`, plus `· tone-mapped preview` for EXR | Clickable only when an image is decoded |
| Preview status text | Preview tab | `Waiting for the first frame`, `Decoding frame N: file`, `Decoding preview frame...`, `Extracting video thumbnail with ffmpeg...`, `Video output: preview after the job finishes`, `Preview unavailable: <err>` | Static |
| `Render Metrics` panel | Preview tab right (220 px) | Shows `Job:`, `Resolution:`, `Engine:`, optional `Sample a/b` | Static, scrollable |
| `[STDOUT]` / `[STDERR]` + line | Console tab | Log lines; error lines red; max height kept at 100,000 entries | Static |

---

## 4. Job Settings drawer ("Editor")

Right slide-over, 380 px wide, scrollable body, full height under the toolbar. Opens from `Edit` on a row or `Edit Job Settings` in the context menu.

### 4.1 Wireframe

```
┌ Job Settings                                         [Close] ┐
│ Target: filename.blend                                      │
│ ESSENTIALS                                                   │
│ Render Engine            [Cycles ▼]            modified Reset │
│ Compute Device           [GPU Compute ▼]                     │
│ Resolution (X × Y)       modified                            │
│                          [1920] × [1080]                     │
│ Resolution Scale %       [slider 25..200]  [100]             │
│ Frame Range (Start·End·Step)                                 │
│                          [1] .. [250] + [1]                  │
│ Cycles Render Samples    [128]       (or EEVEE TAA Samples)  │
│ [Choose folder…]  //render/Scene_0001.png                    │
│ Output Directory & Pattern                                   │
│                          [ //render/ ]                       │
│ Stitch to MP4 when finished                         [Off]    │
│ ▸ ALL SETTINGS (RNA SCHEMA-DRIVEN)                           │
└──────────────────────────────────────────────────────────────┘
```

### 4.2 Controls table

| Control label | Where | What it does | Enabled / disabled |
| --- | --- | --- | --- |
| `Job Settings` | Drawer header, left | Title | Static |
| `Close` | Drawer header, right | Closes drawer (Esc also closes drawer when nothing else is open) | Always |
| `Target: <filename>` | Drawer body, top | Shows job name (truncates) | Static |
| `ESSENTIALS` | Section label | Heading | Static |
| `Render Engine` dropdown: `Cycles`, `EEVEE`, `Workbench` | Essentials | Sets override `scene.render.engine` (`CYCLES`, `BLENDER_EEVEE_NEXT`, `BLENDER_WORKBENCH`) | Always; shows `modified` + `Reset` when overridden |
| `Compute Device` dropdown: `GPU Compute`, `CPU` | Essentials | Sets override `scene.cycles.device` | Always |
| `Resolution (X × Y)` with two number fields (`1920` × `1080` defaults) | Essentials | Sets `scene.render.resolution_x` / `_y` | Always |
| `Resolution Scale %` slider 25–200 + number | Essentials | Sets `scene.render.resolution_percentage` | Always |
| `Frame Range (Start · End · Step)` fields connected by `..` and `+` | Essentials | Sets job range start/end/step (Simple range) | Always. There is **no UI** for Scene Default / Custom expression / Single Still modes in this drawer even though state supports them |
| `Cycles Render Samples` / `EEVEE TAA Samples` number field | Essentials (label changes with engine) | Sets `scene.cycles.samples` or `scene.eevee.taa_render_samples` | Always |
| `Choose folder…` | Essentials, output row | Native folder picker; sets job output folder and shows toast `Output folder set to <dir>` | Always |
| Output path preview text | Next to `Choose folder…` | Live expanded per-frame path, e.g. `//render/Scene_0001.png`; red warning if unknown token | Static |
| `Output Directory & Pattern` text field | Essentials | Sets override `scene.render.filepath` | Always |
| `Stitch to MP4 when finished` toggle showing `Off` or `On` | Essentials | Enables optional post-step that makes `<project>.mp4` (24 fps, H.264, CRF 18) after the Blender job | Always |
| `modified` tag + `Reset` button | Appears at the right of any overridden setting row | Removes that override | Only when that key is overridden |
| `ALL SETTINGS (RNA SCHEMA-DRIVEN)` | Collapsible `<details>` at bottom | Expands the schema-driven property tree built from the inspected file: `scene.render.*`, `scene.image_settings.*`, then `scene.cycles.*` or `scene.eevee.*`, sorted by key. Renders dropdowns for ENUM, checkbox for BOOLEAN, slider (max ≤ 1000) or number field for INT/FLOAT, text field for STRING, with `modified` + `Reset` per row | Collapsible; **the property widgets inside have no change handlers and do not write overrides** (display-only hooks) |

Note: there is no `Save Preset` control in this drawer, although the Presets Manager modal text says to save from it (see section 7 and known limits).

---

## 5. Tools screen

### 5.1 Wireframe

```
Tools
Sequence Viewer (view, grade, convert and video export in one place) and Render Presets Manager. Every card here has a working handler.

┌ [VIEW] Sequence Viewer ───────────────────────────┐  ┌ [PROFILES] Render Presets Manager ─────────────┐
│ Open a rendered frame sequence or video: timeline, │  │ Create, export and import reusable override    │
│ transport, graded preview, LightCraft grade panel, │  │ profiles across scenes, and copy overrides     │
│ and export to graded frames or a video (ffmpeg).   │  │ between jobs with engine compatibility checks. │
│ Source frames are never modified; settings stay in │  │ N preset(s) available.                         │
│ a sidecar under .rn-grade/.                        │  │                                                │
│ [Open Sequence…]                                   │  │ [Manage Presets]                               │
└────────────────────────────────────────────────────┘  └────────────────────────────────────────────────┘

(optional) Last finished render: <folder path>   [View Sequence]
```

### 5.2 Controls table

| Control label | Where | What it does | Enabled / disabled |
| --- | --- | --- | --- |
| `Tools` heading + subtitle | Page top | Static text | Static |
| `VIEW` badge, `Sequence Viewer`, description | Card 1 | Static copy; card width 400 px, wraps to next row when narrow | Static |
| `Open Sequence…` | Card 1 button | Opens native folder picker; loads folder into merged Sequence Viewer (Quick Grade); falls back to Sequence Player for formats the grader cannot decode (e.g. DPX); no frames → toast `No image frames found in <dir> (<err>)` | Always |
| `PROFILES` badge, `Render Presets Manager`, description + `N preset(s) available.` | Card 2 | Static copy | Static |
| `Manage Presets` | Card 2 button | Opens Render Presets Manager modal | Always |
| `Last finished render: <dir>` | Under cards, left | Shows last finished job's output folder | Visible only after a job finishes |
| `View Sequence` | Under cards, right of path | Opens that folder in Sequence Viewer | Visible only with last finished folder |

---

## 6. Sequence Viewer (merged view + grade + export)

This full-area screen replaces the nav rail and page while open. The global top toolbar stays; the monitor dock is hidden. It is the single viewer for frames, grading, conversion and video export.

### 6.1 Wireframe (1280 × 800 baseline)

```
GLOBAL TOP BAR: RENDER NIGHT v0.1.0 | + Add .blend  ▶ Start Queue     When finished: [Do nothing ▼]  ⋮

VIEWER TOP BAR ROW 1:
[Back] [Open Sequence…] "Sequence Viewer — <dir>"  "(6) frame(s)(, N gap(s))"  [Applying...] [cpu] [Auto ▼]
VIEWER TOP BAR ROW 2:
Versions [v1 A] [v1 B]  [+ Version] [A] [B]            [Auto] [B&W] [Reset All] [Export…] [Undo] [Redo] [Copy...] [Paste...]  <status>

LEFT: PRESETS (198 px)          CENTER: VIEWER                         RIGHT: EDIT panel (356 px)
┌──────────────────────┐  ┌──────────────────────────────────────┐  ┌───────────────────────────┐
│ PRESETS              │  │ [Fit: On] [100%] [Original] [Side by │  │ HISTOGRAM (86 px)         │
│ Amount [==100==] 100%│  │  Side] [Split] [Clipping] [Histogram]│  │───────────────────────────│
│ [Save] [Import]      │  │                                Fit   │  │ EDIT              v1 · A  │
│ [Export]             │  ├──────────────────────────────────────┤  │ Profile [Basic · Color ▼] │
│ ── Favourites ──     │  │                                      │  │ Amount [===100===] [100]  │
│ ── User Presets ──   │  │            [graded image]            │  │ ┌ v Light          eye ┐  │
│ ── Color ──          │  │                                      │  │ │          [Reset Section]│
│   Warm Glow    [*][-]│  │                                      │  │ │ Exposure   [==0==] [0]│
│   Cool Morning  [-]  │  │                                      │  │ │ Contrast   [==0==] [0]│
│ ...                  │  ├──────────────────────────────────────┤  │ │ Highlights ...        │
│ ── Film ── ...       │  │ frame_0001.png (1/6)       Graded    │  │ └───────────────────────┘
│ ── B&W ── ...        │  └──────────────────────────────────────┘  │ ┌ > Color         eye ┐  │
│ ── Landscape ── ...  │                                            │ ┌ > Effects       eye ┐  │
│ 36 built-in · 0 user │                                            │ ┌ > Tone Curve    eye ┐  │
└──────────────────────┘                                            │ ┌ > Detail        eye ┐  │
                                                                    │ ┌ > B&W           eye ┐  │
                                                                    └───────────────────────────┘
BOTTOM CONTROL BAR:
[Play] [J] [K] [L] [Prev] [Next] [Set In] [Set Out]   [-] [+] [Timeline: Graded] [Cache graded preview]  00:00:00:01
                                                      ┌──────────── filmstrip (86 px) ─────────────┐      Frame 1 / 6
                                                      │ 1  2  3  4  5  6 ...  IN / OUT / playhead  │      24 fps · 1x
                                                      └────────────────────────────────────────────┘
```

### 6.2 Viewer top bar controls

| Control label (exact) | Where | What it does | Enabled / disabled |
| --- | --- | --- | --- |
| `Back` (`grade-close`) | Top bar row 1, far left | Closes Sequence Viewer and returns to the previous page (also Esc) | Always |
| `Open Sequence…` (`btn-viewer-open`) | Top bar row 1 | Native folder picker to load another sequence (closes/replaces current session) | Always |
| `Sequence Viewer — <dir>` | Top bar row 1 | Folder name (truncated to 220 px) | Static |
| `<n> frame(s)` / `, <g> gap(s)` | Next to title | Frame count and missing-frame gap count | Static |
| `Applying...` | Row 1, right | Status while preview applies | Appears only while applying |
| Preview device label, e.g. `cpu` / `gpu` / `preview` | Row 1, right | Current preview device | Static |
| `Auto` / `GPU` / `CPU` dropdown (`grade-device`) | Row 1, far right | Preview/export device preference; changing re-renders preview | Always |
| `Versions` label | Row 2, left | Static | Static |
| Version buttons e.g. `v1 A`, `v1 B` | Row 2 | Switch named version (saved in `.rn-grade/vN.json`); active version shows slot letter | Always |
| `+ Version` | Row 2 | Creates a new version from current settings | Always |
| `A` / `B` | Row 2 | Switch A/B look slot | Always |
| `Auto` (`grade-auto`) | Row 2, right group | Computes auto light/colour from preview pixels (needs preview ready; else status `Preview is not ready for Auto.`) | Always clickable |
| `B&W` / `B&W: On` (`grade-bw`) | Row 2 | Toggles B&W treatment | Always |
| `Reset All` (`grade-reset`) | Row 2 | Resets the whole grade | Always |
| `Export…` (`grade-export-open`) | Row 2 | Opens the Export modal (section 8) | Always |
| `Undo` / `Redo` | Row 2 | Undo / redo grade edits | Always (no-op at history ends) |
| `Copy...` / `Paste...` | Row 2 | Opens **Copy Settings** / **Paste Settings** group popup (see 6.6) | Always |
| Status message | Row 2, far right | e.g. `Saved preset: My Preset 1` (truncated 160 px) | Appears when set |

### 6.3 Presets column controls

| Control label | Where | What it does | Enabled |
| --- | --- | --- | --- |
| `PRESETS` | Left column header | Heading | Static |
| `Amount` slider 0–200 + `100%` readout | Left column header | Preset amount (`profile.amount`); also shown as a slider inside Edit | Always |
| `Save` (`grade-preset-save`) | Left column header | Saves current settings as a new user preset named automatically `My Preset N` (no name prompt) | Always |
| `Import` (`grade-preset-import`) | Left column header | Native file picker to import `.lcpreset`; updates status message | Always |
| `Export` (`grade-preset-export`) | Left column header | Native save dialog to export current preset; updates status message | Always |
| Group headings: `Favourites`, `User Presets`, then built-in groups (`Color`, `Film`, `B&W`, `Landscape`, …) | Preset list | Group labels; Favourites shown first if any | Static |
| Preset row name (e.g. `Warm Glow`, `Cool Morning`, `Vivid Pop`, `Soft Pastel`, `Faded Matte`, `Warm Film`, `Muted Film`, `Soft B&W`, `Selenium Tone`, `Sepia Tone`, `Crisp Landscape`, `Golden Hour`, `Crisp Vista`, `Deep Sky`, `Lush Greens`) | Preset list | Click applies that preset; highlighted when last applied | Always |
| `*` / `-` favourite toggle | Right of each preset name | Toggles favourite; `*` = favourite | Always |
| `x` delete | Right of user preset rows only | Deletes user preset | Only for non-built-in presets |
| `36 built-in · 0 user` | Left column footer | Counts (built-in count after G6 review) | Static |

### 6.4 Viewer toolbar, canvas and footer

| Control label | Where | What it does | Enabled |
| --- | --- | --- | --- |
| `Fit: On` / `Fit` | Viewer toolbar, left | Turns fit-to-window zoom on and resets pan | Always |
| `100%` | Viewer toolbar | Absolute 1:1 zoom, reset pan | Always |
| `Original: On` / `Original` | Viewer toolbar | Shows original (before grade). In compare modes the view uses split/side-by-side instead | Always |
| `Side: On` / `Side by Side` | Viewer toolbar | Toggles side-by-side before/after; clears `Original` | Always |
| `Split: On` / `Split` | Viewer toolbar | Toggles split before/after view | Always |
| `Clipping: On` / `Clipping` | Viewer toolbar | Toggles clipping overlay (graded image) | Always |
| `Histogram: On` / `Histogram` | Viewer toolbar | Shows/hides histogram at top of Edit panel | Always |
| Zoom readout `Fit` or `N%` | Viewer toolbar, right | Current zoom | Static |
| Viewer canvas | Centre | Displays graded/original/side-by-side/split; scroll wheel zooms 0.05–16× (turns fit off); drag pans; double-click resets to fit; when eyedropper is on, click sets white balance (`Eyedropper: click the image to neutralise white balance (W)`) | Interactive always |
| Labels drawn on canvas | Canvas | `Before` / `After` in compare modes; `Original` when showing original; `Rendering preview...` / `No preview yet` / `Preview error: <err>` | Static state |
| Footer left | Under viewer | Frame label e.g. `frame_0001.png (1/6)` | Static |
| Footer middle | Under viewer | `Graded`, `Original`, `Before \| After` or `Split before/after` | Static |
| Footer right | Under viewer | `CPU fallback: <reason>` when relevant | Only when fallback occurred |

### 6.5 Edit panel controls (right, 356 px, scrollable)

Slider rows all have: label (106 px), draggable track, number field. Hover shows tooltip `"<label>: <min> to <max>, default <default> (double-click resets, Shift-drag is fine)"`. Double-clicking the label/track resets that control. Typing in the number field sets the value. Shift-drag is fine adjust.

| Control label | Where | What it does | Enabled |
| --- | --- | --- | --- |
| `EDIT`, `v1 · A` | Edit panel top | Heading + current version and slot | Static |
| `Profile` dropdown | Edit panel top | Lists built-in profiles as `<group> · <name>` (e.g. `Basic · Color`); selecting applies profile id and re-renders | Always |
| `Amount` slider (0–200) | Edit panel top | Same as preset amount | Always |
| Section headers `Light`, `Color`, `Effects`, `Tone Curve`, `Detail`, `B&W` with `v` / `>` chevron | Edit panel | Click opens/closes section. Each has an enable toggle button showing `eye` or `off` (stops propagation, disables that section) | Always; sections start with **Light and Color open** in the baseline |
| `Reset Section` | Inside each open section, top-right | Resets that section's controls (`grade-section-reset-<key>`) | When section is open |
| Light sliders: `Exposure`, `Contrast`, `Highlights`, `Shadows`, `Whites`, `Blacks` | Light section | Adjust light | Always |
| `White Balance` dropdown: `As Shot`, `Auto`, `Daylight`, `Cloudy`, `Shade`, `Tungsten`, `Fluorescent`, `Flash`, `Custom` | Color section | Sets WB mode | Always |
| `Picker (W)` / `Picker: On (W)` | Color section, right of WB dropdown | Toggles eyedropper; then click viewer image to neutralise WB | Always |
| Color sliders: `Temp`, `Tint`, `Vibrance`, `Saturation` | Color section | Color controls | Always |
| `Color Mixer` heading + band labels `Red`, `Orange`, `Yellow`, `Green`, `Aqua`, `Blue`, `Purple`, `Magenta` | Color section | Band headers with colour swatch | Static |
| Per band: `<Band> Hue`, `<Band> Saturation`, `<Band> Luminance` (24 sliders) | Color section | HSL mixer per colour band | Always |
| `Color Grading` heading | Color section | Subheading | Static |
| Wheels `Shadows`, `Midtones`, `Highlights` | Color section | Drag on colour wheel to set hue/saturation; double-click resets wheel; each has `eye`/`off` toggle; readout `h <hue> s <sat>` | Always |
| Grading sliders: `Shadows Luminance`, `Midtones Luminance`, `Highlights Luminance`, `Global Hue`, `Global Saturation`, `Global Luminance`, `Blending`, `Balance` | Color section | Grading controls | Always |
| Effects sliders: `Texture`, `Clarity`, `Dehaze` | Effects section | Effects controls | Always |
| `Vignette` subheading + `Style` dropdown: `Highlight Priority`, `Color Priority`, `Paint Overlay` | Effects section | Vignette style | Always |
| Vignette sliders: `Vignette`, `Midpoint`, `Roundness`, `Feather`, `Highlights` | Effects section | Vignette controls | Always |
| `Grain` subheading + sliders `Grain`, `Size`, `Roughness` + note `Grain seed is set per frame by the engine (frame number).` | Effects section | Film grain controls | Always; seed is fixed per frame by the engine |
| `Parametric Curve` subheading + sliders `Highlights`, `Lights`, `Darks`, `Shadows`, `Shadows split`, `Midtones split`, `Highlights split`, `Refine Saturation` | Tone Curve section | Parametric curve controls | Always |
| `Point Curve` subheading; tabs `RGB`, `R`, `G`, `B` (active tab has ` *`); `N point curve(s)`; curve canvas; `Reset All Curves`; hint `Click adds a point · drag moves · double-click deletes` | Tone Curve section | Click canvas adds point, drag moves, double-click point deletes; right-click canvas or double-click channel tab resets channel | Always |
| `Sharpen` subheading + sliders `Sharpening`, `Radius`, `Detail`, `Masking` | Detail section | Sharpening controls | Always |
| `Noise Reduction` subheading + sliders `Noise Reduction`, `Detail`, `Contrast`, `Color Noise Reduction`, `Detail`, `Smoothness` | Detail section | Noise reduction controls | Always |
| `Treatment` + toggle `Color (V)` / `Black & White (V)` (`grade-bw-toggle`) | B&W section | Toggles B&W treatment | Always |
| `B&W Mixer` subheading + sliders `Red`, `Orange`, `Yellow`, `Green`, `Aqua`, `Blue`, `Purple`, `Magenta` + note `Vibrance and Saturation can change the strength of the B&W mix (see Color).` | B&W section | B&W mix per band | Always |
| `HISTOGRAM` canvas | Above Edit panel | RGB histogram of the preview; drawn when histogram is on | Shown when `Histogram: On` |

### 6.6 Copy/Paste Settings group popup

Centred modal-like panel over the viewer (dim overlay), opened by `Copy...` / `Paste...` or Ctrl/Cmd+Shift+C / V.

| Control label | Where | What it does | Enabled |
| --- | --- | --- | --- |
| `Copy Settings` or `Paste Settings` title + description | Popup top | `Choose the groups to copy to the clipboard.` or `Paste only the chosen groups from the copied settings.` | Static |
| `[x] Light`, `[x] Color`, `[x] Effects`, `[x] Tone Curve`, `[x] Detail`, `[x] B&W` | Popup list | Toggle each group in/out of selection | Always |
| `Cancel` | Popup footer | Closes popup | Always |
| `Copy` or `Paste` | Popup footer | Confirms group copy/paste and closes | Always |

### 6.7 Bottom control bar (transport, timeline, in/out, timecode)

| Control label | Where | What it does | Enabled |
| --- | --- | --- | --- |
| `Play` / `Pause` (`grade-tl-play`) | Bottom bar, left transport | Toggle playback | Always |
| `J` | Left transport | Reverse shuttle (cycles 1×/2×/4× while playing; from stop starts reverse via shuttle) | Always |
| `K` | Left transport | Stop playback | Always |
| `L` | Left transport | Forward shuttle (cycles 1×/2×/4×) | Always |
| `Prev` / `Next` | Left transport | Step one frame | Always |
| `Set In` / `In: set` | Left transport | Sets In marker at current frame (label changes when set) | Always |
| `Set Out` / `Out: set` | Left transport | Sets Out marker at current frame | Always |
| `-` / `+` (`grade-tl-zoom-out` / `grade-tl-zoom-in`) | Timeline row, left | Filmstrip zoom ×1.5 down (min 1) / up (max 8) | Always |
| `Timeline: Graded` / `Timeline: Original` | Timeline row | Toggle filmstrip thumbnails between graded and original | Always |
| `Cache graded preview` / `Caching N/M` / `Cached N frames (x MB)` | Timeline row | Builds/clears RAM cache (192 MiB budget); clears on any edit/device change | Always |
| Playback telemetry text | Timeline row, e.g. `Playback 24 fps at 1x · dropped 0`, or `Caching N%` | Read-only | Visible when playing or caching |
| Filmstrip canvas (`grade-timeline`) | Middle, 86 px high | Click/drag to scrub; draws thumbnails, frame numbers, playhead, green `IN` line, orange `OUT` line | Interactive always |
| Timecode readout (`grade-timecode`) | Right, top | `HH:MM:SS:FF` at 24 fps | Static |
| Frame readout `Frame N / M` | Right, middle | Current frame index and total | Static |
| Speed readout `24 fps · Nx` | Right, bottom | Frame rate and shuttle/play speed | Static |

### 6.8 Sequence Player fallback screen (rare)

Only opens when the grader cannot decode a folder (e.g. DPX) or via legacy state paths. Full-area screen, no nav rail, no dock.

```
TOP HEADER:  SEQUENCE PLAYER  [Fra: 1 / 8 (8)]      [|◀] [▶ Play / || Pause] [▶|]  |  [Shuttle: 1x]      [Scale: Fit (F)] [HUD: ON (S)] [Choose Folder…] [Back to Queue]
STATUS ROW:  Folder: <dir> · Pattern: shot_####.png · 24 fps                                              Missing frames: N
VIEWPORT:    [image]  "Frame 1 · 160×90 RGBA" / "Waiting for decoded frame…" / "No frame decoded yet"
             (top-left overlay when HUD on) PERFORMANCE HUD  "24.0 / 24.0 FPS"
                            Dropped Frames: 0 (0.0%)
                            RAM Cache: 0.4 / 6349 MB (8 frames)
                            Decode / Scrub: 9.67 ms / 16.56 ms
                            Proxy Status: Inactive (Direct RGBA) / Active (H.264 GOP 1)
BOTTOM:      [cache bar green + playhead]   Start: 1      Current: 1 (0.0%)      End: 8
```

| Control | Where | What it does |
| --- | --- | --- |
| `|◀`, `▶ Play` / `|| Pause`, `▶|` | Header centre | Previous frame, play/pause, next frame |
| `Shuttle: Nx` | Header centre | Read-only shuttle state |
| `Scale: Fit (F)` / `Scale: 100% (1)` | Header right | Toggle fit / 100% |
| `HUD: ON (S)` / `HUD: OFF (S)` | Header right | Toggle performance HUD |
| `Choose Folder…` | Header right | Native folder picker (normally reopens merged Sequence Viewer) |
| `Back to Queue` | Header right | Close fallback player |
| Timeline bar | Bottom | Read-only cache/progress bar with start/current/end |

---

## 7. Export modal (from Sequence Viewer)

Dim overlay modal over Sequence Viewer, 640 px wide, body scrolls, max height 560 px. Title switches with output mode.

### 7.1 Wireframe

```
┌ Export from Sequence Viewer (or: Export video from Sequence Viewer)          [Close (Esc)] ┐
│ Grade every frame of this sequence at full resolution and write a new image sequence.     │
│ Source frames are never modified, and the output folder may not be inside the source folder.│
│ Source: <folder path>                                                                      │
│ Output                                                                                    │
│ [● Graded images] [Video only (ffmpeg)]                                                   │
│ Output folder (default: sibling <source>_graded)                                          │
│ [Choose folder…]  <path>                                                                  │
│ ── when Graded images ──                                                                  │
│ Format                                                                                    │
│ [● PNG 8-bit] [PNG 16-bit] [JPEG] [TIFF 8-bit] [TIFF 16-bit] [EXR (linear float)]         │
│ Render device                                                                             │
│ [● AUTO] [GPU] [CPU]                                                                      │
│ ── video section (always for Video only; optional for Graded images) ──                   │
│ [☐ Also make a video file]        (or heading: Video format (ffmpeg converts the source frames))│
│ [MP4 · H.264] [MP4 · H.265 (HEVC)] [ProRes 422 HQ (.mov)] [WebM · VP9] [Proxy · 1280 px H.264 intra-only]│
│ FPS [24]        Video quality (CRF, lower is better) [18]                                 │
│ ┌ ffmpeg panel (only if video is requested and ffmpeg is missing) ─────────────────────┐ │
│ │ ffmpeg was not found. Render Night can download it for the video step.                │ │
│ │ [Download ffmpeg automatically]  (or [Retry download] after failure, with message)    │ │
│ └──────────────────────────────────────────────────────────────────────────────────────┘ │
│ (<error message in red if any>)                                                            │
│ ┌ progress box when a grade job is active: "Grading <name> · 42% · frame 12" ─────────┐ │
│ [Add to Queue] [Add & Start] [Close]                                                      │
└────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 7.2 Controls table

| Control label | Where | What it does | Enabled / disabled |
| --- | --- | --- | --- |
| `Close (Esc)` | Modal header, right | Closes modal | Always |
| Intro + `Source: <path>` | Body top | Static text | Static |
| `● Graded images` / `Graded images` | Output row | Selects graded-image export (adds optional video). Clears previous error | Always |
| `● Video only (ffmpeg)` / `Video only (ffmpeg)` | Output row | Selects video-only: runs ffmpeg on **source** frames (not graded frames) | Always |
| `Output folder (default: sibling <source>_graded)` | Output section | Label; default is `<source>_graded` sibling set on open | Static |
| `Choose folder…` | Output section | Native folder picker; selecting sets output, clears error; if no native backend, toast gives install hint | Always |
| Output path text | Next to button | `No output folder selected` or chosen path | Static |
| `Format` + `● PNG 8-bit`, `PNG 16-bit`, `JPEG`, `TIFF 8-bit`, `TIFF 16-bit`, `EXR (linear float)` | Only in Graded images mode | Selects output format; dot marks selection; default PNG 8-bit | Hidden in Video only |
| `Render device` + `● AUTO`, `GPU`, `CPU` | Only in Graded images mode | Selects export device; default auto | Hidden in Video only |
| `☐ Also make a video file` / `☑ Also make a video file` | Video section, Graded images mode only | Includes a video step on the graded output | Hidden in Video only |
| `Video format (ffmpeg converts the source frames)` | Video section heading in Video only mode | Reminder that video-only uses source frames | Shown in Video only |
| `● MP4 · H.264`, `MP4 · H.265 (HEVC)`, `ProRes 422 HQ (.mov)`, `WebM · VP9`, `Proxy · 1280 px H.264 intra-only` | Video section | Selects video preset. Clicking any preset also turns `Also make a video file` on in Graded images mode | Always visible; selected only when video is enabled |
| `FPS` number field | Video section | Output video frame rate; rejects non-positive/non-finite values | Always visible |
| `Video quality (CRF, lower is better)` number field | Video section | CRF, clamped to max 51 | Always visible |
| ffmpeg warning panel | Video section when video requested and ffmpeg missing | Text depends on setup status: `ffmpeg was not found. Render Night can download it for the video step.`, `Getting ffmpeg ready…`, or `ffmpeg could not be downloaded.`; shows failure message; package-manager command is not shown here (converter modal shows it) | Visible only when needed |
| `Download ffmpeg automatically` / `Retry download` | ffmpeg panel | Starts automatic pinned ffmpeg download into app data; button hidden while working | Shown when setup is idle or failed |
| Error text | Under body | Shows validation errors (e.g. `Choose an output folder.`, output-inside-source refusal, `FPS must be a positive number.`) | When error exists |
| Progress box `Grading <name> · N% · frame N` | Body, before footer | Progress of an active grade job | Visible while a grade job is active |
| `Add to Queue` | Footer | Validates output (and ffmpeg/video input when needed), adds `Grade export` job or `Convert` job when Video only, closes modal, navigates to Queue, runs preflight, toast `Added Grade export job "<name>" to queue` | Always clickable |
| `Add & Start` | Footer | Same as Add to Queue, then starts the queue | Always clickable |
| `Close` | Footer | Closes modal and clears error | Always |

---

## 8. Render Presets Manager modal

Opened from Tools → `Manage Presets`.

```
┌ Render Presets Manager                                       [Close (Esc)] ┐
│ [Export JSON] [Import JSON]                                               │
│ (empty) No presets saved yet. Save overrides from any job editor drawer.  │
│  OR scrollable rows:  <name>                                              │
│                       N overrides · <engine or Cycles>         [Delete]   │
└───────────────────────────────────────────────────────────────────────────┘
```

| Control label | Where | What it does | Enabled / disabled |
| --- | --- | --- | --- |
| `Close (Esc)` | Header right | Closes modal (Esc also closes) | Always |
| `Export JSON` | Header row, left | **No click handler — hook only, does nothing** (state function `export_presets_json` exists but is not connected) | Looks enabled, inert |
| `Import JSON` | Header row | **No click handler — hook only, does nothing** (state function `import_presets_json` exists but is not connected) | Looks enabled, inert |
| `Delete` | Each preset row, right | **No click handler — hook only, does nothing** | Looks enabled, inert |
| Preset row | List | Shows name, `N overrides · <engine>` | Static |

---

## 9. History screen

### 9.1 Wireframe

```
History
[Search history by file, project, or scene...]  [All Statuses ▼]          [N/M runs] [Clear History]
┌ entry ──────────────────────────────────────────────────────────────────────────────────────────┐
│ [COMPLETED] filename.blend   Scene: Scene                                    [+ Re-add to Queue] │
│ 250 frames in 04m 48s  1.15 s/f  CYCLES · GPU · OptiX  Output: //render/shot_####.png   [Reveal] [Open Folder] [View Sequence] │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
(empty state)  (icon)  Render History
               No render history recorded yet. Completed render jobs will appear here automatically.
               (or) No history entries match your current search and filter criteria.
```

### 9.2 Controls table

| Control label | Where | What it does | Enabled / disabled |
| --- | --- | --- | --- |
| Search field, placeholder `Search history by file, project, or scene...` | Page top, left | **Not wired: no change handler; `history_search` never updates, so typing does not filter** | Looks enabled, inert |
| Status dropdown: `All Statuses`, `Completed`, `Completed with Warnings`, `Failed`, `Canceled` | Page top, next to search | **Not wired: no change handler; `history_filter` never changes** | Looks enabled, inert |
| `N/M runs` chip | Page top, right | Filtered count / total count | Static |
| `Clear History` | Page top, right | Clears history entries (and persists) | Always |
| Status chip | Each row | One of `COMPLETED`, `WARNINGS`, `FAILED`, `CANCELED` | Static |
| Filename + `Scene: <name>` | Row, line 1 | Read-only | Static |
| Metadata line: `N frames in XXm XXs`, `X.XX s/f`, `ENGINE · DEVICE`, `Output: <path>` | Row, line 2 | Read-only | Static |
| `+ Re-add to Queue` | Row, right | Adds job again; for convert entries opens the converter modal instead | Always |
| `Reveal` | Row, right | Reveals the `.blend` file in the native file manager | Always |
| `Open Folder` | Row, right | Reveals the output folder in the native file manager | Always |
| `View Sequence` / `View Render` | Row, right | `View Sequence` for Blender jobs; `View Render` for convert entries (`engine` starts with `convert:`). Opens Sequence Viewer on frames or video | Always |
| `Render History` empty block | Page centre | Shown when the filtered list is empty; message differs for zero history vs no matches | Static |

---

## 10. Settings screen

### 10.1 Wireframe

```
Application & Render Settings
Configure Blender installations, rendering defaults, sound alerts, and safety policies.

┌ Blender Installations                                              [+ Locate Executable (rfd)] ┐
│ "No Blender installations automatically detected on this system."                             │
│  or rows: [v4.2] /path/to/blender                                  Source: DetectedPath        │
└───────────────────────────────────────────────────────────────────────────────────────────────┘
┌ Rendering Defaults ───────────────────────────────────────────────────────────────────────────┐
│ Default Samples (Cycles) [128]            Default Resolution % [slider 25..200 = 100]         │
│ Compute Device Preference [GPU · OptiX (NVIDIA RTX) ▼]   Crash Retry Policy [Retry frame then CPU fallback (Recommended) ▼] │
└───────────────────────────────────────────────────────────────────────────────────────────────┘
┌ Performance & Memory ─────────────────────────────────────────────────────────────────────────┐
│ Background Worker Threads [slider 1..16 = 4]      RAM Frame Cache Budget (GB) [slider 1..32 = 4] │
└───────────────────────────────────────────────────────────────────────────────────────────────┘
┌ Sound & Completion Alert ─────────────────────────────────────────────────────────────────────┐
│ "to-DUNG" Completion Volume (%) [slider 0..100 = 80]   [ ] Mute Audio Alerts   [▶ Test Sound] │
└───────────────────────────────────────────────────────────────────────────────────────────────┘
┌ Power & Post-Queue Safety ────────────────────────────────────────────────────────────────────┐
│ Default Action When Queue Finishes [Do nothing ▼]   Cancel Countdown Duration (Seconds) [60]  │
│ Safety Notice: To prevent data loss, post-queue actions are strictly disarmed upon session    │
│ restore, crash recovery, or user keystroke/mouse input.                                       │
└───────────────────────────────────────────────────────────────────────────────────────────────┘
┌ Pre-Flight Safety Layer ──────────────────────────────────────────────────────────────────────┐
│ Pre-Flight Mode [Never block / Force-continue (Default) ▼]   Ignored Warning Codes            │
│                                                                "N ignored code(s)" [Clear Ignored] │
└───────────────────────────────────────────────────────────────────────────────────────────────┘
┌ About Render Night ───────────────────────────────────────────────────────────────────────────┐
│ Version: 0.1.0          Build Date: <build time>                                             │
│ License: GPL-3.0-or-later    Blender Compatibility: Blender 3.6 LTS, 4.2 LTS, 5.x            │
│ [System Diagnostics]                                                                          │
└───────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 10.2 Controls table

**Important wiring fact (checked in `settings_view.rs`):** only `▶ Test Sound` and `System Diagnostics` have click handlers. Every other field, slider, checkbox and dropdown on this page has **no change handler** and does not update `AppState`. They are display-only hooks in this build. This is stated again under known limits.

| Control label | Where | What it does | Enabled / disabled |
| --- | --- | --- | --- |
| `Application & Render Settings` + subtitle | Page top | Static | Static |
| `Blender Installations` | Card 1 heading | Heading | Static |
| `+ Locate Executable (rfd)` | Card 1, top-right | **No click handler** (despite state having `prompt_locate_blender`); label leaks internal toolkit name `rfd` | Inert |
| Blender rows: version chip `vX.Y`, path, source | Card 1 | Lists discovered installs | Static |
| `Default Samples (Cycles)` number field | Card 2 | **Not wired** (shows `128`) | Inert |
| `Default Resolution %` slider 25–200 | Card 2 | **Not wired** (shows `100`) | Inert |
| `Compute Device Preference` dropdown: `GPU · OptiX (NVIDIA RTX)`, `GPU · CUDA (NVIDIA)`, `GPU · HIP (AMD)`, `CPU Only` | Card 2 | **Not wired** (always shows OptiX selected) | Inert |
| `Crash Retry Policy` dropdown: `Retry frame then CPU fallback (Recommended)`, `Retry once on same device`, `Never retry / Fail immediately` | Card 2 | **Not wired** | Inert |
| `Performance & Memory` card | Card 3 | Heading | Static |
| `Background Worker Threads` slider 1–16 | Card 3 | **Not wired** (shows 4) | Inert |
| `RAM Frame Cache Budget (GB)` slider 1–32 | Card 3 | **Not wired** (shows 4) | Inert |
| `Sound & Completion Alert` card | Card 4 | Heading | Static |
| `"to-DUNG" Completion Volume (%)` slider 0–100 | Card 4 | **Not wired** (shows 80); `▶ Test Sound` uses the stored value | Inert |
| `Mute Audio Alerts` checkbox | Card 4 | **Not wired** (shows stored bool) | Inert |
| `▶ Test Sound` (`btn-test-sound`) | Card 4, right | Plays the completion chime at current volume (silent if muted) | Always |
| `Power & Post-Queue Safety` card | Card 5 | Heading | Static |
| `Default Action When Queue Finishes` dropdown: `Do nothing`, `Sleep`, `Hibernate`, `Shutdown`, `Restart` | Card 5 | **Not wired** (does not sync to `when_finished`; note it also omits `Close App` which the toolbar has) | Inert |
| `Cancel Countdown Duration (Seconds)` number field | Card 5 | **Not wired** (shows 60) | Inert |
| `Safety Notice:` text | Card 5 | Static safety statement | Static |
| `Pre-Flight Safety Layer` card | Card 6 | Heading | Static |
| `Pre-Flight Mode` dropdown: `Never block / Force-continue (Default)`, `Ask with 30s countdown`, `Strict (Require explicit confirmation)` | Card 6 | **Not wired** | Inert |
| `Ignored Warning Codes` + `N ignored code(s)` | Card 6 | Static count | Static |
| `Clear Ignored` | Card 6 | **No click handler** | Inert |
| `About Render Night` card | Card 7 | Heading | Static |
| `Version`, `Build Date`, `License`, `Blender Compatibility` rows | Card 7 | Read-only values including `GPL-3.0-or-later` and `Blender 3.6 LTS, 4.2 LTS, 5.x` | Static |
| `System Diagnostics` (`btn-open-diagnostics`) | Card 7 | Opens System Diagnostics modal with a fresh self-check report | Always |

---

## 11. Dialogs and overlays

Every modal shares a dim full-window overlay (`layer-modal`), centred card, `max-height: calc(100vh - 48px)`, close buttons where noted. Esc closes the active modal (after the context menu and before toasts/editor/selection), except the shutdown countdown where **any key cancels the countdown**.

### 11.1 Keyboard Shortcuts modal

Opens from `⋮` in the top bar or `?`.

| Control | Where | What it does |
| --- | --- | --- |
| `Keyboard Shortcuts` title | Header left | Title |
| `Close (Esc)` | Header right | Closes modal |
| Shortcut list (scrollable rows) | Body | Rows show key chip + description (full list in section 13) |

### 11.2 Pre-Flight Warnings modal (per job)

Opens from a row's `! N warnings` chip.

| Control label | Where | What it does |
| --- | --- | --- |
| `Pre-Flight Warnings: <job name>` + `×` (tooltip `Close`) | Header | Title and close |
| Never-Block policy subtitle | Below header | `Render Night follows Never-Block policy: warnings do not prevent rendering unless strictly fatal. You can resolve or ignore warnings below.` |
| Warning rows `[CODE] message`, optional details, `Fix: <label>`, `Ignore this`, `Ignore all [CODE]` | Body | Apply quick fix or ignore one issue / a whole code |
| `Ignore all warnings for this file` | Footer left | Ignores all warnings for the job |
| `Close` | Footer right | Closes modal |
| `Start Render` | Footer right | Closes modal and starts the queue |
| `No active warnings for this job.` | Empty body | Shown when none |

### 11.3 Basic Mode details modal

Opens from row chip `⚡ Basic mode`.

| Control | Where | What it does |
| --- | --- | --- |
| `Basic Mode - <job name>` with `⚡` icon | Header | Title |
| Explanation text, `Failure: <reason>`, `Log file: <path>` | Body | Shows why inspect failed and where the log is |
| `Copy details` | Footer | Adds toast `Copied details: <reason>` (shows the reason text again) |
| `Close` | Footer | Closes modal |

### 11.4 Incompatible Overrides Skipped modal

Opens after paste when some override keys do not fit the target engine.

| Control | Where | What it does |
| --- | --- | --- |
| `Incompatible Overrides Skipped` | Header | Title with `!` icon |
| Count sentence + list of rows (rna path + reason) | Body, scrollable 200 px | Lists skipped overrides |
| `Dismiss` (`btn-dismiss-skip-report`) | Footer right | Closes modal |

### 11.5 Resume After Crash modal

Shown on startup when an unclean shutdown lock from an interrupted render exists.

| Control | Where | What it does |
| --- | --- | --- |
| `Unclean Shutdown Detected` | Header | Title |
| Job name, last frame, resume prompt, safety rule text | Body | Explains restore |
| `Discard & Start Fresh` | Footer | Dismisses modal (queue starts fresh) |
| `▶ Resume from Frame N` | Footer | Restores queue and resumes from last frame + 1; post actions stay disarmed |

### 11.6 Shutdown Countdown modal

Shown when a post-queue power action runs after the queue finishes.

| Control | Where | What it does |
| --- | --- | --- |
| `System <Action> Scheduled` | Header | Title |
| Big countdown `Ns` / `remaining` | Centre | Counts down |
| Explanation text | Centre | `All queue render tasks have completed successfully. Your computer will <action> in N seconds.` |
| `CANCEL <ACTION> (OR PRESS ANY KEY)` | Centre button | Cancels the power action and closes modal |
| Hint `Any keystroke or mouse movement immediately aborts this action.` | Bottom | Static; any key also cancels |

### 11.7 Confirm Quit modal

Shown when closing the window while a render is active.

| Control | Where | What it does |
| --- | --- | --- |
| `Quit Render Night?` + explanation | Body | Explains stop, save queue, disarm post actions |
| `Keep Rendering (Cancel)` | Footer | Cancels quit |
| `Stop & Quit` | Footer | Stops queue and exits process |

### 11.8 System Diagnostics modal

| Control | Where | What it does |
| --- | --- | --- |
| `System Diagnostics & Readiness Report` + subtitle; `✕` (tooltip `Close`) | Header | Title and close |
| Scrolling report text | Body | Self-check for Blender, scripts, pickers, audio, GPU, storage |
| `Copy Report` / `✓ Copied to Clipboard` | Footer left | Copies report to clipboard; label changes after copying |
| `Close (Esc)` | Footer right | Closes modal |

### 11.9 Format & Proxy Converter modal (legacy reachable path)

The Tools card entry point is gone (`tools/` has no converter card). This modal still opens when you press `+ Re-add to Queue` on a **convert** History row (entry engine starts with `convert:`). Its old card/screenshot entry points are gone, but the modal itself is wired and real.

| Control label | Where | What it does | Enabled / disabled |
| --- | --- | --- | --- |
| `Format & Proxy Converter` + `Close (Esc)` | Header | Title/close | Always |
| Intro text | Body | Explains ffmpeg conversion job | Static |
| ffmpeg panel when missing: title, progress bar/label, `Download ffmpeg automatically` / `Retry download`, note `No admin rights needed. It goes into Render Night's own data folder.`, line `Install it with: <distro command> (only needed as a last resort)` | Body top | Auto-download pinned ffmpeg; last-resort package command | Download button hidden while working |
| `Input image sequence folder` heading, `Choose folder…` (`btn-conv-input-folder`), text `<dir> · <pattern> · N frame(s) starting at <n>` or `no numbered image sequence found` / `No input folder selected` | Body | Picks source sequence | Always |
| `Output folder` heading, `Choose folder…` (`btn-conv-output-folder`), preview `<dir>/<stem>.<ext>` | Body | Picks output folder | Always |
| `Format preset` dropdown (`dd-conv-preset`) with supported presets only, or text `No supported encoder found in ffmpeg` / `ffmpeg not installed` | Body | Chooses MP4 H.264/H.265, ProRes, WebM, Proxy | Dropdown only when presets available |
| `FPS` field, `Quality (CRF, lower is better)` field | Body | Video settings | Always |
| Error box | Body | Validation/runtime error | When present |
| Active job box: `Converting <name> · N% · ETA mm:ss`, progress bar, `Cancel` | Body | Live convert job progress; cancel stops ffmpeg | While a convert job is active |
| `Add to Queue` / `Add & Start` | Footer | Add convert job / add and start | **Shown only when ffmpeg is available** |

### 11.10 Toasts, tooltips, resize hint

- **Toasts:** bottom-centre above the monitor dock (never over the dock; may cover lower queue rows). Colours: blue info, orange warning, red error. Info auto-dismiss ~4 s, warning ~8 s, error stays until closed. At most 3 shown; older collapse to `N older notification(s) — click to clear`. Click toast, click `×`, press Esc (top toast), or let it expire.
- **Tooltips:** custom overlay, 450 ms hover delay, only on icon-only buttons and grade sliders. Known targets: `⋮` (`Keyboard shortcuts (?)`), row select tick (`Select job`), row remove `×` (`Remove job`), modal close `×` (`Close`), and grade slider labels (`<label>: min to max, default N (double-click resets, Shift-drag is fine)`). Clears on click, leave, focus loss, key, 5 s timeout.
- **Resize hint:** full-window card `Window is too small` when viewport is below 1000 × 640.

---

## 12. Main flows (buttons pressed, step by step)

### 12.1 Add a job

1. Click `+ Add .blend` in the top bar, or `Choose .blend files…` in the empty Queue box, or press Ctrl/Cmd+O.
2. The OS native file picker opens (desktop portal / zenity / kdialog; no in-app browser). Cancel shows toast `No .blend files selected.`
3. Each chosen file becomes a job row with status `⟳ Inspecting` while the headless inspect runs, then `Queued`. Inspection supplies scene, camera, engine, device, resolution, format and RNA fields. If inspect fails, the job switches to Basic mode with `⚡ Basic mode` chip and file-default rendering.
4. Toast: `Added N .blend file(s) to queue`. Default range is 1..250, engine `CYCLES`, device from Settings preference.

### 12.2 Edit a job

1. Click `Edit` on the row (or right-click → `Edit Job Settings`).
2. Job Settings drawer opens on the right with pre-filled fields. Change engine/device/resolution/range/samples/output; each changed field gets `modified` and a `Reset` button.
3. `Choose folder…` sets the output folder via native dialog and updates the preview path.
4. `Close` or Esc closes the drawer. Right-click → `Copy Overrides` on one job, `Paste Overrides` on another transfers keys; incompatible keys open the skipped report.

### 12.3 Start a render and watch the queue

1. Select a job with the row tick box if you want bulk actions: bulk bar appears (`Set Cycles`, `Set EEVEE`, `Samples: 256`, `Res: 100%`, `Reset Overrides`, `Remove Selected`, `Deselect`).
2. Press `▶ Start Queue` (or Ctrl/Cmd+Enter). If no runnable Blender is found for Blender jobs, an error toast appears: `No Blender found. Install Blender or pick its executable in Settings, then start the queue.`
3. If preflight found warnings/errors, the banner appears above the list (`Render Anyway`, `Dismiss`, per-warning `Fix: …` / `Ignore`). In Never-Block mode the queue proceeds; `Render Anyway` clears blocking issues; `Dismiss` hides the banner.
4. Top bar button becomes `|| Pause` and `Stop` appears. Row status becomes `Rendering` (or `Converting` / `Grading`), with the green progress bar.
5. Bottom slim bar shows active job name, `Frame x/y`, `Sample a/b`, `ETA: mm:ss`. Click `▲ Expand Monitor Dock` to see Preview (last finished frame + Render Metrics), Frame Times sparkline, and Console & Log.
6. Pause with `|| Pause` (button becomes `▶ Resume`); resume with `▶ Resume`; stop with `Stop` (button shows `Stopping…` until idle).
7. Pick a post action in `When finished:` if wanted. On queue completion, a countdown modal appears (`System <Action> Scheduled`, `CANCEL <ACTION> (OR PRESS ANY KEY)`); any key cancels.

### 12.4 A render finishes → `View Sequence` / `View Render`

1. Row becomes `Completed`; the toast `Finished: <name>` appears with actions `Open Folder`, `View Sequence`, and (if a video exists) `View Render`.
2. Row buttons on `Completed` jobs: `Folder`, `View Sequence`, and `View Render` when a video file exists.
3. `View Sequence`: if the job's frames folder has a detectable image sequence, it opens in Sequence Viewer. If not, and a video exists, the video opens.
4. `View Render`: opens the job's video file. When ffmpeg is available, the video is first extracted to PNG frames under `<app data>/viewer/<stem>-<stamp>/` and then opened in Sequence Viewer; when ffmpeg is missing, a toast says ffmpeg is not installed and that the app can download it.
5. On completion the Preview dock also shows the last finished frame (or a video thumbnail after extraction); clicking the image opens the viewer at that frame.

### 12.5 Sequence Viewer opens and you pick a preset and grade

1. Entry points: Tools → `Open Sequence…`; finished row `View Sequence`; History `View Sequence`/`View Render`; Preview dock `Choose Frames Folder…` / `View Frames`; toast `View Sequence`/`View Render`; Tools `Last finished render` → `View Sequence`; `render-night view <path>` or a positional GUI path.
2. Sequence Viewer fills the area under the global toolbar (nav rail gone, dock hidden). Top bar shows `Back`, `Open Sequence…`, folder title, frame count and gaps, preview device, `Auto/GPU/CPU`.
3. The left column lists presets grouped (Favourites, User Presets, built-in groups). Click a preset name (e.g. `Warm Glow`) to apply it; `*`/`-` favourites it; `Save`/`Import`/`Export` manage user presets.
4. Adjust `Amount` (0–200), open sections on the right (`Light`, `Color`, `Effects`, `Tone Curve`, `Detail`, `B&W`), drag sliders or type values, pick `Profile`, set white balance or use `Picker (W)`, drag colour wheels, edit curves.
5. Compare with `Original`, `Side by Side`, `Split`, `Clipping`, `Histogram`; zoom with `Fit` / `100%` / wheel; double-click resets view.
6. Use `Undo`/`Redo`, `Reset All`, `Copy...`/`Paste...`, `A`/`B` slots, `+ Version` and version buttons. `Auto` computes auto light/colour; `B&W` toggles treatment.
7. Use the bottom control bar to `Play`/`Pause`, shuttle `J`/`K`/`L`, step `Prev`/`Next`, set or clear In/Out (buttons or `I`/`O`/`X`), scrub the filmstrip, zoom the filmstrip with `-`/`+`, toggle `Timeline: Graded` / `Timeline: Original`, and press `Cache graded preview`.
8. `Back` (or Esc) closes the viewer and returns to the previous page.

### 12.6 Export graded images or a video (and ffmpeg download)

1. In Sequence Viewer click `Export…`.
2. Modal opens titled `Export from Sequence Viewer`, with output folder defaulted to a sibling `<source>_graded` and mode `● Graded images`.
3. Choose output folder with `Choose folder…` (cannot be the source folder or inside it; app shows an error and refuses).
4. Pick `Format` (PNG 8-bit default, PNG 16-bit, JPEG, TIFF 8-bit, TIFF 16-bit, EXR) and `Render device` (`AUTO`/`GPU`/`CPU`).
5. For graded frames plus video: click `☐ Also make a video file` (becomes `☑`), pick a video preset (`MP4 · H.264`, `MP4 · H.265 (HEVC)`, `ProRes 422 HQ (.mov)`, `WebM · VP9`, `Proxy · 1280 px H.264 intra-only`), set `FPS` and `Video quality (CRF, lower is better)`.
6. For video only: click `Video only (ffmpeg)`. Title becomes `Export video from Sequence Viewer`; Format/device/Also checkbox hide. Note: this mode runs ffmpeg on the **source** frames, not on graded frames. To video a grade, use Graded images + `Also make a video file`.
7. If ffmpeg is missing when a video step is requested, a warning panel appears with `Download ffmpeg automatically` (or `Retry download` after failure, with the plain failure message). Click it; status becomes `Getting ffmpeg ready…` with a progress bar. The pinned static build is downloaded with system `curl` into Render Night's own data folder, checksum-verified, and unpacked. No package manager, no sudo.
8. Click `Add to Queue` or `Add & Start`. A real queue job is created (`Grading <name>` for grade export, `Converting <name>` for video only). Progress/ETA/pause/stop/history/sound/post-action all come from the queue engine. The modal closes, the app switches to Queue, and a toast confirms the added job.
9. `Close` or `Close (Esc)` cancels without adding.

### 12.7 Open a sequence from Tools or History

- **Tools:** Nav rail `Tools` → `Sequence Viewer` card → `Open Sequence…` → native folder picker → viewer opens on the sequence. For formats the grader cannot decode (e.g. DPX), the fallback Sequence Player opens on decoded frames. For PPM and other non-previewable formats, the viewer cannot open the sequence.
- **Tools last render:** if a job already finished, `Last finished render: <dir>` row appears with `View Sequence`, which opens that folder directly.
- **History:** Nav rail `History` → row button `View Sequence` (or `View Render` for convert rows) opens frames or video in Sequence Viewer. `+ Re-add to Queue` adds it back as a job (convert rows open the Format & Proxy Converter modal instead). `Reveal` shows the `.blend`; `Open Folder` shows the output folder.

### 12.8 Change Settings

1. Nav rail `Settings`.
2. In this build only `▶ Test Sound` (plays the chime) and `System Diagnostics` (opens the self-check modal with `Copy Report` / `Close (Esc)`) actually work. The other controls (`+ Locate Executable (rfd)`, Default Samples, Default Resolution %, Compute Device Preference, Crash Retry Policy, Background Worker Threads, RAM Frame Cache Budget, completion volume, `Mute Audio Alerts`, Default Action When Queue Finishes, Cancel Countdown Duration, Pre-Flight Mode, `Clear Ignored`) render their current values but have no handlers and do not change state. Esc closes any open modal.

### 12.9 Keyboard shortcuts flow

- `?` or top-bar `⋮` opens the Keyboard Shortcuts sheet; `Close (Esc)` closes it.
- Esc closes, in order: grade group popup → context menu → active modal → top toast → Job Settings drawer → selection. While the Sequence Viewer or fallback player is open, Esc closes that viewer instead.
- Global shortcuts work outside Sequence Viewer and the fallback player; inside them, grade/player shortcuts take over.

---

## 13. Keyboard shortcuts

### 13.1 Global (main window, when no viewer is open)

| Key | Screen | Action |
| --- | --- | --- |
| `Ctrl/Cmd + O` | Main window | Add `.blend` file(s) to queue (native picker) |
| `Ctrl/Cmd + Enter` | Main window | Pause queue if Running, else start queue |
| `Ctrl/Cmd + D` | Main window | Duplicate selected job(s) |
| `Delete` / `Backspace` | Main window | Remove selected job(s) with Undo |
| `Ctrl/Cmd + C` | Main window | Copy overrides from selected job(s) |
| `Ctrl/Cmd + V` | Main window | Paste overrides to selected job(s) (with engine verification) |
| `Ctrl/Cmd + A` | Main window | Select all queued jobs |
| `Escape` | Main window | Close context menu → modal → top toast → editor → deselect |
| `?` | Main window | Toggle Keyboard Shortcuts sheet |
| Any key | Shutdown Countdown modal | Cancel the post-queue power action |

### 13.2 Sequence Viewer (merged grade screen)

| Key | Screen | Action |
| --- | --- | --- |
| `Space` | Sequence Viewer | Play / pause |
| `K` | Sequence Viewer | Stop playback |
| `L` | Sequence Viewer | Forward shuttle 1× / 2× / 4× |
| `J` while playing, or `Shift + J` from stop | Sequence Viewer | Reverse shuttle 1× / 2× / 4× |
| `J` when stopped | Sequence Viewer | Toggle clipping overlay |
| `Left` / `Right` | Sequence Viewer | Step one frame |
| `Home` / `End` | Sequence Viewer | Jump to In / Out point (or sequence ends) |
| `I` / `O` | Sequence Viewer | Set In / Set Out marker |
| `X` | Sequence Viewer | Clear In/Out markers |
| `\` | Sequence Viewer | Toggle before/after (original) |
| `Y` | Sequence Viewer | Cycle side-by-side compare |
| `Shift + Y` (or `Y`) | Sequence Viewer | Toggle split compare |
| `V` | Sequence Viewer | Toggle B&W treatment |
| `W` | Sequence Viewer | Toggle white-balance eyedropper |
| `Shift + A` | Sequence Viewer | Auto light/colour |
| `Z` | Sequence Viewer | Toggle fit |
| `Ctrl/Cmd + Z` | Sequence Viewer | Undo |
| `Ctrl/Cmd + Shift + Z` or `Ctrl/Cmd + Y` | Sequence Viewer | Redo |
| `Ctrl/Cmd + Shift + C` | Sequence Viewer | Open Copy Settings group popup |
| `Ctrl/Cmd + Shift + V` | Sequence Viewer | Open Paste Settings group popup |
| `Ctrl/Cmd + R` | Sequence Viewer | Reset all grade settings |
| `Ctrl/Cmd + 0` (or `Ctrl/Cmd + Shift + 0`) | Sequence Viewer | Fit viewer |
| `Ctrl/Cmd + Alt + 0` | Sequence Viewer | 100% viewer |
| `Escape` | Sequence Viewer | Close group popup if open, else close viewer |

### 13.3 Sequence Player fallback

| Key | Screen | Action |
| --- | --- | --- |
| `Space` | Sequence Player | Play / pause |
| `Arrow Left` / `Arrow Right` | Sequence Player | Step 1 frame (`Shift` steps 10) |
| `J` / `K` / `L` | Sequence Player | Reverse shuttle / pause / forward shuttle |
| `I` / `O` | Sequence Player | Set In / Set Out marker |
| `Alt + X` | Sequence Player | Clear markers |
| `F` | Sequence Player | Fit to window |
| `1` | Sequence Player | 100% scale |
| `S` | Sequence Player | Toggle performance HUD |
| `Escape` | Sequence Player | Back to Queue |

---

## 14. Known limits that matter to the UI

From `docs/KNOWN_LIMITATIONS.md` (curve section above the viewer merge is older and partly stale — this list keeps what is still true in the current code):

- **Drag and drop of a folder or file onto the window is not supported.** Open a sequence another way: Tools → `Open Sequence…`; a finished job row or toast `View Sequence` / `View Render`; History row; Preview dock; the desktop entry (`%F`); passing a path as a GUI argument; or `render-night view <path>`.
- **Only two Tools cards:** Sequence Viewer and Render Presets Manager. There is no separate Grade, Player or Converter card. The old interactive converter modal and old Sequence Player remain in code behind the scenes; the converter modal is still reachable from `+ Re-add to Queue` on a convert History entry.
- **Fallback player** is only for image formats the grader cannot decode (e.g. DPX). PPM and other non-previewable sequences cannot open in the viewer; use PNG/JPEG/TIFF/EXR for view, grade and video export.
- **Video files** (View Render, `render-night view <file>`) are fully extracted to PNG frames with ffmpeg under `<app data>/viewer/` before display; long videos take time and those frames stay there (no cleanup yet). Without ffmpeg, the normal missing-ffmpeg toast appears.
- **Export modal Video only** runs ffmpeg on the source frames, not graded frames. Use Graded images + `Also make a video file` for a graded video.
- **Stitch to MP4 when finished** is fixed at 24 fps, H.264, CRF 18 (no per-job override).
- **Layout / real desktop:** layout lint and screenshots use private Xvfb; the live KDE/Wayland desktop was not verified. The nightly full matrix has not run; CI runs the reduced matrix.
- **Toasts:** can still cover lower queue rows while visible; info ~4 s, warning ~8 s, error until closed.
- **Tooltips:** only on icon-only buttons and grade sliders; toolkit `<select>`/checkbox widgets have none.
- **Quick Grade limits:** static grade per sequence (no animation/dynamic masks); G5 features (masks, crop/reframe, Point Color, Calibration) not included; pointer-drag targeted mixer adjustments not available (mixer rows work); Alt+Y / Alt+Shift+Y compare not available (Original, Y, Shift+Y work); no preset rename/move/custom groups; no Auto Fix / Auto B&W button (Auto and B&W buttons exist); 8-bit output can band on strong grades (warned, not blocked); EXR/16-bit export is CPU-only; preview cache is 192 MiB and clears on any edit/device change; full-frame 4K/8K EXR scrubbing can be slow without cache; video step inside a grade job has no separate progress bar (shows as finalising).
- **This brief's code findings (hooks that do nothing today):**
  - Settings page: all controls except `▶ Test Sound` and `System Diagnostics` have no handlers.
  - History page: the search field and the status dropdown have no handlers, so filtering does not change `history_search`/`history_filter`; `Clear History` works.
  - Job Settings → `ALL SETTINGS (RNA SCHEMA-DRIVEN)`: property widgets render from inspect metadata but have no handlers and do not write overrides.
  - Render Presets Manager modal: `Export JSON`, `Import JSON`, `Delete` have no handlers; there is no `Save Preset` control in the Job Settings drawer despite the modal's empty text.
  - Top bar `! N warnings` chip is display-only; use the row's `! N warnings` chip to open warnings.
  - `Start Queue` has no click handler when the queue is empty (looks enabled).
  - Queue first-run hint still names the removed `Sequence Player` and `Converter`.
  - `Preview` dock preview fallback text still says `Click to open in Sequence Player`; it now opens the merged Sequence Viewer.
  - `Settings` `+ Locate Executable (rfd)` has no handler and exposes the toolkit name.
- **Docs/screenshot drift (read old docs with care):** `README.md` still says to open Quick Grade from `Tools → Grade a Sequence…` and mentions a `Grade` toast action; those entry points do not exist now. Old screenshots under `docs/evidence/f4-tools/` show three Tools cards, a `Convert to video` toast action and job-row buttons `Folder` / `Frames` / `Convert`; current code uses two cards and `Folder` / `View Sequence` / `View Render`. The `docs/evidence/grade-g6/screenshots/grade-edit.png` and `grade-export-modal.png` show the older titles `Edit — <dir>` and `Grade export`; current code titles them `Sequence Viewer — <dir>` and `Export from Sequence Viewer`. Current truth is in `tests/visual/baseline/` and in the code.

---

## 15. Questions for review

1. **Bottom control bar order.** Current order under the viewer: left transport `Play`, `J`, `K`, `L`, `Prev`, `Next`, `Set In`, `Set Out` (wraps onto 2–3 rows in a 216 px block), middle `-`, `+`, `Timeline: Graded`, `Cache graded preview`, then the filmstrip, right timecode + frame + fps. Should the familiar order be `Prev`, `Play`, `Next`, then `J/K/L`, `Set In/Out`? And should the filmstrip zoom `-`/`+` sit with the timecode instead of above the strip?
2. **Export modal split.** `Graded images` vs `Video only (ffmpeg)` is a big mode switch, and `Video only` ignores the grade and converts the source frames. Is that mode split clear enough with the small helper line `Video format (ffmpeg converts the source frames)`? Should "Video only" be renamed or moved under a clearer "Convert source (no grade)" label?
3. **Toggle label grammar.** Toggles alternate between action labels and states: `Fit` / `Fit: On`, `Original` / `Original: On`, `Side by Side` / `Side: On`, `Split` / `Split: On`, `Clipping` / `Clipping: On`, `Histogram` / `Histogram: On`, `B&W` / `B&W: On`, `Timeline: Graded` / `Timeline: Original`, `Play` / `Pause`. Which convention should be standard so every toggle reads the same?
4. **Inconsistent names for the same job action.** Job row uses `Folder`, toast uses `Open Folder`, History uses `Open Folder` plus a separate `Reveal` (which reveals the `.blend`, not the output). Is `Reveal` vs `Open Folder` understandable, or should they be `Reveal .blend` and `Open Output Folder`?
5. **Dead controls.** Settings fields, History search/filter, Presets Manager buttons and RNA All Settings currently render as live controls but do nothing. Should those be visually disabled or hidden until wired, or kept now with a "coming soon" affordance? Where should `Save Preset` live if the Presets Manager text says "Save overrides from any job editor drawer"?
6. **Stale first-run hint.** The Queue hint still says `Sequence Player, Converter and Presets Manager`, but Tools shows `Sequence Viewer` and `Render Presets Manager`. Should the hint be updated or removed now that the tools merged?
7. **Viewer hides the monitor dock and nav rail.** While Sequence Viewer is open, the global toolbar remains and `+ Add .blend` / `Start Queue` still work, but the dock and nav are gone; the only way back is `Back`. Is keeping the global queue toolbar active here right, or should it be reduced in viewer mode?
8. **Top-bar overflow icon.** `⋮` is a vertical-dots overflow icon whose tooltip is `Keyboard shortcuts (?)` and which opens the shortcut sheet, not a menu. Should it be a `?` button or remain overflow-styled?
9. **Edit panel density.** In the 1280×800 baseline only `Light` and `Color` are open, yet the right panel already scrolls a long way (Color Mixer has 24 sliders plus wheels and 8 grading sliders). Should `Color Mixer` and `Color Grading` be collapsible sub-sections, or should the Edit panel be wider/tabbed?
10. **Redundant / ambiguous controls.** `Amount` appears twice (Presets column and Edit panel), `Auto` appears twice (top bar grade-auto and White Balance `Auto` option), and `Play`/`Pause` exists in the bottom bar while `J/K/L` are also buttons. Is that duplication helpful or confusing, and should any be removed?
