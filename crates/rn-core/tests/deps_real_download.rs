// Render Night - real ffmpeg/ffprobe download test (LOCAL-ONLY)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// This test downloads the pinned static build from the network, checks the
// SHA-256 and runs the binary. It is `#[ignore]` so CI never depends on a
// third-party host. Run it by hand once per release:
//
//   cargo test -p rn-core --test deps_real_download -- --ignored --nocapture
//
// The resolver logic itself is unit-tested with a fake fetcher in
// crates/rn-core/src/deps/mod.rs.

use std::path::Path;

use rn_core::deps;

/// Resolver that only sees the given folder: nothing on PATH can satisfy it.
fn only_the_download(base: &Path) -> deps::Resolver<'static> {
    fn no_env(_name: &str) -> Option<String> {
        None
    }
    deps::Resolver {
        base: base.to_path_buf(),
        env: &no_env,
        path_var: Some(String::new()),
    }
}

#[test]
#[ignore = "downloads the pinned static ffmpeg build; run once locally with --ignored"]
fn real_download_installs_a_working_ffmpeg() {
    let dir = tempfile::tempdir().expect("temp dir");
    let resolver = only_the_download(dir.path());

    let mut saw_download = false;
    let mut saw_verify = false;
    let mut saw_extract = false;
    let mut last_bytes = 0u64;
    let result =
        deps::ensure_tools_with(
            &resolver,
            &deps::CurlFetcher::new(),
            &mut |stage| match stage {
                deps::SetupStage::Downloading { got, total, .. } => {
                    saw_download = true;
                    last_bytes = got.max(total);
                    println!("downloading: {got}/{total} bytes");
                }
                deps::SetupStage::Verifying { .. } => saw_verify = true,
                deps::SetupStage::Extracting { .. } => saw_extract = true,
                deps::SetupStage::Checking => {}
            },
        );

    let paths = match result {
        Ok(paths) => paths,
        Err(e) => panic!(
            "real download failed: {} (is there an internet connection?)",
            e.user_message()
        ),
    };
    assert!(
        saw_download && saw_verify && saw_extract,
        "download, checksum and extract stages must all run"
    );
    assert!(last_bytes > 1_000_000, "the archive is a real binary build");
    assert_eq!(paths.ffmpeg.source, deps::ToolSource::Managed);
    assert!(
        paths.ffmpeg.path.starts_with(dir.path()),
        "installed inside the managed folder: {}",
        paths.ffmpeg.path.display()
    );
    assert!(paths.ffmpeg.path.is_file());

    let version = deps::tool_version(&paths.ffmpeg.path).expect("the downloaded ffmpeg runs");
    println!("downloaded: {version}");
    assert!(version.contains("ffmpeg version"), "{version}");

    let ffprobe = paths
        .ffprobe
        .expect("ffprobe installed from the same archive");
    let probe_version = deps::tool_version(&ffprobe.path).expect("the downloaded ffprobe runs");
    println!("downloaded: {probe_version}");
    assert!(probe_version.contains("ffprobe version"), "{probe_version}");

    // A second call must find the installed binary and download nothing.
    let mut stages = 0;
    let again = deps::ensure_tools_with(&resolver, &deps::CurlFetcher::new(), &mut |stage| {
        if matches!(stage, deps::SetupStage::Downloading { .. }) {
            stages += 1;
        }
    })
    .expect("second call is satisfied by the installed binary");
    assert_eq!(again.ffmpeg.path, paths.ffmpeg.path);
    assert_eq!(stages, 0, "nothing is downloaded twice");
}

#[test]
#[ignore = "downloads the pinned static ffmpeg build; run once locally with --ignored"]
fn the_install_record_names_the_version_and_checksum() {
    let dir = tempfile::tempdir().expect("temp dir");
    let resolver = only_the_download(dir.path());
    let paths = deps::ensure_tools_with(&resolver, &deps::CurlFetcher::new(), &mut |_| {})
        .expect("install");
    let record = paths.ffmpeg.path.parent().unwrap().join("INSTALL.txt");
    let text = std::fs::read_to_string(&record).expect("INSTALL.txt");
    assert!(text.contains("sha256="), "{text}");
    assert!(text.contains("version="), "{text}");
    assert!(
        text.contains("https://"),
        "the record names the source URL: {text}"
    );
}
