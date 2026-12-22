# Render Night: Quick Grade prompt pack (LightCraft-based)

Replaces the earlier G0 to G5 Quick Grade prompts. Paste one phase at a time into the agent. Run `/clear` between phases; `CLAUDE.md` carries the rules.

## What changed from the first version

- **No re-inventing the grading maths.** Reuse LightCraft's engine crates (develop settings, pipeline, colour science, wgpu GPU path with CPU fallback) and generate our BUI edit panel from LightCraft's own control list, so ranges, defaults, grouping, shortcuts and behaviour come from the source, not from guesses.
- **License is fine.** LightCraft is `MIT OR Apache-2.0`; both are compatible with our GPL-3.0-or-later. We must keep their license files and notices and attribute them. Their ArtCraft name, wordmark and logos are trademarks: never copy those.
- **GPU is in:** their pipeline runs as wgpu compute (Vulkan on Linux) with a CPU fallback. The agent benchmarks both on this machine and picks automatically.
- **Whole timeline viewable**, graded (laggy is acceptable, but measured and reported).
- **Video export is optional.** The default output is an image sequence; an "also make a video" option runs ffmpeg afterwards.
- **A photo editor is not a video grader.** Two risks are handled explicitly: (1) per-image analysis (auto white balance, dehaze airlight estimate, auto tone, content-based masks) makes grades flicker from frame to frame; (2) film grain must change per frame. Both are tested.

## What "all features" means here

LightCraft is a photo library and raw developer. Only the **Edit panel** applies to rendered frames. Everything else is out of scope: library/catalog, RAW decoding, faces, maps, print, slideshow, photo merge, spot healing, lens-profile optics, the MCP server, and the optional AI masks (SAM 3, a separately installed model with its own terms). Phase G0 produces a port matrix that classifies every single Edit control as PORT, PORT-LATER or N/A with a reason, so nothing is silently dropped.

**Not verified by me (GitHub blocked automated browsing of the repo tree):** exact crate names and whether they build standalone, whether upstream opens EXR, whether it has `.cube` LUT support, and how it treats scene-linear float input. Phase G0 must verify each of these with evidence.

---

## Shared rules (G0 writes these into CLAUDE.md under "Grade rules")

```text
- Same GIT RULES as the project (author BheeshamKS, commit per item, push, watch CI before the next push). Do NOT merge any PR. Before opening a PR print its base and head; branch from the tip of the branch holding the latest work.
- Evidence rule: nothing is done without proof (a screenshot you LOOKED at, a passing test, or a log excerpt linked by a relative path). Otherwise UNVERIFIED.
- Time-box: if a step runs past ~20 minutes, stop and report where it stands. After each step print a 3-line status.
- Use graphify first (query the graph) to find existing code before writing anything: sequence player, queue engine, history, native pickers, popup layer, e2e harness.
- Native file/folder pickers only. NO file browser of our own.
- Never modify source frames. Output always goes to a new folder; refuse to write into the source folder.
- Disk budget (it was a real problem): build only the crates we need, line-tables-only debug info, no full-workspace builds of LightCraft, run tools/disk-guard.sh before/after long builds, keep any upstream checkout OUTSIDE the repo and its target dir separate.
- Arch/CachyOS: the packaging build must keep `!lto` and must not use -flto for C parts; check that dependency builds (wgpu stack, LightCraft crates) work under makepkg with the PKGBUILD's flags. Upstream reports rustc SIGILL with ThinLTO + target-cpu=native on Arch: avoid both for our build, and build with limited jobs if RAM is tight.
- Licensing: keep upstream LICENSE-MIT / LICENSE-APACHE / NOTICE, add THIRD_PARTY_LICENSES entries and per-file headers on copied code, record the pinned upstream commit SHA, add cargo-deny to CI. Never copy ArtCraft/LightCraft logos or wordmarks.
- UI quality gates from earlier phases still apply: every popup/menu checked with real clicks at 1100x700, 1280x800, 1920x1080; stable test ids; visual-regression baselines; automation e2e via real OS input.
- Never-block philosophy: warnings, not hard blocks, except impossible conditions.
```

---

## Phase G0: Recon, licensing, vendoring decision, port matrix

