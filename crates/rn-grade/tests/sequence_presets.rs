//! Sequence discovery, sidecar wiring, per-frame grain seed, presets and
//! `.rngrade` files.

use std::path::Path;

use lightcraft_develop::presets::SettingsGroup;
use lightcraft_develop::{DevelopSettings, WbMode};
use lightcraft_raster::{Rgb32f, Rgba8};
use rn_grade::discover::{discover_sequence, extract_frame_number, is_frame_file, require_frames};
use rn_grade::sidecar::{AbSlot, GradeSidecar};
use rn_grade::{
    apply_preset, encode_png, export_lcpreset, export_rngrade, import_lcpreset, import_rngrade,
    parse_lcpreset, parse_rngrade, preset_from_settings, render_file_grade, render_working,
    to_lcpreset, to_rngrade, DevicePreference, DeviceUsed, GradeSettings, RenderOptions,
    SequenceStablePlan, UPSTREAM_COMMIT,
};
use serde_json::json;
use tempfile::tempdir;

fn graded() -> DevelopSettings {
    let mut s = DevelopSettings::default();
    assert!(lightcraft_develop::controls::set(
        &mut s,
        "light.exposure",
        0.5
    ));
    assert!(lightcraft_develop::controls::set(
        &mut s,
        "light.contrast",
        20.0
    ));
    s
}

fn sample_png() -> Vec<u8> {
    let mut img = Rgba8::new(32, 24);
    for (i, p) in img.data.iter_mut().enumerate() {
        *p = [
            (i * 7 % 256) as u8,
            (i * 13 % 256) as u8,
            (i * 29 % 256) as u8,
            255,
        ];
    }
    encode_png(&img).expect("encode png")
}

fn touch(dir: &Path, name: &str) {
    std::fs::write(dir.join(name), b"x").expect("write frame");
}

#[test]
fn frame_numbers_and_extensions() {
    assert_eq!(extract_frame_number("frame_0001"), Some(1));
    assert_eq!(extract_frame_number("shot.0012"), Some(12));
    assert_eq!(extract_frame_number("plain"), None);
    assert_eq!(extract_frame_number("frame_0001 copy"), None);
    assert!(is_frame_file(Path::new("a.PNG")));
    assert!(is_frame_file(Path::new("a.exr")));
    assert!(!is_frame_file(Path::new("a.txt")));
}

#[test]
fn discover_sequence_handles_gaps_odd_names_and_non_ascii() {
    let dir = tempdir().expect("tempdir");
    for name in [
        "frame_0001.png",
        "frame_0002.png",
        "frame_0005.png",
        "frame_0010.jpg",
        "é_0012.exr",
        "odd name.png",
        "ignored.txt",
        ".hidden.png",
    ] {
        touch(dir.path(), name);
    }
    std::fs::create_dir_all(dir.path().join(".rn-grade")).expect("mkdir");
    touch(&dir.path().join(".rn-grade"), "v1.json");
    std::fs::create_dir_all(dir.path().join("subdir")).expect("mkdir");
    touch(&dir.path().join("subdir"), "frame_0003.png");

    let seq = discover_sequence(dir.path()).expect("discover");
    let numbers: Vec<Option<u64>> = seq.frames.iter().map(|f| f.frame_number).collect();
    assert_eq!(
        numbers,
        vec![Some(1), Some(2), Some(5), Some(10), Some(12), None]
    );
    assert_eq!(seq.frames.last().unwrap().file_name, "odd name.png");
    assert_eq!(seq.gaps, vec![(3, 4), (6, 9), (11, 11)]);
    assert_eq!(require_frames(&seq).expect("frames").len(), 6);

    let empty = tempdir().expect("tempdir");
    let empty_seq = discover_sequence(empty.path()).expect("empty");
    assert!(empty_seq.is_empty());
    assert!(require_frames(&empty_seq).is_err());
    assert!(discover_sequence(&empty.path().join("missing")).is_err());
}

