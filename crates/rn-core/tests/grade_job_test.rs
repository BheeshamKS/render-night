// Render Night - G4 Quick Grade export job runner tests
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use rn_core::convert::{ffmpeg_available, ffprobe_bin, CancelToken};
use rn_core::grade::{
    load_grade_settings, run_grade_folder, GradeJobConfig, GradeRunConfig, GradeRunOutcome,
};
use rn_grade::export::{export_frame_bytes, ExportFormat, ExportOptions};
use rn_grade::{
    encode_png, export_rngrade, render_bytes_grade, DevicePreference, GradeSettings, RenderOptions,
    Rgba8,
};

fn edited_grade() -> GradeSettings {
    let mut g = GradeSettings::default();
    g.settings.light.exposure = 0.8;
    g.settings.light.contrast = 18.0;
    g.settings.color.saturation = 12.0;
    g.settings.color.vibrance = 20.0;
    g
}

fn write_frame(dir: &Path, name: &str, seed: u8, w: u32, h: u32) {
    std::fs::create_dir_all(dir).unwrap();
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            rgba.push(((x * 3 + seed as u32 * 17) % 256) as u8);
            rgba.push(((y * 5 + seed as u32 * 29) % 256) as u8);
            rgba.push(((x + y + seed as u32 * 7) % 256) as u8);
            rgba.push(255);
        }
    }
    let img = Rgba8::from_bytes(w as usize, h as usize, &rgba).unwrap();
    std::fs::write(dir.join(name), encode_png(&img).unwrap()).unwrap();
}