```text
PHASE G0: LIGHTCRAFT RECON AND PORT MATRIX

Read CLAUDE.md, docs/ and the shared rules in quick-grade-prompts.md (write them into CLAUDE.md under "Grade rules"). Goal of Quick Grade: a simple Lightroom/Lumetri-style color editor for finished image sequences inside Render Night, built by REUSING https://github.com/storytold/lightcraft (pure Rust, MIT OR Apache-2.0) instead of rebuilding its maths.

STEP 1: CLONE AND READ (outside our repo, e.g. ~/src/lightcraft, pinned to a commit SHA you record)
- Read README.md, AGENTS.md, CLAUDE.md, ROADMAP.md, docs/parity-checklist.md, docs/control-protocol.md, docs/gaps.md, NOTICE, assets/ATTRIBUTION.md.
- List every crate with `cargo metadata`; draw the dependency layering (geom, color, raster, tiff, raw, codecs, meta, develop, pipeline, catalog, engine, ui-egui, mcp). Identify the MINIMAL set we need (expected: color, raster, codecs, develop, pipeline, maybe geom/meta) and prove with `cargo tree` that none of them pulls in engine, catalog or ui-egui. Report MSRV (their workspace says Rust 1.95+) versus BUI's (1.88+) and our CI toolchain; propose the toolchain bump if needed.
- Check heavy transitive dependencies (wgpu etc.), compile time and target-dir size for ONLY those crates; report numbers.

STEP 2: INTEGRATION STRATEGY (docs/adr/grade-lightcraft.md, decide with evidence)
- Option A: pinned git dependency on the needed crates. Option B: vendored copy under third_party/lightcraft/ (git subtree) with a patch log. makepkg and other packaging builds run in clean chroots, so confirm the chosen option works offline via `cargo vendor` or prepare()-time fetch. Pick one, justify it, and list the patches we expect.
- License work: THIRD_PARTY_LICENSES, notices, headers, cargo-deny config.

STEP 3: PORT MATRIX (docs/lightcraft-port-matrix.md)
- Dump every Edit control from upstream (use `develop.controls` through lightcraft-cli or read the develop crate): id, group, label, type, range, default, step, tooltip. Commit as docs/lightcraft-controls.json (generated; with attribution).
- Read the egui Edit panel code and record the exact section order, labels, grouping, reset behaviours, keyboard shortcuts (\ original, Y before/after, Shift+Y split, J clipping, V black and white...), the presets column behaviour (41 presets, Amount 0-200%), copy/paste/sync groups, and how the curve editor, color wheels, color mixer and eyedropper behave.
- Classify EVERY control and panel feature: PORT-V1 / PORT-LATER / NOT-APPLICABLE (with reason). Expected: PORT-V1 = Light, Color (white balance + eyedropper + Auto, vibrance, saturation, 8-band Color Mixer, 3-way Color Grading), Effects (Texture, Clarity, Dehaze, Vignette, Grain), Tone Curve (parametric + point RGB/R/G/B), Detail (sharpening, noise reduction), Black and White mix, presets/profiles with Amount, before/after, clipping view, histogram, undo/redo, copy/paste. PORT-LATER = masking (brush, linear, radial, luminance/color range), crop/straighten/geometry, Point Color, Calibration. N/A = spot removal/heal/clone, red/pet eye, lens optics profiles, RAW-only controls, AI masks (SAM 3), library features, print/slideshow/merge, faces/maps.

STEP 4: SPIKE (crates/rn-grade-spike, temporary)
Prove with logs and images, on this machine:
a) a real Render Night PNG (EEVEE and Cycles frames) goes through upstream's pipeline on CPU and on the wgpu GPU path (Vulkan on the Quadro M5000M); report timings and whether the two paths agree within 1/255 as upstream claims;
b) EXR: does upstream open it? If not, how would a linear float EXR enter the pipeline (the `exr` crate into their linear working buffer)? How does the pipeline treat scene-linear versus display-referred (8-bit sRGB) input (filmic shoulder, headroom, pass-through)? Record the decisions;
c) identity: all-default settings reproduce the input (bit-exact for an untouched 8-bit PNG round trip);
d) TEMPORAL STABILITY AUDIT: list every stage that analyses the image (Auto WB, Auto tone, Dehaze airlight, local tone mapping normalisation, noise estimation, any mask heuristics) and test on 24 consecutive frames of a static scene with slight noise: measure frame-to-frame luminance and color drift of the graded output. Report which stages flicker;
e) film grain: is it seeded per image? We need a per-frame seed.
The LightCraft app is installed on this machine. Use it to check real behaviour of the Edit controls, presets, shortcuts and before/after directly, and use it as the reference when your code path disagrees with it.
Then STOP and report: go/no-go, blockers, and the list of upstream patches needed. Do not start G1 until I reply.
```

---

## Phase G1: Engine integration (`rn-grade`)

