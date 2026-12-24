// Render Night - G6 built-in preset review (manual evidence run)
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Run with:
//   RN_PRESET_REVIEW_OUT=docs/evidence/grade-g6/preset-review.json \
//     cargo test -p rn-grade --test preset_review -- --ignored --nocapture
//
// Inputs: a synthetic test chart with grey ramp, skin patch, clipped
// highlights, deep shadows and saturated colour patches; the real EEVEE frame
// fixture (docs/evidence/phase-t/eevee/frame_0001.png) and the real Cycles
// frame fixture (docs/evidence/f3/cycles-frame-0001.png). No 24-frame real
// EEVEE/Cycles sequence exists in the repo, so the static fixtures are used.
//
// Metrics are compared against the identity (default grade) render of the same
// input, because the two small render fixtures already contain clipped white
// backgrounds. A preset is flagged (hidden) when, on any input:
// - it adds more than 5 percentage points of clipped channel samples
//   (<= 2 or >= 253) over identity, or
// - mean display luma is below 0.5x or above 1.6x the identity mean, or
// - on the test chart, the skin patch adds more than 10 % clipping or its mean
//   luma leaves 40..225.

use std::path::Path;

use rn_grade::export::{export_frame_bytes, ExportFormat, ExportOptions};
use rn_grade::{
    apply_preset_to_grade, builtin_presets, encode_png, DevicePreference, GradeSettings, Rgba8,
};

fn chart(width: u32, height: u32) -> Vec<u8> {
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let fx = x as f32 / (width - 1) as f32;
            let fy = y as f32 / (height - 1) as f32;
            let (r, g, b) = if y < height / 4 {
                // Grey ramp.
                let v = (fy * 4.0 * 255.0).round() as u8;
                (v, v, v)
            } else if y < height / 2 && x < width / 2 {
                // Skin patch.
                (200u8, 150u8, 120u8)
            } else if y < height / 2 {
                // Near-clipped highlights.
                (250u8, 248u8, 240u8)
            } else if x < width / 2 {
                // Deep shadows.
                (8u8, 8u8, 10u8)
            } else {
                // Saturated patches.
                let t = (fy * 2.0).floor();
                if t < 0.5 {
                    (240, 20 + (fx * 30.0) as u8, 20)
                } else {
                    (20, 30, 235 - (fx * 30.0) as u8)
                }
            };
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    rgba
}

#[derive(Clone, serde::Serialize)]
struct Metrics {
    clip: f64,
    mean_luma: f64,
    skin_clip: f64,
    skin_luma: f64,
}

fn metrics(rgba: &[u8], width: u32, height: u32, skin: Option<(u32, u32)>) -> Metrics {
    let n = (width * height) as f64;
    let mut clipped = 0u64;
    let mut luma_sum = 0.0;
    #[allow(clippy::chunks_exact_to_as_chunks)]
    for px in rgba.chunks_exact(4) {
        for &c in &px[..3] {
            if c <= 2 || c >= 253 {
                clipped += 1;
            }
        }
        luma_sum += 0.2126 * px[0] as f64 + 0.7152 * px[1] as f64 + 0.0722 * px[2] as f64;
    }
    let (skin_clip, skin_luma) = match skin {
        Some((x0, y0)) => {
            let mut sc = 0u64;
            let mut sl = 0.0;
            let mut count = 0u64;
            let sw = (width / 2).saturating_sub(x0);
            let sh = (height / 2).saturating_sub(y0);
            for y in y0..y0 + sh {
                for x in x0..x0 + sw {
                    let i = ((y * width + x) * 4) as usize;
                    let p = &rgba[i..i + 4];
                    for &c in &p[..3] {
                        if c <= 2 || c >= 253 {
                            sc += 1;
                        }
                    }
                    sl += 0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64;
                    count += 1;
                }
            }
            (
                if count > 0 {
                    sc as f64 / (count * 3) as f64
                } else {
                    0.0
                },
                if count > 0 { sl / count as f64 } else { 0.0 },
            )
        }
        None => (0.0, 0.0),
    };
    Metrics {
        clip: clipped as f64 / (n * 3.0),
        mean_luma: luma_sum / n,
        skin_clip,
        skin_luma,
    }
}

fn decode_png(bytes: &[u8]) -> (Vec<u8>, u32, u32) {
    let decoded = lightcraft_codecs::decode(bytes, lightcraft_codecs::DecodeOptions::default())
        .expect("decode exported png");
    let img = decoded.to_srgb8();
    (img.as_bytes(), img.width as u32, img.height as u32)
}

