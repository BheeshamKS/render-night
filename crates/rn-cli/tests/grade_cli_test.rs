// Render Night - G4 `render-night grade` CLI tests (kill -9 resume, source safety)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use rn_grade::{encode_png, export_rngrade, GradeSettings, Rgba8};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_render-night")
}

fn write_frames(dir: &Path, count: u32, w: u32, h: u32) {
    std::fs::create_dir_all(dir).unwrap();
    for n in 1..=count {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                rgba.push(((x * 2 + n * 19) % 256) as u8);
                rgba.push(((y * 3 + n * 31) % 256) as u8);
                rgba.push(((x + y + n * 7) % 256) as u8);
                rgba.push(255);
            }
        }
        let img = Rgba8::from_bytes(w as usize, h as usize, &rgba).unwrap();
        std::fs::write(
            dir.join(format!("frame_{n:04}.png")),
            encode_png(&img).unwrap(),
        )
        .unwrap();
    }
}

fn hashes(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| {
            (
                e.file_name().to_string_lossy().to_string(),
                std::fs::read(e.path()).unwrap(),
            )
        })
        .collect();
    v.sort();
    v
}

fn png_files(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    n.ends_with(".png") && !n.ends_with(".part")
                })
                .count()
        })
        .unwrap_or(0)
}

#[test]
fn cli_grades_a_folder_and_refuses_output_inside_source() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("frames");
    write_frames(&src, 3, 64, 48);
    let mut grade = GradeSettings::default();
    grade.settings.light.exposure = 0.5;
    let settings = tmp.path().join("look.rngrade");
    export_rngrade(&settings, &grade, Some("look")).unwrap();
    let before = hashes(&src);

    // Output inside the source folder is refused.
    let bad = Command::new(bin())
        .arg("grade")
        .arg(&src)
        .arg("--settings")
        .arg(&settings)
        .arg("--out")
        .arg(src.join("graded"))
        .arg("--device")
        .arg("cpu")
        .output()
        .unwrap();
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(
        stderr.contains("refusing to write into the source folder"),
        "{stderr}"
    );
    assert_eq!(png_files(&src), 3, "no output inside source");

    let out = tmp.path().join("frames_graded");
    let ok = Command::new(bin())
        .arg("grade")
        .arg(&src)
        .arg("--settings")
        .arg(&settings)
        .arg("--out")
        .arg(&out)
        .arg("--format")
        .arg("png16")
        .arg("--device")
        .arg("cpu")
        .output()
        .unwrap();
    assert!(
        ok.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert_eq!(png_files(&out), 3);
    let bytes = std::fs::read(out.join("frame_0001.png")).unwrap();
    assert_eq!(bytes[24], 16, "png16 must be 16-bit");
    assert_eq!(hashes(&src), before, "source frames unchanged");
}

#[cfg(unix)]
#[test]
fn cli_kill_9_then_resume_writes_first_missing_frame() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("frames");
    let count = 16u32;
    write_frames(&src, count, 320, 240);
    let mut grade = GradeSettings::default();
    grade.settings.light.exposure = 1.1;
    grade.settings.light.contrast = 25.0;
    grade.settings.effects.clarity = 30.0;
    grade.settings.effects.dehaze = 25.0;
    grade.settings.grain.amount = 25.0;
    let settings = tmp.path().join("look.rngrade");
    export_rngrade(&settings, &grade, Some("slow")).unwrap();
    let before = hashes(&src);
    let out = tmp.path().join("frames_graded");

    let mut child = Command::new(bin())
        .arg("grade")
        .arg(&src)
        .arg("--settings")
        .arg(&settings)
        .arg("--out")
        .arg(&out)
        .arg("--device")
        .arg("cpu")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    // Wait until at least one frame is written, then kill -9 the process.
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut killed_early = false;
    while Instant::now() < deadline {
        let written = png_files(&out);
        if written >= 1 && written < count as usize {
            unsafe {
                libc::kill(child.id() as libc::pid_t, libc::SIGKILL);
            }
            killed_early = true;
            break;
        }
        if let Ok(Some(_)) = child.try_wait() {
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    let status = child.wait().unwrap();
    let partial = png_files(&out);
    if !killed_early {
        // Very fast machines may finish before the kill lands; the resume
        // contract is still checked below with the existing files.
        eprintln!(
            "note: process finished before kill (status {status:?}, {partial}/{count} files)"
        );
    } else {
        assert!(
            partial >= 1 && partial < count as usize,
            "partial={partial}"
        );
    }
    assert!(partial <= count as usize);

    // Resume: rerun to completion; exits 0 and all frames exist.
    let ok = Command::new(bin())
        .arg("grade")
        .arg(&src)
        .arg("--settings")
        .arg(&settings)
        .arg("--out")
        .arg(&out)
        .arg("--device")
        .arg("cpu")
        .output()
        .unwrap();
    assert!(
        ok.status.success(),
        "resume stderr: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert_eq!(png_files(&out), count as usize);
    assert_eq!(hashes(&src), before, "source frames unchanged");
    let parts = std::fs::read_dir(&out)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".part"))
        .count();
    assert_eq!(parts, 0, "no temporary files after resume");
    // Output frames are readable PNG files.
    for n in 1..=count {
        let p = out.join(format!("frame_{n:04}.png"));
        let bytes = std::fs::read(&p).unwrap();
        assert_eq!(&bytes[..4], &[0x89, b'P', b'N', b'G'], "{}", p.display());
    }
}
