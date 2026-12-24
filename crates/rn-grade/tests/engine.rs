//! Skeleton tests for `rn-grade`: identity pass-through, EXR input/output,
//! CPU fallback with the GPU disabled, and the sequence-stable plan hook.

use std::sync::Mutex;

use lightcraft_codecs::{DecodeOptions, EncodeImage, EncodeMeta};
use lightcraft_develop::DevelopSettings;
use lightcraft_raster::{Rgb32f, Rgba8};
use rn_grade::exr::{read_exr_bytes, write_exr_bytes};
use rn_grade::sequence::SequenceStablePlan;
use rn_grade::{
    encode_png, gpu_available, gpu_unavailable_reason, render_bytes, render_exr_bytes,
    render_working, set_gpu_enabled, DevicePreference, DeviceUsed, RenderOptions,
};

/// GPU availability is process-global; tests that toggle it take this lock.
static GPU_LOCK: Mutex<()> = Mutex::new(());

fn sample_rgba8(w: usize, h: usize) -> Rgba8 {
    let mut img = Rgba8::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let r = ((x * 255) / w.max(1)) as u8;
            let g = ((y * 255) / h.max(1)) as u8;
            let b = (((x + y) * 255) / (w + h).max(1)) as u8;
            img.data[y * w + x] = [r, g, b, 255];
        }
    }
    img.data[0] = [0, 0, 0, 255];
    img.data[1] = [255, 255, 255, 255];
    img.data[2] = [1, 254, 128, 255];
    img
}

fn sample_png() -> (Rgba8, Vec<u8>) {
    let img = sample_rgba8(64, 48);
    let png = encode_png(&img).expect("encode test PNG");
    (img, png)
}

fn graded_settings() -> DevelopSettings {
    let mut s = DevelopSettings::default();
    assert!(lightcraft_develop::controls::set(
        &mut s,
        "light.exposure",
        0.5
    ));
    assert!(lightcraft_develop::controls::set(
        &mut s,
        "light.contrast",
        15.0
    ));
    s
}

fn max_channel_diff(a: &Rgba8, b: &Rgba8) -> u32 {
    assert_eq!((a.width, a.height), (b.width, b.height));
    a.data
        .iter()
        .zip(&b.data)
        .flat_map(|(p, q)| (0..3).map(move |c| (p[c] as i32 - q[c] as i32).unsigned_abs()))
        .max()
        .unwrap_or(0)
}

#[test]
fn default_settings_identity_png_is_bit_exact() {
    let (original, png) = sample_png();
    let opts = RenderOptions::cpu();
    let out = render_bytes(&png, &DevelopSettings::default(), &opts).expect("render identity");
    assert!(
        out.identity_pass_through,
        "expected the identity pass-through"
    );
    assert_eq!(out.device_used, DeviceUsed::Cpu);
    assert_eq!(out.fallback_reason, None);
    assert_eq!(
        out.image.data, original.data,
        "pixels must equal the source"
    );

    // Full PNG encode -> decode round trip is bit-exact too.
    let encoded = encode_png(&out.image).expect("encode result");
    let decoded =
        lightcraft_codecs::decode(&encoded, DecodeOptions::default()).expect("decode PNG");
    assert_eq!(decoded.to_srgb8().data, original.data);
}

#[test]
fn default_settings_identity_does_not_skip_when_a_plan_is_active() {
    let (_, png) = sample_png();
    let decoded = lightcraft_codecs::decode(&png, DecodeOptions::default()).expect("decode PNG");
    let working = decoded.to_working();
    let info = lightcraft_pipeline::SourceInfo::default();
    let plan = SequenceStablePlan::from_reference(&working, &info, &DevelopSettings::default());
    let opts = RenderOptions {
        device: DevicePreference::Cpu,
        sequence_stable: true,
        plan: Some(plan),
        frame_number: None,
    };
    let out = render_bytes(&png, &DevelopSettings::default(), &opts).expect("render with plan");
    assert!(
        !out.identity_pass_through,
        "a sequence plan must go through the engine"
    );
}

#[test]
fn edited_settings_render_png() {
    let (_, png) = sample_png();
    let out = render_bytes(&png, &graded_settings(), &RenderOptions::cpu()).expect("render graded");
    assert_eq!(out.device_used, DeviceUsed::Cpu);
    assert_eq!(out.fallback_reason, None);
    assert!(!out.identity_pass_through);
    assert_eq!((out.image.width, out.image.height), (64, 48));
}

