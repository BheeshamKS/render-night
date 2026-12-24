# Third-Party Licenses and Notices

Render Night integrates and interacts with third-party software and libraries. This document outlines relevant licensing terms, source code attribution, and compliance requirements.

- Full third-party license inventory: [`../THIRD_PARTY_LICENSES`](../THIRD_PARTY_LICENSES)
- Root notices: [`../NOTICE`](../NOTICE)
- Vendored LightCraft engine (MIT OR Apache-2.0): [`../third_party/lightcraft/PATCHES.md`](../third_party/lightcraft/PATCHES.md)
- Machine-readable Rust dependency license policy: [`../deny.toml`](../deny.toml) (checked by cargo-deny in CI)

---

## FFmpeg

Render Night utilizes [FFmpeg](https://ffmpeg.org/) for image sequence inspection, proxy generation, and video stitching (e.g. converting image sequences to MP4, WebM, and ProRes).

### Licensing Terms

- FFmpeg is an open-source multimedia framework licensed under the **GNU Lesser General Public License (LGPL) version 2.1 or later**, or the **GNU General Public License (GPL) version 2 or later** depending on configuration and enabled external libraries. The static builds Render Night can download are GPL builds (they include x264/x265).
- Render Night does not link FFmpeg. FFmpeg runs as an independent external process (`std::process::Command`), so the licence of Render Night itself is unaffected.
- Render Night discovers FFmpeg through, in this order:
  1. The `RN_FFMPEG_BIN` / `RN_FFPROBE_BIN` environment variables.
  2. The system `PATH` (for example a build installed by the user).
  3. A pinned static build downloaded on demand into Render Night's own data folder. The download is off by default in the sense that a working `PATH` binary always wins; it never needs a package manager or root rights.
- The downloaded binaries are not part of this repository and are not redistributed by Render Night. Each download records its source URL, version and SHA-256 in `INSTALL.txt` next to the binary.
- Users can replace the binary at any time by setting the environment variable or installing their own build into `PATH`.
- For more information on FFmpeg licensing and to obtain FFmpeg source code, visit [https://ffmpeg.org/legal.html](https://ffmpeg.org/legal.html).

---

## Blender

Render Night launches and coordinates local [Blender](https://www.blender.org/) instances in headless background mode (`blender -b`). Blender is licensed under the **GNU General Public License (GPL) version 3 or later**. Render Night does not bundle Blender, does not modify Blender binaries, and communicates with Blender solely via command-line arguments and standard input/output streams.
