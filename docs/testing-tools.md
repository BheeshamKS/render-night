# Testing tools and skills — what was installed and why

Every third-party skill is untrusted code that runs with the user's permissions.
Rule used here: read `SKILL.md` and every script it ships, pin a commit SHA,
install at project scope under `.claude/skills/`, never `curl | bash`, never let
a skill read `~/.ssh`, environment secrets or git credentials.
GUI-driving tools may only act on a headless X server (Xvfb); the driver refuses
any display that it does not own.

## Installed

| Skill | Source | Pinned SHA | Licence | What it ships | Verdict |
| --- | --- | --- | --- | --- | --- |
| `desktop-app-testing` | https://github.com/PramodDutta/qaskills (`seed-skills/desktop-app-testing/SKILL.md`) | `880116f8d846643248643dd2828b4bc26ceaeb7b` | repo default (see repo) | One `SKILL.md`, no scripts | **Reference only.** It is a generic Electron/Tauri checklist (packaging, crash reporting, accessibility tree). Nothing in it is Render Night specific and it has no tooling, so it is kept as a checklist, not a workflow. |
| `screenshotting-gui` | https://github.com/EvilFreelancer/screenshotting-gui | `6b8527d7912997c7e383dafa9a725fcd0a40d579` | MIT | `scripts/xctl.py`, `scripts/xpaste.py`, `scripts/annotate.py` | **Installed.** Read all three scripts: they use python-xlib + XTEST only, no network, no file reads outside the paths you pass, default display `:99`. Used only as reference for X11 capture; the harness uses `import`/`xdotool` directly. |

Installed at project scope:

```
.claude/skills/desktop-app-testing/SKILL.md
.claude/skills/screenshotting-gui/{SKILL.md,README.md,LICENSE,scripts/*}
.claude/skills/render-night-testing/SKILL.md   (our own, not third-party)
```

## graphify (Stage 0 of Phase F3) — installed, pinned

Vetting before install (2026-12-12):

- The original is `github.com/SafiShamsi/graphify` (now `Graphify-Labs/graphify`),
  Apache-2.0, maintained by Safi Shamsi. The PyPI package is `graphifyy`
  (double y); every other `graphify*` package on PyPI and the look-alike
  domains `graphify.net` / `getgraphify.com` are not affiliated.
- Installed from PyPI with `uv tool install graphifyy==0.9.128` (pinned). No
  `curl | bash`. Local tree-sitter parsing, no model call, no network at query
  time.
- Read what it writes: `.claude/skills/graphify/SKILL.md`, `.claude/settings.json`
  and `graphify/hooks.py`, `graphify/install.py`. The project-scoped install adds
  two `PreToolUse` hooks (`Bash|Grep` → `graphify hook-guard search`, `Read|Glob`
  → `graphify hook-guard read`) plus a `SessionStart` `compact` hook, each with a
  10 s timeout, and appends a graphify section to `CLAUDE.md`. The guard is
  advisory (no `--strict`); it reads no secrets and runs no network call. No git
  hooks were installed.
- Project scope: `graphify install --project`; `graphify update .` built the
  graph (2353 nodes, 4749 edges, 153 communities). `graphify-out/` is in
  `.gitignore`.
- `.claude/` is already gitignored in this repo, so the skill and settings stay
  local; `CLAUDE.md` carries the committed rules.

Verdict: **installed, pinned, project scope**. Used to find callers before a
change (`graphify query`, `graphify callers`, `graphify explain`) and refreshed
with `graphify update .` after a stage.

## Skipped, with the reason

| Candidate | Where it lives | Why it was skipped |
| --- | --- | --- |
| "End-to-End QA Testing" (cua-driver) | Open Interpreter `codex-rs/skills/src/assets/samples/qa-testing/SKILL.md` | Text template only: no shipped scripts, no pinned tool. Its install path is `curl \| bash` (forbidden). It drives apps through the AT-SPI accessibility tree, which cannot see BUI's custom-drawn widgets, and it runs a computer-use daemon that could reach the real desktop instead of Xvfb. |
| Rust testing / nextest / proptest / cargo-fuzz / cargo-llvm-cov | marketplace | No skill held up: entries were descriptive pages, not runnable tooling. Used the real CLIs instead (see below). |
| GitHub Actions debugging | marketplace | Same: nothing runnable. Used `docs/ci-triage.md` plus `gh run view --log-failed`. |
| Docker/container e2e | marketplace | Nothing runnable. Used `tools/e2e/in-container.sh` with plain `ubuntu:22.04` / `ubuntu:24.04` images. |
| Visual regression | marketplace | Nothing runnable. Used ImageMagick `compare -metric AE -fuzz 2%` with committed baselines. |

## Tools actually used

| Tool | Version / how installed | Level |
| --- | --- | --- |
| `cargo-nextest` | `cargo install cargo-nextest` | 1 |
| `cargo-llvm-cov` + `llvm-tools-preview` | `cargo install cargo-llvm-cov`, `rustup component add llvm-tools-preview` | 1 |
| `cargo-fuzz` (libFuzzer) | `cargo install cargo-fuzz`, nightly toolchain | 2 |
| `rn-mock-blender` (in repo) | `cargo build -p rn-mock-blender` | 3, 4, 7, 8 |
| `xdotool`, `xwininfo` | distro package | 4, 5, 7 |
| `Xvfb` + `openbox` | distro package, started by `tools/e2e/xvfb-session.sh` | 4, 5, 7, 8 |
| ImageMagick `compare`, `import` | distro package | 5 |
| `docker` / `podman` | CI only (not installed on the dev machine) | 6 |

No skill is allowed to read secrets; none of the installed skills does network
access or reads environment secrets. `tools/e2e/gui-e2e.py` refuses to run when
`DISPLAY` is not an Xvfb-owned display, and every run uses an isolated
`HOME`/`XDG_*` scratch directory.