fn write_sequence(dir: &Path, count: u32, w: u32, h: u32) {
    for n in 1..=count {
        write_frame(dir, &format!("frame_{n:04}.png"), n as u8, w, h);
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

#[test]
fn png8_export_equals_preview_pipeline_pixels() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("frames");
    write_frame(&src, "frame_0001.png", 3, 96, 64);
    let bytes = std::fs::read(src.join("frame_0001.png")).unwrap();
    let grade = edited_grade();
    let preview = render_bytes_grade(
        &bytes,
        &grade,
        &RenderOptions {
            device: DevicePreference::Cpu,
            frame_number: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let preview_png = encode_png(&preview.image).unwrap();
    let exported = export_frame_bytes(
        &bytes,
        &grade,
        1,
        &ExportOptions {
            format: ExportFormat::Png,
            device: DevicePreference::Cpu,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(preview_png, exported.bytes);
}

#[test]
fn run_grades_gapped_non_ascii_sequence_and_resumes_from_first_missing_frame() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("séquence_isolée");
    std::fs::create_dir_all(&src).unwrap();
    for n in [1u32, 2, 4, 5, 7] {
        write_frame(&src, &format!("scène_{n:04}.png"), n as u8, 72, 48);
    }
    // A non-frame sidecar folder must be ignored.
    std::fs::create_dir_all(src.join(".rn-grade")).unwrap();
    let before = hashes(&src);

    let grade = edited_grade();
    let out = tmp.path().join("séquence_isolée_graded");
    let cfg = GradeRunConfig {
        device: DevicePreference::Cpu,
        ..Default::default()
    };

    // Simulate an abrupt stop after two frames (like kill -9): cancel from
    // the progress callback.
    let cancel = CancelToken::new();
    let cancel_cb = cancel.clone();
    let outcome = run_grade_folder(
        &src,
        &grade,
        &out,
        ExportFormat::Png,
        &cfg,
        &cancel,
        None,
        |p| {
            if p.frames_done == 2 {
                cancel_cb.cancel();
            }
        },
    )
    .unwrap();
    assert_eq!(outcome, GradeRunOutcome::Canceled { frames_done: 2 });
    let partial: Vec<_> = std::fs::read_dir(&out)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(partial.len(), 2, "partial run wrote {partial:?}");
    assert!(out.join("scène_0001.png").is_file());
    assert!(out.join("scène_0002.png").is_file());
    assert!(!out.join("scène_0004.png").exists());

    // Resume: first existing frame is untouched, missing frames are written.
    let first_mtime = std::fs::metadata(out.join("scène_0001.png"))
        .unwrap()
        .modified()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let phases = Arc::new(AtomicBool::new(false));
    let mut last = 0u32;
    let outcome = run_grade_folder(
        &src,
        &grade,
        &out,
        ExportFormat::Png,
        &cfg,
        &CancelToken::new(),
        Some(&phases),
        |p| last = p.frames_done,
    )
    .unwrap();
    assert_eq!(
        outcome,
        GradeRunOutcome::Completed {
            frames_done: 5,
            video_path: None
        }
    );
    assert_eq!(last, 5);
    for n in [1u32, 2, 4, 5, 7] {
        assert!(
            out.join(format!("scène_{n:04}.png")).is_file(),
            "missing {n}"
        );
    }
    assert_eq!(hashes(&src), before, "source frames must not change");
    assert_eq!(
        std::fs::metadata(out.join("scène_0001.png"))
            .unwrap()
            .modified()
            .unwrap(),
        first_mtime,
        "resume must skip frames that already exist"
    );
    // No temporary .part files left behind.
    assert!(std::fs::read_dir(&out)
        .unwrap()
        .flatten()
        .all(|e| !e.file_name().to_string_lossy().ends_with(".part")));
}

#[test]
fn output_inside_source_folder_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("frames");
    write_sequence(&src, 2, 32, 32);
    let before = hashes(&src);
    let grade = edited_grade();
    for bad in [src.clone(), src.join("graded"), src.join("sub").join("out")] {
        let err = run_grade_folder(
            &src,
            &grade,
            &bad,
            ExportFormat::Png,
            &GradeRunConfig::default(),
            &CancelToken::new(),
            None,
            |_| {},
        )
        .unwrap_err();
        assert!(
            err.contains("refusing to write into the source folder"),
            "{err}"
        );
    }
    assert_eq!(hashes(&src), before, "refused run must not write in source");
}

#[test]
fn all_image_formats_write_valid_files() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("frames");
    write_frame(&src, "frame_0001.png", 9, 64, 48);
    let grade = edited_grade();
    let fmt = GradeRunConfig {
        device: DevicePreference::Cpu,
        ..Default::default()
    };
    for (format, ext) in [
        (ExportFormat::Png, "png"),
        (ExportFormat::Png16, "png"),
        (ExportFormat::Jpeg, "jpg"),
        (ExportFormat::Tiff, "tif"),
        (ExportFormat::Tiff16, "tif"),
        (ExportFormat::Exr, "exr"),
    ] {
        let out = tmp.path().join(format!("out_{}", format.as_str()));
        let outcome = run_grade_folder(
            &src,
            &grade,
            &out,
            format,
            &fmt,
            &CancelToken::new(),
            None,
            |_| {},
        )
        .unwrap();
        assert!(matches!(
            outcome,
            GradeRunOutcome::Completed { frames_done: 1, .. }
        ));
        let bytes = std::fs::read(out.join(format!("frame_0001.{ext}"))).unwrap();
        assert!(bytes.len() > 64, "{} output too small", format.as_str());
        match format {
            ExportFormat::Png | ExportFormat::Png16 => {
                assert_eq!(&bytes[..8], &[0x89, b'P', b'N', b'G', 13, 10, 26, 10]);
                let bit_depth = bytes[24];
                if format == ExportFormat::Png16 {
                    assert_eq!(bit_depth, 16, "png16 must be 16-bit");
                } else {
                    assert_eq!(bit_depth, 8);
                }
            }
            ExportFormat::Jpeg => assert_eq!(&bytes[..2], &[0xFF, 0xD8]),
            ExportFormat::Tiff | ExportFormat::Tiff16 => {
                assert!(bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*"));
            }
            ExportFormat::Exr => assert_eq!(&bytes[..4], &[0x76, 0x2f, 0x31, 0x01]),
        }
    }
    // The default output folder is a sibling `<source>_graded`.
    assert_eq!(
        rn_core::grade::default_grade_output_dir(&src),
        tmp.path().join("frames_graded")
    );
}

#[test]
fn settings_load_from_sidecar_rngrade_and_preset() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("frames");
    write_sequence(&src, 1, 32, 32);
    let grade = edited_grade();
    // Sidecar version v1.
    let sidecar = rn_grade::GradeSidecar::new(&src);
    sidecar.create_version(&grade).unwrap();
    let loaded = load_grade_settings(&src, "v1", None).unwrap();
    assert_eq!(loaded, grade);
    // .rngrade file.
    let file = tmp.path().join("look.rngrade");
    export_rngrade(&file, &grade, Some("look")).unwrap();
    let from_file = load_grade_settings(&src, file.to_str().unwrap(), None).unwrap();
    assert_eq!(from_file, grade);
    // Built-in preset on top.
    let preset = load_grade_settings(&src, "v1", Some("lc.warm-glow")).unwrap();
    assert_ne!(preset, grade, "preset must change the grade");
    assert!(load_grade_settings(&src, "v1", Some("no-such-preset")).is_err());
    assert!(load_grade_settings(&src, "v99", None).is_err());
}

#[test]
fn also_make_video_uses_converter_path_and_ffprobe_sees_it() {
    if !ffmpeg_available() {
        eprintln!("SKIP: ffmpeg missing");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("frames");
    write_sequence(&src, 6, 96, 64);
    let grade = edited_grade();
    let out = tmp.path().join("frames_graded");
    let cfg = GradeRunConfig {
        device: DevicePreference::Cpu,
        also_video: true,
        video_preset: rn_core::schemas::convert::ConvertPreset::Mp4H264,
        video_quality: 20,
        fps: 24.0,
        ..Default::default()
    };
    let outcome = run_grade_folder(
        &src,
        &grade,
        &out,
        ExportFormat::Png,
        &cfg,
        &CancelToken::new(),
        None,
        |_| {},
    )
    .unwrap();
    let video = match outcome {
        GradeRunOutcome::Completed {
            frames_done: 6,
            video_path: Some(v),
        } => std::path::PathBuf::from(v),
        other => panic!("unexpected outcome: {other:?}"),
    };
    assert!(video.is_file(), "video missing: {}", video.display());
    let probe = std::process::Command::new(ffprobe_bin())
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=codec_name,width,height,nb_frames",
            "-of",
            "json",
        ])
        .arg(&video)
        .output()
        .unwrap();
    assert!(
        probe.status.success(),
        "ffprobe failed: {}",
        String::from_utf8_lossy(&probe.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();
    let stream = &json["streams"][0];
    assert_eq!(stream["codec_name"], "h264");
    assert_eq!(stream["width"], 96);
    assert_eq!(stream["height"], 64);
    assert_eq!(stream["nb_frames"], "6");
}

#[test]
fn grade_job_config_round_trips_through_queue_json() {
    let cfg = GradeJobConfig {
        input_dir: "/tmp/frames".to_string(),
        settings: serde_json::to_value(edited_grade()).unwrap(),
        output_dir: "/tmp/frames_graded".to_string(),
        format: "png16".to_string(),
        jpeg_quality: 92,
        device: "auto".to_string(),
        also_video: true,
        video_preset: rn_core::schemas::convert::ConvertPreset::Mp4H264,
        video_quality: 18,
        fps: 24.0,
    };
    let job = rn_core::schemas::queue_state::Job {
        id: "grade_1".to_string(),
        kind: rn_core::schemas::queue_state::JobKind::Grade,
        blend_path: cfg.input_dir.clone(),
        name: "Grade export".to_string(),
        status: rn_core::schemas::queue_state::JobStatus::Pending,
        range: rn_core::schemas::queue_state::SimpleRange {
            start: 1,
            end: 5,
            step: 1,
        },
        range_config: None,
        crash_policy: None,
        render_missing_only: false,
        failed_frames: vec![],
        overrides: Default::default(),
        presets: vec![],
        output_dir: Some(cfg.output_dir.clone()),
        output_pattern: None,
        device: None,
        engine: None,
        created_at: 1,
        started_at: None,
        completed_at: None,
        error: None,
        progress: 0.0,
        last_frame: None,
        inspect: None,
        pre_render_hook: None,
        is_basic_mode: None,
        basic_mode_reason: None,
        ignore_all_warnings: None,
        ignored_warning_codes: None,
        ignored_warning_ids: None,
        missing_path_remaps: None,
        stitch_to_mp4: false,
        convert: None,
        grade: Some(cfg),
    };
    let json = serde_json::to_string(&job).unwrap();
    assert!(json.contains("\"kind\":\"grade\""));
    assert!(json.contains("\"grade\":{"));
    let back: rn_core::schemas::queue_state::Job = serde_json::from_str(&json).unwrap();
    assert_eq!(back.kind, rn_core::schemas::queue_state::JobKind::Grade);
    assert_eq!(back.grade.unwrap().format, "png16");
    // Old saved queues without `grade` still load.
    let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
    old.as_object_mut().unwrap().remove("grade");
    let parsed: rn_core::schemas::queue_state::Job = serde_json::from_value(old).unwrap();
    assert!(parsed.grade.is_none());
    assert_eq!(parsed.kind, rn_core::schemas::queue_state::JobKind::Grade);
}

#[test]
fn identical_grade_is_stable_across_frames_no_temporal_flicker() {
    // A constant-colour 8-frame sequence (same pixels every frame) graded with
    // a heavy look + film grain: mean output brightness must stay flat from
    // frame to frame (no flicker), and two runs must be byte-identical.
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("flat");
    for n in 1..=8u32 {
        write_frame(&src, &format!("frame_{n:04}.png"), 5, 96, 64);
    }
    let mut grade = edited_grade();
    grade.settings.grain.amount = 20.0;
    let cfg = GradeRunConfig {
        device: DevicePreference::Cpu,
        ..Default::default()
    };
    let out1 = tmp.path().join("one");
    let out2 = tmp.path().join("two");
    for out in [&out1, &out2] {
        let outcome = run_grade_folder(
            &src,
            &grade,
            out,
            ExportFormat::Png,
            &cfg,
            &CancelToken::new(),
            None,
            |_| {},
        )
        .unwrap();
        assert!(matches!(
            outcome,
            GradeRunOutcome::Completed { frames_done: 8, .. }
        ));
    }
    let mut means = Vec::new();
    for n in 1..=8u32 {
        let a = std::fs::read(out1.join(format!("frame_{n:04}.png"))).unwrap();
        let b = std::fs::read(out2.join(format!("frame_{n:04}.png"))).unwrap();
        assert_eq!(a, b, "frame {n} must be deterministic per frame number");
        let img = image::load_from_memory(&a).unwrap().to_rgb8();
        let mean: f64 = img
            .pixels()
            .map(|p| p[0] as f64 + p[1] as f64 + p[2] as f64)
            .sum::<f64>()
            / (img.width() * img.height()) as f64
            / 3.0;
        means.push(mean);
    }
    let min = means.iter().cloned().fold(f64::INFINITY, f64::min);
    let max = means.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    assert!(
        max - min < 1.0,
        "mean brightness flickers across frames: {means:?}"
    );
    // The single real EEVEE frame in the repo fixtures grades cleanly too.
    let eevee = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/evidence/phase-t/eevee/frame_0001.png");
    if eevee.is_file() {
        let bytes = std::fs::read(&eevee).unwrap();
        let identity = GradeSettings::default();
        let out = tmp.path().join("eevee_out");
        let res = export_frame_bytes(
            &bytes,
            &identity,
            1,
            &ExportOptions {
                format: ExportFormat::Png,
                device: DevicePreference::Cpu,
                ..Default::default()
            },
        )
        .unwrap();
        // Default grade is an identity pass-through on 8-bit PNG input.
        let decoded_in = image::load_from_memory(&bytes).unwrap().to_rgb8();
        let decoded_out = image::load_from_memory(&res.bytes).unwrap().to_rgb8();
        assert_eq!(decoded_in.dimensions(), decoded_out.dimensions());
        let _ = out;
    }
}