fn evaluate(
    preset_id: &str,
    preset_name: &str,
    grade: &GradeSettings,
    bytes: &[u8],
    skin: Option<(u32, u32)>,
    base: &Metrics,
) -> (Metrics, bool, Vec<String>) {
    let exported = export_frame_bytes(
        bytes,
        grade,
        1,
        &ExportOptions {
            format: ExportFormat::Png,
            device: DevicePreference::Cpu,
            ..Default::default()
        },
    )
    .expect("export");
    let (rgba, ew, eh) = decode_png(&exported.bytes);
    let m = metrics(&rgba, ew, eh, skin);
    let mut reasons = Vec::new();
    let clip_delta = m.clip - base.clip;
    if clip_delta > 0.05 {
        reasons.push(format!(
            "adds {:.1} pp clipping (total {:.1}%, identity {:.1}%)",
            clip_delta * 100.0,
            m.clip * 100.0,
            base.clip * 100.0
        ));
    }
    if base.mean_luma > 0.0 && m.mean_luma < base.mean_luma * 0.5 {
        reasons.push(format!(
            "mean luma {:.0} below half of identity {:.0}",
            m.mean_luma, base.mean_luma
        ));
    }
    if base.mean_luma > 0.0 && m.mean_luma > base.mean_luma * 1.6 {
        reasons.push(format!(
            "mean luma {:.0} above 1.6x identity {:.0}",
            m.mean_luma, base.mean_luma
        ));
    }
    if skin.is_some() {
        if m.skin_clip - base.skin_clip > 0.10 {
            reasons.push(format!(
                "skin clip +{:.1} pp ({:.1}%)",
                (m.skin_clip - base.skin_clip) * 100.0,
                m.skin_clip * 100.0
            ));
        }
        if !(40.0..=225.0).contains(&m.skin_luma) {
            reasons.push(format!("skin luma {:.0} out of range 40..225", m.skin_luma));
        }
    }
    let _ = (preset_id, preset_name);
    (m, reasons.is_empty(), reasons)
}

#[test]
#[ignore]
fn review_all_builtin_presets() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let chart_rgba = chart(128, 96);
    let chart_png = encode_png(&Rgba8::from_bytes(128, 96, &chart_rgba).unwrap()).unwrap();
    let eevee = std::fs::read(repo.join("docs/evidence/phase-t/eevee/frame_0001.png")).unwrap();
    let cycles = std::fs::read(repo.join("docs/evidence/f3/cycles-frame-0001.png")).unwrap();
    #[allow(clippy::type_complexity)]
    let inputs: [(&str, &[u8], Option<(u32, u32)>); 3] = [
        ("test-chart", &chart_png, Some((0, 24))),
        ("eevee-fixture", &eevee, None),
        ("cycles-fixture", &cycles, None),
    ];

    let identity = GradeSettings::default();
    let mut baselines = std::collections::HashMap::new();
    for (name, bytes, skin) in inputs {
        let (m, _, _) = evaluate(
            "identity",
            "Identity",
            &identity,
            bytes,
            skin,
            &Metrics {
                clip: 0.0,
                mean_luma: 1.0,
                skin_clip: 0.0,
                skin_luma: 40.0,
            },
        );
        baselines.insert(name, m);
    }
    let mut report = serde_json::Map::new();
    let mut results = Vec::new();
    let mut flagged = Vec::new();
    for preset in builtin_presets() {
        let mut grade = GradeSettings::default();
        apply_preset_to_grade(&mut grade, &preset, 1.0).expect("preset applies");
        let mut per_input = serde_json::Map::new();
        let mut all_reasons = Vec::new();
        for (name, bytes, skin) in inputs {
            let base = &baselines[name];
            let (m, _ok, reasons) = evaluate(&preset.id, &preset.name, &grade, bytes, skin, base);
            for r in &reasons {
                all_reasons.push(format!("{name}: {r}"));
            }
            per_input.insert(
                name.to_string(),
                serde_json::json!({
                    "clip_fraction": m.clip,
                    "mean_luma": m.mean_luma,
                    "skin_clip": m.skin_clip,
                    "skin_luma": m.skin_luma,
                }),
            );
        }
        let hidden = !all_reasons.is_empty();
        if hidden {
            flagged.push(serde_json::json!({
                "id": preset.id,
                "name": preset.name,
                "reasons": all_reasons,
            }));
        }
        results.push(serde_json::json!({
            "id": preset.id,
            "name": preset.name,
            "group": preset.group,
            "hidden": hidden,
            "reasons": all_reasons,
            "inputs": per_input,
        }));
    }
    report.insert(
        "inputs".into(),
        serde_json::json!(["test-chart", "eevee-fixture", "cycles-fixture"]),
    );
    report.insert(
        "baselines".into(),
        serde_json::to_value(&baselines).unwrap(),
    );
    report.insert("rule".into(), serde_json::json!("hide when a preset adds > 5 pp clipping over identity, moves mean luma outside 0.5x..1.6x identity, or on the chart skin patch adds > 10 pp clipping or leaves luma 40..225"));
    report.insert("preset_count".into(), serde_json::json!(results.len()));
    report.insert("flagged".into(), serde_json::json!(flagged));
    report.insert("presets".into(), serde_json::json!(results));
    let out = serde_json::to_string_pretty(&serde_json::Value::Object(report)).unwrap();
    let path = std::env::var("RN_PRESET_REVIEW_OUT").unwrap_or_else(|_| {
        repo.join("target/preset-review.json")
            .to_string_lossy()
            .to_string()
    });
    if let Some(parent) = Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(&path, format!("{out}\n")).unwrap();
    println!("{}", serde_json::to_string_pretty(&flagged).unwrap());
    println!("reviewed {} presets", results.len());
}
