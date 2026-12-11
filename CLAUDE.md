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
