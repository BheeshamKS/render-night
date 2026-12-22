PRODUCT: Render Night is a fast local render queue for Blender with a Blender-native look. It never opens Blender's GUI to inspect or render, and NEVER modifies or saves the user's original .blend (the runner must never call save).

NON-GOALS: desktop/Discord/Telegram notifications, auto-update, network/cloud rendering, splitting one job across multiple Blender instances, Blender add-on. The only notification is a sound.

ARCHITECTURE
- UI is thin. All logic lives in crates/rn-core and emits typed events over tokio channels. The CLI (crates/rn-cli) and GUI (crates/rn-app via BUI) both consume core.
- All JSON contracts (inspect output, override payload, runner events, queue-state file) have serde structs in crates/rn-core/src/schemas with schemars-generated JSON Schemas and a doc in docs/protocol.md. Change the schema before changing code.
- Overrides are stored as a DIFF against file defaults ({rnaPath: value}), never as full values.
- Blender stdout is parsed natively (Fra:, Mem:, Time:, Remaining:, Sample x/y, Saved:). The runner emits only structured lines prefixed RN_EVENT followed by a JSON object, for frame boundaries, device report, applied/skipped overrides and errors. No NR_MEM/NR_SAMPLE/NR_TIME markers.
- Every property set in Python is in try/except and reported back as applied or skipped-with-reason.
- Compatibility: Blender 3.6 LTS, 4.2 LTS and latest 4.x/5.x. Handle BLENDER_EEVEE vs BLENDER_EEVEE_NEXT. All dropdown options (engines, formats, codecs, view transforms, looks, devices) come from the inspected file's RNA enum items, never hardcoded.

QUALITY & RUST GATES
- License: GPL-3.0-or-later (BUI is GPL and contains Blender code).
- Quality gates: `cargo fmt --check`, `cargo clippy -- -D warnings`, and `cargo test` must pass before every commit.
- No stubs or fake features. If something cannot be done, document it in docs/KNOWN_LIMITATIONS.md and tell me.
- State assumptions at the end of each phase.
- Unit tests for the range parser and stdout parser; use crates/rn-mock-blender for anything that would need a real render.

BUILD DISK BUDGET
- Run `tools/disk-guard.sh` before and after every long job (full test, fuzz, coverage, packaging). It fails under 15 GB free or when `target/` is over 12 GB.
- Keep coverage, fuzz and soak builds in CI/nightly. If they must run locally: `cargo llvm-cov clean --workspace` after coverage and `rm -rf fuzz/target` after fuzzing.
- `cargo sweep --time 3` for stale artifacts; `cargo clean -p <crate>` after a large change.
- One build directory for all worktrees: `export CARGO_TARGET_DIR="$HOME/.cache/cargo-target/render-night"`. Do not create a second worktree or checkout without saying so.
- Do not raise the debug level or split integration tests back into one file per test without a measured reason. Details in `docs/disk-usage.md`.

GIT RULES
- Local repo config: user.name "BheeshamKS", user.email "bheeshamkumarsajnani3@gmail.com". Never use any other author. No Co-authored-by trailers.
- Branch `rust-rewrite`. After EACH completed feature (not each phase): run tests, then git add, commit with a Conventional Commit message (feat(queue): ..., fix(runner): ...) and git push. Never force-push.
- Tag v0.1.0-alpha.N when I ask for a release.

## Grade rules

Quick Grade reuses LightCraft's engine crates behind a thin `rn-grade` adapter
(see `docs/adr/grade-lightcraft.md` and `docs/lightcraft-port-matrix.md`).

- GIT: same GIT RULES as the project (author BheeshamKS, commit per item, watch CI before the next push). Do NOT merge any PR. Before opening a PR print its base and head; branch from the tip of the branch holding the latest work.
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

## graphify

This project has a knowledge graph at graphify-out/ with god nodes, community structure, and cross-file relationships.

Rules:
- When graphify-out/graph.json exists, use the graph before your first grep, search or source-file read for a codebase question, and put this rule in every subagent prompt that explores code. For a precise structural lookup, run a terse `file:line` command — `graphify def NAME`, `graphify callers NAME` / `graphify callees NAME` (add `--depth 3` for callers of callers), `graphify chain FROM TO`, `graphify importers FILE`, `graphify tests NAME`, or `graphify outline FILE`; `callers` already cross-checks with rg, so do not grep again to confirm. Use `graphify query "<question>"` for a broad question about how a feature spans files. Read raw files only for the lines these commands point to. Use `graphify path "<A>" "<B>"` for relationships and `graphify explain "<concept>"` for focused concepts. When the answer is under a Markdown heading, `graphify section "<heading>"` prints that section's text, so the .md need not be opened. These return a scoped subgraph, usually much smaller than GRAPH_REPORT.md or raw grep output.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- Read graphify-out/GRAPH_REPORT.md only for broad architecture review or when query/path/explain do not surface enough context.
- After modifying code, run `graphify update .` to keep the graph current (AST-only, no API cost).
- A committed graphify-out/graph.json is rewritten whole on every build, so a large diff to it in a pull request is expected. Do not flag it as churn or suggest skipping the graph rebuild or its hooks.