```text
PHASE G1: rn-grade ENGINE (no UI)

Read CLAUDE.md (Grade rules), docs/adr/grade-lightcraft.md, docs/lightcraft-port-matrix.md and the G0 spike results. Same rules. Use graphify first.

- Create crates/rn-grade as a THIN adapter over the upstream crates chosen in G0. Do not copy their maths into our code; patch upstream only where the ADR says so, and log every patch in third_party/lightcraft/PATCHES.md (if vendored).
- GradeSettings: wrap upstream's develop settings in our versioned, serde + schemars structure with migrations. Sidecar at <sequence_dir>/.rn-grade/<version>.json (named versions v1, v2... with A/B), plus the upstream commit pin in the file. Import/export of presets through native pickers: our .rngrade and upstream's .lcpreset (if their parser can be reused).
- Frame I/O: PNG 8/16-bit, JPEG, TIFF 8/16-bit, EXR (via the `exr` crate if upstream lacks it). Sequence discovery tolerant of gaps and odd names. Identity test: defaults reproduce the input.
- Device selection: Auto / GPU / CPU. Auto benchmarks both on a sample frame at startup and caches the decision; the device actually used is always reported (status badge, --doctor, history). CPU fallback on any wgpu error, never a crash. CI has no GPU: CPU path in CI (software Vulkan if available), GPU tests are LOCAL-ONLY with a committed log from this machine.
- TEMPORAL STABILITY (from the G0 audit): implement a "sequence-stable mode", on by default: any stage that analyses image content (auto WB, auto tone, dehaze airlight, etc.) computes its parameters ONCE from a reference frame (or a smoothed window) and freezes them for all frames. Provide per-frame grain seeding (seed = frame number, deterministic). Add a flicker test: 24 consecutive frames of a static noisy scene; mean luminance and color drift of the graded output must stay under a threshold documented in the test, with the failing stage named if it does not.
- Tests: schema round trip and migrations, identity, I/O round trips, CPU-vs-GPU agreement (local), per-frame grain determinism, flicker test, golden images for a handful of settings on a test chart, cargo-deny passes.
- Report real performance numbers (docs/grade-perf.md): slider-change preview at 1280 px and full-frame export at 1080p and 4K on CPU and GPU on this machine.
```

---

## Phase G2: The edit panel in BUI (generated from upstream controls)

```text
PHASE G2: EDIT PANEL (BUI)

Read CLAUDE.md (Grade rules), docs/lightcraft-port-matrix.md, docs/lightcraft-controls.json, docs/ui-audit.md. Same rules. Use graphify first for the existing BUI components, popup layer, sequence viewer, image-draw path and e2e harness.

Build the PORT-V1 Edit panel by GENERATING it from the upstream control list (id, group, label, range, default, step), the same way the job editor is generated from Blender's property metadata. Do not hand-type ranges or defaults. Match upstream's section order, labels, tooltips, reset behaviour and shortcuts exactly (docs/lightcraft-port-matrix.md is the contract). The LightCraft app is installed on this machine; open it to compare the real panel against our build while you work.

Layout: left = presets column (their 41 presets grouped, Amount slider 0-200%, favourites, user presets, import/export), center = viewer (zoom/pan, fit/100%), right = Edit panel sections (Light, Color, Effects, Tone Curve, Detail, B&W), a histogram on top, a clipping overlay (J), before/after (\ toggle, Y side by side, Shift+Y split). Bottom area is reserved for the timeline (G3).
Custom widgets to build on BUI drawing primitives (BUI has none of these): point/parametric curve editor, color wheels (hue/amount/luma with drag-anywhere), 8-band color mixer rows, white-balance eyedropper (click the image to neutralise), Auto buttons. Mirror upstream's behaviour: double-click resets, section reset, Shift for fine, typed values.
Interaction: copy/paste settings by chosen groups, undo/redo for every change (a slider drag is one step), named versions with A/B. Preview recomputes off the UI thread at proxy size, latest-wins and cancelable, GPU or CPU per the device setting; show "Applying..." only when slower than 100 ms.
Gates: every popup at three sizes with real clicks, screenshots LOOKED at, visual baselines, test ids, e2e via real OS input (drag sliders, drag curve points, wheels, eyedropper, presets, before/after, undo/redo, copy/paste, restart persistence). Native pickers only.
```

---

## Phase G3: Timeline, graded playback, GPU

```text
PHASE G3: TIMELINE AND GRADED PLAYBACK

Read CLAUDE.md (Grade rules) and docs/grade-perf.md. Same rules. Use graphify first for the existing sequence player (decode pool, ring buffer, LRU cache, proxy), because we reuse it rather than building a second player.

- Timeline under the viewer: the WHOLE sequence as a filmstrip with graded thumbnails (cache key = settings hash + file mtime + size), a draggable playhead, in/out markers, frame number and timecode, zoom of the strip, keyboard stepping, J/K/L shuttle.
- Graded playback of the whole timeline: decode workers -> grade at proxy size (GPU if the device decision says so, else CPU) -> present. It is acceptable for playback to lag on heavy grades. Measure and report dropped-frame rates, show a live playback fps readout, and offer "Cache graded preview": renders graded proxy frames into a bounded RAM/disk cache with progress so playback becomes smooth afterwards; the cache is invalidated by the settings hash.
- Measure the GPU round trip (upload, compute, read back, upload to BUI) versus CPU per frame at 1080p and 1280p; choose per-situation automatically and explain the decision in docs/grade-perf.md.
- Memory budget: never keep more full-resolution graded frames than the cache budget; 4K frames are downscaled before caching.
- Before/after in the timeline: toggle graded versus original, and A/B between named versions.
- Tests/e2e: scrub across the whole timeline with real mouse events, play, change a slider during playback (cache invalidates, no stale frames), cache button, restart persistence, memory flat over 5 loops.
```