#[test]
fn sidecar_lives_in_rn_grade_dir_and_source_frames_are_untouched() {
    let dir = tempdir().expect("tempdir");
    let png = sample_png();
    let frame_path = dir.path().join("frame_0001.png");
    std::fs::write(&frame_path, &png).expect("write png");
    let before = std::fs::read(&frame_path).expect("read");

    let seq = discover_sequence(dir.path()).expect("discover");
    assert_eq!(seq.len(), 1);

    let sidecar = GradeSidecar::new(dir.path());
    let grade = GradeSettings::from_develop(graded());
    sidecar.create_version(&grade).expect("create version");
    let saved = sidecar
        .save_settings("v1", AbSlot::B, GradeSettings::default())
        .expect("save B");
    assert_eq!(saved.active, AbSlot::A);

    let active = sidecar.load("v1").expect("load").active_settings().clone();
    let options = RenderOptions {
        device: DevicePreference::Cpu,
        frame_number: seq.frames[0].frame_number,
        ..RenderOptions::default()
    };
    let outcome = render_file_grade(&frame_path, &active, &options).expect("render frame");
    assert_eq!(outcome.device_used, DeviceUsed::Cpu);
    assert_eq!((outcome.image.width, outcome.image.height), (32, 24));
    assert_eq!(std::fs::read(&frame_path).expect("read"), before);

    let seq_after = discover_sequence(dir.path()).expect("discover after");
    assert_eq!(
        seq_after.len(),
        1,
        ".rn-grade must not be discovered as a frame"
    );
}

#[test]
fn rngrade_round_trip_and_migration() {
    let grade = GradeSettings::from_develop(graded());
    let text = to_rngrade(&grade, Some("Look A")).expect("to rngrade");
    assert!(text.contains("render-night.grade"));
    assert!(text.contains(UPSTREAM_COMMIT));
    let back = parse_rngrade(text.as_bytes()).expect("parse rngrade");
    assert_eq!(back, grade);

    // Bare GradeSettings and legacy bare settings are also accepted.
    let bare = grade.to_json().expect("bare");
    assert_eq!(parse_rngrade(bare.as_bytes()).expect("bare parse"), grade);
    let legacy = serde_json::to_string(&grade.settings).expect("legacy");
    let migrated = parse_rngrade(legacy.as_bytes()).expect("legacy parse");
    assert_eq!(migrated.settings, grade.settings);

    let future = json!({
        "format": "render-night.grade",
        "version": 9,
        "upstream_commit": UPSTREAM_COMMIT,
        "grade": grade,
    });
    assert!(parse_rngrade(future.to_string().as_bytes()).is_err());

    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("look.rngrade");
    export_rngrade(&path, &grade, Some("Look A")).expect("export");
    assert_eq!(import_rngrade(&path).expect("import"), grade);
}

#[test]
fn lcpreset_round_trip_and_apply() {
    let settings = graded();
    let preset = preset_from_settings(
        "g2-test",
        "Bright Test",
        "Test Group",
        &settings,
        &[SettingsGroup::Light],
    );
    let text = to_lcpreset(std::slice::from_ref(&preset)).expect("to lcpreset");
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(value["format"], "lightcraft.preset");
    assert_eq!(value["version"], 1);

    let parsed = parse_lcpreset("bright.lcpreset", text.as_bytes()).expect("parse");
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].name, "Bright Test");
    assert_eq!(parsed[0].group, "Test Group");
    assert!(!parsed[0].builtin && !parsed[0].favorite);

    // Bare preset object and array forms are accepted too.
    let bare = serde_json::to_string(&parsed[0]).expect("bare");
    assert_eq!(
        parse_lcpreset("x.lcpreset", bare.as_bytes())
            .expect("bare")
            .len(),
        1
    );
    let array = serde_json::to_string(&parsed).expect("array");
    assert_eq!(
        parse_lcpreset("x.lcpreset", array.as_bytes())
            .expect("array")
            .len(),
        1
    );

    let applied_full = apply_preset(&DevelopSettings::default(), &parsed[0], 1.0);
    assert_eq!(applied_full.light.exposure, 0.5);
    assert_eq!(applied_full.light.contrast, 20.0);
    let applied_zero = apply_preset(&DevelopSettings::default(), &parsed[0], 0.0);
    assert_eq!(applied_zero, DevelopSettings::default());
    let applied_half = apply_preset(&DevelopSettings::default(), &parsed[0], 0.5);
    assert!((applied_half.light.exposure - 0.25).abs() < 1e-9);
    assert!((applied_half.light.contrast - 10.0).abs() < 1e-9);

    let wrong = json!({"format": "something.else", "version": 1, "presets": [preset]});
    assert!(parse_lcpreset("x.lcpreset", wrong.to_string().as_bytes()).is_err());

    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("bright.lcpreset");
    export_lcpreset(&path, std::slice::from_ref(&preset)).expect("export");
    let imported = import_lcpreset(&path).expect("import");
    assert_eq!(imported, parsed);
}