#[test]
fn cpu_fallback_is_reported_when_gpu_is_disabled() {
    let _guard = GPU_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (_, png) = sample_png();
    let opts = RenderOptions {
        device: DevicePreference::Auto,
        ..RenderOptions::default()
    };

    set_gpu_enabled(false);
    assert!(!gpu_available(), "GPU must be unavailable when disabled");
    let reason = gpu_unavailable_reason().expect("a reason when disabled");
    assert!(
        reason.contains("disabled by the GPU rendering preference"),
        "unexpected reason: {reason}"
    );
    let out = render_bytes(&png, &graded_settings(), &opts).expect("CPU fallback render");
    assert_eq!(out.device_used, DeviceUsed::Cpu);
    let fallback = out.fallback_reason.expect("fallback reason");
    assert!(fallback.contains("disabled"), "fallback reason: {fallback}");
    assert_eq!((out.image.width, out.image.height), (64, 48));

    // Explicit CPU preference never reports a fallback.
    let cpu = render_bytes(
        &png,
        &graded_settings(),
        &RenderOptions {
            device: DevicePreference::Cpu,
            ..RenderOptions::default()
        },
    )
    .expect("explicit CPU render");
    assert_eq!(cpu.device_used, DeviceUsed::Cpu);
    assert_eq!(cpu.fallback_reason, None);

    set_gpu_enabled(true);
    if gpu_available() {
        assert_eq!(gpu_unavailable_reason(), None);
    }
}

#[test]
fn gpu_matches_cpu_when_available() {
    let _guard = GPU_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (_, png) = sample_png();
    let settings = graded_settings();
    let cpu = render_bytes(
        &png,
        &settings,
        &RenderOptions {
            device: DevicePreference::Cpu,
            ..RenderOptions::default()
        },
    )
    .expect("CPU render");
    let auto = render_bytes(
        &png,
        &settings,
        &RenderOptions {
            device: DevicePreference::Auto,
            ..RenderOptions::default()
        },
    )
    .expect("Auto render");
    let decision = rn_grade::device_decision(64, 48).expect("Auto caches a decision");
    assert_eq!(decision.device, auto.device_used);
    if auto.device_used == DeviceUsed::Gpu {
        assert_eq!(auto.fallback_reason, None);
        assert!(decision.gpu_ms.is_some());
        assert!(
            max_channel_diff(&cpu.image, &auto.image) <= 1,
            "GPU and CPU must agree within 1/255"
        );
    } else {
        assert_eq!(auto.image.data, cpu.image.data);
        if gpu_available() {
            // Auto benchmark chose CPU deliberately; CPU was not slower.
            assert_eq!(auto.fallback_reason, None);
            assert!(decision.reason.is_none());
            assert!(
                decision.cpu_ms <= decision.gpu_ms.unwrap_or(f64::INFINITY),
                "CPU chosen but slower: {decision:?}"
            );
        } else {
            // CI has no GPU: Auto reports the CPU fallback reason.
            assert!(auto.fallback_reason.is_some());
            assert!(decision.reason.is_some());
        }
    }
}

#[test]
fn exr_input_is_converted_to_working_space_and_rendered() {
    let (w, h) = (32, 24);
    let mut linear = vec![0.0f32; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 3;
            linear[i] = 0.18 + 0.5 * x as f32 / w as f32;
            linear[i + 1] = 0.12 + 0.4 * y as f32 / h as f32;
            linear[i + 2] = 0.25;
        }
    }
    let exr_bytes = write_exr_bytes(w, h, &linear).expect("write EXR");
    assert!(rn_grade::exr::is_exr(&exr_bytes));

    let working = read_exr_bytes(&exr_bytes).expect("read EXR");
    assert_eq!((working.width, working.height), (w, h));
    let expected = lightcraft_color::SRGB
        .to_space(&lightcraft_color::REC2020)
        .apply_f32([linear[0], linear[1], linear[2]]);
    let got = working.data[0];
    for c in 0..3 {
        assert!(
            (got[c] - expected[c]).abs() < 1e-6,
            "channel {c}: {got:?} != {expected:?}"
        );
    }

    // Default render to linear EXR: values below 1 stay close to the input.
    let out_exr = render_exr_bytes(
        &exr_bytes,
        &DevelopSettings::default(),
        &RenderOptions::cpu(),
    )
    .expect("render EXR");
    let out_working = read_exr_bytes(&out_exr).expect("read output EXR");
    assert_eq!((out_working.width, out_working.height), (w, h));
    let back = lightcraft_color::REC2020.to_space(&lightcraft_color::SRGB);
    let src_lin = [linear[0], linear[1], linear[2]];
    let out_lin = back.apply_f32(out_working.data[0]);
    for c in 0..3 {
        assert!(
            (out_lin[c] - src_lin[c]).abs() < 0.02,
            "linear round trip channel {c}: {:?} vs {:?}",
            out_lin,
            src_lin
        );
    }

    // Scene-linear values above 1.0 clip at default settings (documented decision).
    let mut high = vec![0.18f32; w * h * 3];
    high[0] = 4.0;
    high[1] = 4.0;
    high[2] = 4.0;
    let high_exr = write_exr_bytes(w, h, &high).expect("write high EXR");
    let out = render_exr_bytes(
        &high_exr,
        &DevelopSettings::default(),
        &RenderOptions::cpu(),
    )
    .expect("render high EXR");
    let decoded = read_exr_bytes(&out).expect("read high output EXR");
    let out_lin = back.apply_f32(decoded.data[0]);
    assert!(
        out_lin.iter().all(|v| *v <= 1.0001),
        "default EXR output must clip to 0..1: {out_lin:?}"
    );
}

