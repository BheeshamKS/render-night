# F3-1: the render bug — real Blender 5.3.0 root cause and fix

Date: 2026-12-12. Machine: CachyOS, Blender 5.3.0 (`02f0899d78e3`, built 2026-11-10).
Fixtures: `tools/make-test-blend.py` (32×32 cube, 3 frames, EEVEE; the Cycles run
uses the same file with `scene.render.engine = CYCLES` as an override).

## Symptom

The job ended with `completedFrames 0, failedFrames 1` and the row said
"Blender crashed at frame 1 (exit code 0)". Blender did not crash. It printed:

```
Error: Parse errors in path '{scene}_{camera}_0001.png':
- Unknown variable referenced in template expression '{scene}'.
- Unknown variable referenced in template expression '{camera}'.
```

## Root cause

Blender 5.x reads `{...}` in a render output path as its own template
expression. Render Night's `{project}`, `{scene}` and `{camera}` tokens were
sent to Blender unexpanded: the runner only replaced `####`. Blender rejects the
whole path, writes no file and exits 0.

Reproduced with only Blender, no Render Night:

```python
scene.render.filepath = "//{scene}_{camera}_0001.png"
bpy.ops.render.render(write_still=True)
```

Log: [blender5-brace-error.log](evidence/f3/blender5-brace-error.log)
(RuntimeError "Parse errors in path", exit code 0).

The second half of the bug was in the supervisor: exit code 0 with no frame
completed was classified as "crash", so the job retried, fell back to the CPU
and was labelled "crashed" — none of which was true.

## Fix

1. One expansion function, `crates/rn-core/src/ranges/output_template.rs`, used
   by the runner payload path (GUI and CLI both go through the queue engine and
   the supervisor):
   - `expand_output_pattern` expands `{project}`, `{scene}`, `{camera}`.
   - `unknown_tokens` lists any `{...}` we cannot expand.
   - `remove_unknown_tokens` is the one-click fix.
   - Relative patterns are made absolute against the job output folder; `//`
     paths stay untouched so the file's own Blender templates keep working.
2. The supervisor expands before writing the payload and refuses to launch
   Blender when a token is left, with the message
   `Output path "..." contains unknown token {oops} that makes Blender fail`.
3. Pre-flight blocks with `OUTPUT_TOKEN_UNKNOWN`:
   "Unknown token {oops} will make Blender fail. Remove it from the output path."
   Quick fix `RemoveUnknownOutputToken` strips it from the row's path.
4. `resources/python/render_runner.py` expands and then fails fast with the same
   wording instead of letting Blender print an error and exit 0.
5. Overrides are applied before device setup, so an EEVEE→CYCLES override picks
   the Cycles device path (seen in the Cycles device report below).
6. `rn-mock-blender` reproduces Blender 5: a brace in the output path prints
   `Unknown variable referenced in template expression` and emits a
   `frame_error` per frame, exit 0.

## Proof (real Blender 5.3.0, default pattern `{scene}_{camera}_####.png`)

| Run | Result | Evidence |
| --- | --- | --- |
| EEVEE, 3 frames, default pattern | 3 files, `Scene_Camera_0001..0003.png`, exit 0 | [eevee-default-pattern.log](evidence/f3/eevee-default-pattern.log) |
| Cycles, 3 frames, default pattern | 3 files, engine CYCLES, device Quadro M5000M (CUDA) | [cycles-default-pattern.log](evidence/f3/cycles-default-pattern.log), [cycles-runner-log.txt](evidence/f3/cycles-runner-log.txt), [cycles-frame-0001.png](evidence/f3/cycles-frame-0001.png) |
| Unknown token `{oops}` | pre-flight blocks, Blender never starts | [unknown-token-preflight.log](evidence/f3/unknown-token-preflight.log) |

Unit and integration tests:

- `cargo test -p rn-core output_template` — expansion, unknown tokens, one-click
  fix, frame path, same result under Blender 3.6 / 4.2 / 5.x rules.
- `cargo test -p rn-core --test supervisor_integration` — tokens expanded to real
  files, unknown token refused before launch, frame error is not a crash.
- `cargo test -p rn-mock-blender` — the Blender 5 brace behaviour.

## Failure classes (Stage 2)

| Class | Detection | Behaviour |
| --- | --- | --- |
| (a) crash | non-zero exit, or exit 0 with no frame and no runner `job_done` | retry, then CPU fallback, then skip; row says `[Crash] ... (exit code N)` |
| (b) frame error | exit 0 and the runner reported `frame_error` | no retry, no CPU fallback; row says `[Frame error] <first Blender error>` |
| (c) config/path error | pre-flight `OUTPUT_TOKEN_UNKNOWN` or supervisor refusal | job fails before Blender starts, with the token named |

A job with no produced frames shows **Failed (no frames produced)**.

## Still open

- A `.blend` whose *saved* output path contains a Blender 5 template is passed
  through as the file wrote it (by design); the row warns only when the token is
  one we built. Real-file check of that path is not done yet.
- GUI-level screenshot of the blocked row and the one-click fix is not taken.