#[test]
fn per_frame_grain_seed_is_deterministic_and_changes_per_frame() {
    let (w, h) = (48, 32);
    let source = Rgb32f::from_fn(w, h, |x, y| {
        [
            0.2 + x as f32 / w as f32 * 0.6,
            0.3 + y as f32 / h as f32 * 0.5,
            0.4,
        ]
    });
    let info = lightcraft_pipeline::SourceInfo::default();
    let mut settings = DevelopSettings::default();
    assert!(lightcraft_develop::controls::set(
        &mut settings,
        "grain.amount",
        30.0
    ));
    // The plan is not active here (no plan supplied).
    let options = |frame_number| RenderOptions {
        device: DevicePreference::Cpu,
        sequence_stable: true,
        plan: None,
        frame_number,
    };
    let a = render_working(&source, &info, &settings, &options(Some(7))).expect("frame 7a");
    let b = render_working(&source, &info, &settings, &options(Some(7))).expect("frame 7b");
    assert_eq!(
        a.image.data, b.image.data,
        "same frame number must be identical"
    );

    let c = render_working(&source, &info, &settings, &options(Some(8))).expect("frame 8");
    assert_ne!(a.image.data, c.image.data, "grain must change per frame");

    let zero = render_working(&source, &info, &settings, &options(None)).expect("seed 0");
    let frame_zero = render_working(&source, &info, &settings, &options(Some(0))).expect("frame 0");
    assert_eq!(zero.image.data, frame_zero.image.data);
}

fn mean_rgb(image: &Rgba8) -> [f64; 3] {
    let n = image.data.len().max(1) as f64;
    let mut sum = [0.0; 3];
    for p in &image.data {
        for c in 0..3 {
            sum[c] += p[c] as f64;
        }
    }
    [sum[0] / n, sum[1] / n, sum[2] / n]
}

#[test]
fn flicker_sequence_stable_auto_wb_stays_below_threshold() {
    // 24 consecutive frames of one static scene with stronger linear noise
    // (+-0.02). Sequence-stable mode freezes Auto WB from frame 0. Measured
    // drift is the max change of the frame-mean luma/channel between adjacent
    // frames, in 8-bit levels. Threshold: 0.75 levels (documented in test).
    const THRESHOLD_LEVELS: f64 = 0.75;
    const FRAMES: usize = 24;
    let (w, h) = (96, 72);
    let base = Rgb32f::from_fn(w, h, |x, y| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;
        [
            0.12 + 0.55 * u,
            0.18 + 0.45 * v,
            0.22 + 0.25 * (u + v) * 0.5,
        ]
    });
    let info = lightcraft_pipeline::SourceInfo::default();
    let mut settings = DevelopSettings::default();
    settings.wb.mode = WbMode::Auto;
    let plan = SequenceStablePlan::from_reference(&base, &info, &settings);
    let options = RenderOptions {
        device: DevicePreference::Cpu,
        sequence_stable: true,
        plan: Some(plan),
        frame_number: None,
    };

    let mut prev: Option<[f64; 3]> = None;
    let mut max_luma_drift = 0.0f64;
    let mut max_channel_drift = 0.0f64;
    let mut seed = 0x1234_5678u64;
    for frame in 0..FRAMES {
        let noisy = Rgb32f {
            width: w,
            height: h,
            data: base
                .data
                .iter()
                .map(|p| {
                    let mut n = [0.0f32; 3];
                    for slot in &mut n {
                        seed = seed
                            .wrapping_mul(6364136223846793005)
                            .wrapping_add(1442695040888963407);
                        let u = ((seed >> 40) as f64 / (1u64 << 24) as f64) as f32;
                        *slot = (u - 0.5) * 2.0 * 0.02;
                    }
                    [p[0] + n[0], p[1] + n[1], p[2] + n[2]]
                })
                .collect(),
        };
        let out = render_working(&noisy, &info, &settings, &options)
            .unwrap_or_else(|e| panic!("frame {frame} failed: {e}"));
        let m = mean_rgb(&out.image);
        let luma = 0.2126 * m[0] + 0.7152 * m[1] + 0.0722 * m[2];
        if let Some(p) = prev {
            let pluma = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
            max_luma_drift = max_luma_drift.max((luma - pluma).abs());
            for c in 0..3 {
                max_channel_drift = max_channel_drift.max((m[c] - p[c]).abs());
            }
        }
        prev = Some(m);
    }
    assert!(
        max_luma_drift <= THRESHOLD_LEVELS,
        "stage Auto WB (sequence-stable): adjacent mean luma drift {:.3} > {:.3} levels",
        max_luma_drift,
        THRESHOLD_LEVELS
    );
    assert!(
        max_channel_drift <= THRESHOLD_LEVELS * 1.5,
        "stage Auto WB (sequence-stable): adjacent mean channel drift {:.3} > {:.3} levels",
        max_channel_drift,
        THRESHOLD_LEVELS * 1.5
    );
}
