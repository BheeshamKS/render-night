# Evidence: automatic ffmpeg/ffprobe setup (branch `rn/deps-auto`)

Date: 2026-12-23. Linux x86_64 (CachyOS), private Xvfb through
`tools/quiet-run.sh`.

## What is proven here

| Proof | File |
| --- | --- |
| Real pinned download, SHA-256 check, unpack, both binaries run, second call downloads nothing | [real-download.log](real-download.log) |
| The converter modal with the new "Download ffmpeg automatically" panel | [gui/gui-missing/06-ffmpeg-missing.png](gui/gui-missing/06-ffmpeg-missing.png) |
| Converter GUI e2e on the same build (real ffmpeg found on PATH, real convert job, ffprobe output) | [gui-e2e.log](gui-e2e.log), [gui/report.json](gui/report.json) |
| Layout lint, `converter` and `converter-no-ffmpeg` screens at 1280x800, 0 issues | [layout-converter.json](layout-converter.json), [layout-converter-no-ffmpeg.json](layout-converter-no-ffmpeg.json) |

The real download log names the exact binary:

```
downloaded: ffmpeg version N-130592-g2f9b44c128-20261223 ...
downloaded: ffprobe version N-130592-g2f9b44c128-20261223 ...
test result: ok. 2 passed; 0 failed
```

Command:

```bash
RN_POWER_DRYRUN=1 tools/quiet-run.sh cargo test -j 4 -p rn-core \
  --test deps_real_download -- --ignored --nocapture --test-threads=1
```

## What is not proven here

- Windows and macOS downloads: the URLs and SHA-256 values are pinned, but no
  Windows or macOS machine ran the download. The archive layout is handled by
  member name (any `bin/ffmpeg` or `ffmpeg.exe` entry), and the code paths are
  unit-tested with a fake fetcher.
- An offline retry was exercised in a unit test (`DepsError::Network`,
  `retryable()`, the "Retry" wording) and in the state test; the exact screen
  after a real failed download was not captured.
- CI never downloads (third-party host), so the download is LOCAL-ONLY.
