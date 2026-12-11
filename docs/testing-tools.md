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