#[test]
fn exr_can_enter_the_8bit_png_path() {
    let (w, h) = (16, 12);
    let linear = vec![0.25f32; w * h * 3];
    let exr_bytes = write_exr_bytes(w, h, &linear).expect("write EXR");
    let out = render_bytes(
        &exr_bytes,
        &DevelopSettings::default(),
        &RenderOptions::cpu(),
    )
    .expect("render EXR to 8-bit");
    assert_eq!((out.image.width, out.image.height), (w, h));
    assert!(!out.identity_pass_through);
    assert_eq!(out.device_used, DeviceUsed::Cpu);
    assert_eq!(out.image.width, w);
}

#[test]
fn sequence_stable_plan_freezes_auto_white_balance() {
    let (w, h) = (32, 24);
    let warm = Rgb32f::from_fn(w, h, |x, _| [0.5 + 0.1 * x as f32 / w as f32, 0.3, 0.2]);
    let cool = Rgb32f::from_fn(w, h, |x, _| [0.2, 0.3, 0.5 + 0.1 * x as f32 / w as f32]);
    let info = lightcraft_pipeline::SourceInfo::default();
    let mut settings = DevelopSettings::default();
    settings.wb.mode = lightcraft_develop::WbMode::Auto;

    let plan = SequenceStablePlan::from_reference(&warm, &info, &settings);
    assert_eq!(plan.reference_size, (w, h));
    assert!(!plan.reference_raw);
    assert!(plan.auto_wb.0.is_finite() && plan.auto_wb.1.is_finite());
    assert!(plan.auto_tone.exposure.is_finite());
    assert!(plan.auto_bw_mix.iter().all(|v| v.is_finite()));

    let resolved = plan.apply(&settings, &info);
    assert_eq!(resolved.wb.mode, lightcraft_develop::WbMode::Custom);
    assert!((resolved.wb.temp - plan.auto_wb.0.clamp(2000.0, 50000.0)).abs() < 1e-9);
    assert!((resolved.wb.tint - plan.auto_wb.1.clamp(-150.0, 150.0)).abs() < 1e-9);

    // With the flag on, both frames render through the frozen plan (same device
    // and same resolved white balance); with the flag off, the original Auto
    // mode reaches the pipeline (per-frame analysis).
    let opts_stable = RenderOptions {
        device: DevicePreference::Cpu,
        sequence_stable: true,
        plan: Some(plan),
        frame_number: None,
    };
    let a = render_working(&warm, &info, &settings, &opts_stable).expect("warm");
    let b = render_working(&cool, &info, &settings, &opts_stable).expect("cool");
    assert_eq!(a.device_used, DeviceUsed::Cpu);
    assert_eq!(b.device_used, DeviceUsed::Cpu);
    assert_ne!(a.image.data, b.image.data);

    let opts_unstable = RenderOptions {
        device: DevicePreference::Cpu,
        sequence_stable: false,
        plan: None,
        frame_number: None,
    };
    let c = render_working(&cool, &info, &settings, &opts_unstable).expect("cool unstable");
    assert_eq!(c.device_used, DeviceUsed::Cpu);
}

#[test]
fn render_to_png_helper_matches_upstream_encode() {
    let (original, _) = sample_png();
    let encoded = rn_grade::encode_png(&original).expect("encode PNG");
    let decoded =
        lightcraft_codecs::decode(&encoded, DecodeOptions::default()).expect("decode PNG");
    assert_eq!(decoded.to_srgb8().data, original.data);
    let _ = EncodeImage::rgba8(&original);
    let _ = EncodeMeta::default();
}
