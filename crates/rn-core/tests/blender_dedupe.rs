// Render Night - Blender install dedupe
// SPDX-License-Identifier: GPL-3.0-or-later

use rn_core::blender::{canonical_identity, BlenderInstallation, BlenderSource, RealBlenderFs};
use std::path::PathBuf;

fn install(id: &str, executable: Vec<String>) -> BlenderInstallation {
    BlenderInstallation {
        id: id.to_string(),
        executable,
        display_path: id.to_string(),
        version: "5.3.0".to_string(),
        major: 5,
        minor: 3,
        patch: 0,
        is_portable: false,
        source: BlenderSource::System,
    }
}

#[test]
fn symlink_and_target_are_one_identity() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("blender-5.3.0");
    std::fs::write(&real, b"binary").unwrap();
    let link = dir.path().join("blender");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&real, &link).unwrap();
    #[cfg(not(unix))]
    std::fs::copy(&real, &link).unwrap();

    let a = install(
        &real.to_string_lossy(),
        vec![real.to_string_lossy().to_string()],
    );
    let b = install(
        &link.to_string_lossy(),
        vec![link.to_string_lossy().to_string()],
    );

    let fs = RealBlenderFs;
    assert_eq!(canonical_identity(&a, &fs), canonical_identity(&b, &fs));
}

#[test]
fn different_binaries_stay_distinct() {
    let dir = tempfile::tempdir().unwrap();
    let one = dir.path().join("one");
    let two = dir.path().join("two");
    std::fs::write(&one, b"a").unwrap();
    std::fs::write(&two, b"b").unwrap();
    let fs = RealBlenderFs;
    let a = install("a", vec![one.to_string_lossy().to_string()]);
    let b = install("b", vec![two.to_string_lossy().to_string()]);
    assert_ne!(canonical_identity(&a, &fs), canonical_identity(&b, &fs));
    // A missing path still gets an identity, so the entry is not lost.
    let missing = install(
        "m",
        vec![PathBuf::from("/nonexistent/blender")
            .to_string_lossy()
            .to_string()],
    );
    assert!(!canonical_identity(&missing, &fs).is_empty());
}