---

## Phase G4: Export (queue job, optional video, CLI)

```text
PHASE G4: GRADED EXPORT

Read CLAUDE.md (Grade rules). Same rules. Use graphify first for the queue actor, job state machine, history writer, post-queue actions, sleep prevention and sound.

- New job kind "Grade export" in the existing queue engine (not a parallel system): progress, ETA, pause/stop, persistence, kill -9 resume from the first missing output frame, history entry (settings version, device used, frame count, duration), todung on completion, sleep prevention, post-queue actions.
- Output: NEVER overwrite or write into the source folder. Native FOLDER picker; default <source>_graded. Formats: PNG 8/16-bit, JPEG (quality), TIFF 8/16-bit, EXR. Keep frame names and numbering. Triangular dither for 8-bit output, banding warning for heavy grades on 8-bit sources.
- DEFAULT is the image sequence. An "Also make a video file" option (off by default) runs ffmpeg after the frames: H.264, H.265, ProRes, AV1 (as supported by the detected ffmpeg), fps defaulting to the source job's fps, quality presets, audio none. Detect system ffmpeg first; if missing show the exact install command for the distro.
- GPU or CPU per the device setting, reported per job. Disk-space preflight: warn, never hard-block.
- CLI: `render-night grade <input_dir> --settings <version|file.rngrade> [--preset NAME] --out <dir> [--format png16|jpeg|tiff|exr] [--video mp4] [--device auto|gpu|cpu]`, same engine and exit codes.
- Tests: exported pixels equal the preview pipeline at full resolution within tolerance; sources byte-identical afterwards; refuse-to-overwrite rule; resume after kill -9; gaps, odd names, non-ASCII paths; 16-bit round trip; the flicker test on real exported frames from an EEVEE fixture; video file has the right frame count and fps (ffprobe).
```

---

## Phase G5: PORT-LATER features (only after G1 to G4 are verified)

```text
PHASE G5: MASKING, CROP/GEOMETRY, POINT COLOR, CALIBRATION

Read CLAUDE.md (Grade rules) and docs/lightcraft-port-matrix.md. Same rules. Do this phase only if docs/verification.md shows G1-G4 VERIFIED.

- Masking (static across the sequence): brush, linear gradient, radial gradient, luminance range, color range, with add/subtract/intersect, invert, per-mask adjustments from upstream's list, and an Amount slider. Content-aware masks (Sky/Subject/Background heuristics) are NOT included unless the G0 flicker audit shows they are stable; the SAM 3 Object/Describe masks stay out. Because masks are static, show a clear note that moving subjects need per-frame tracking, which is not supported.
- Crop/straighten/aspect/geometry applied identically to every frame (output dimensions must be consistent across the sequence; test it). Originals untouched.
- Point Color and Calibration if upstream supports them for non-raw input.
- Same editor gates: test ids, real-input e2e, visual baselines, popup checks, undo/redo, versions. Update the port matrix with the new status of each item.
```

---

## Phase G6: Polish, docs, attribution, verification

```text
PHASE G6: POLISH AND VERIFY

Same rules; no merges.
- Review every upstream preset on three real rendered frames (EEVEE and Cycles) and the test chart; hide presets that clip, band or break skin tones on our content (record why in docs).
- Tooltips with real ranges, shortcut cheat sheet entry, empty states, error toasts with Copy details, --doctor shows rn-grade version, upstream pin SHA, GPU adapter and the device decision.
- docs/grade-user-guide.md with committed screenshots, docs/KNOWN_LIMITATIONS.md (no animation, static masks only, per-image analysis stages frozen by sequence-stable mode, 8-bit banding, EXR handling notes), README section, CHANGELOG, THIRD_PARTY_LICENSES and NOTICE verified by cargo-deny in CI.
- CI: grade unit/golden/flicker tests, visual regression and e2e as required checks; Arch, deb and AppImage packages include one grade e2e each and carry the license notices.
- docs/verification.md: VERIFIED / LOCAL-ONLY / UNVERIFIED with evidence links; the GPU rows stay LOCAL-ONLY until my machine's log is committed. Manual steps for me: grade a real EEVEE render, compare preview with the export, play the whole timeline, export frames plus a video.
- Final report: table of runs with links, measured performance versus the numbers in docs/grade-perf.md, what is still open.
```
