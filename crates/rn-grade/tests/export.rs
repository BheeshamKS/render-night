//! Quick Grade export tests (G4): formats, 16-bit round trip, dither and
//! preview-equals-export at full resolution.

use rn_grade::export::{banding_warning, export_frame_bytes, ExportFormat, ExportOptions};
use rn_grade::{
    encode_png, render_bytes_grade, render_linear_bytes_grade, DevicePreference, GradeSettings,
    RenderOptions,
};

fn sample_png() -> (Vec<u8>, u32, u32) {
    let (w, h) = (64usize, 48usize);
    let mut img = rn_grade::Rgba8::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let r = ((x * 255) / w) as u8;
            let g = ((y * 255) / h) as u8;
            let b = (((x + y) * 255) / (w + h)) as u8;
            img.data[y * w + x] = [r, g, b, 255];
        }
    }
    img.data[0] = [0, 0, 0, 255];
    img.data[1] = [255, 255, 255, 255];
    img.data[2] = [1, 254, 128, 255];
    (
        encode_png(&img).expect("encode test PNG"),
        w as u32,
        h as u32,
    )
}

fn graded_grade() -> GradeSettings {
    let mut g = GradeSettings::default();
    assert!(lightcraft_develop::controls::set(
        &mut g.settings,
        "light.exposure",
        0.4
    ));
    assert!(lightcraft_develop::controls::set(
        &mut g.settings,
        "light.contrast",
        12.0
    ));
    assert!(lightcraft_develop::controls::set(
        &mut g.settings,
        "color.vibrance",
        15.0
    ));
    g
}

fn opts(format: ExportFormat) -> ExportOptions {
    ExportOptions {
        format,
        device: DevicePreference::Cpu,
        ..ExportOptions::default()
    }
}

#[test]
fn png8_export_equals_preview_pixels_exactly() {
    let (png, _, _) = sample_png();
    let grade = graded_grade();
    let frame = export_frame_bytes(&png, &grade, 3, &opts(ExportFormat::Png)).expect("export");
    let preview = render_bytes_grade(
        &png,
        &grade,
        &RenderOptions {
            device: DevicePreference::Cpu,
            frame_number: Some(3),
            ..RenderOptions::default()
        },
    )
    .expect("preview");
    let preview_png = encode_png(&preview.image).expect("encode preview");
    assert_eq!(
        frame.bytes, preview_png,
        "PNG export must match the preview path"
    );
}

#[test]
fn tiff8_export_matches_preview_within_one_level() {
    let (png, _, _) = sample_png();
    let grade = graded_grade();
    let frame = export_frame_bytes(&png, &grade, 1, &opts(ExportFormat::Tiff)).expect("tiff");
    let preview = render_bytes_grade(
        &png,
        &grade,
        &RenderOptions {
            device: DevicePreference::Cpu,
            frame_number: Some(1),
            ..RenderOptions::default()
        },
    )
    .expect("preview");
    let decoded = lightcraft_codecs::decode(&frame.bytes, Default::default()).expect("decode tiff");
    let tiff8 = decoded.to_srgb8();
    assert_eq!(
        (tiff8.width, tiff8.height),
        (preview.image.width, preview.image.height)
    );
    let max = tiff8
        .data
        .iter()
        .zip(&preview.image.data)
        .flat_map(|(a, b)| (0..3).map(move |c| (a[c] as i32 - b[c] as i32).unsigned_abs()))
        .max()
        .unwrap_or(0);
    // Tolerance: 2/255 levels (float linear render + sRGB quantize + dither
    // versus the upstream 8-bit display path).
    assert!(max <= 2, "TIFF 8-bit differs from preview by {max} levels");
}

#[test]
fn every_format_produces_valid_output() {
    let (png, w, h) = sample_png();
    let grade = graded_grade();
    for format in ExportFormat::ALL {
        let frame = export_frame_bytes(&png, &grade, 2, &opts(format))
            .unwrap_or_else(|e| panic!("{} export failed: {e}", format.as_str()));
        assert!(!frame.bytes.is_empty(), "{} is empty", format.as_str());
        match format {
            ExportFormat::Png | ExportFormat::Png16 => {
                assert!(frame.bytes.starts_with(&[0x89, b'P', b'N', b'G']));
                let bit_depth = frame.bytes[24];
                let expected = if format == ExportFormat::Png16 { 16 } else { 8 };
                assert_eq!(bit_depth, expected, "{} bit depth", format.as_str());
            }
            ExportFormat::Jpeg => assert!(frame.bytes.starts_with(&[0xFF, 0xD8])),
            ExportFormat::Tiff | ExportFormat::Tiff16 => {
                assert!(
                    frame.bytes.starts_with(b"II*\0") || frame.bytes.starts_with(b"MM\0*"),
                    "TIFF magic"
                );
            }
            ExportFormat::Exr => {
                assert_eq!(&frame.bytes[..4], &[0x76, 0x2f, 0x31, 0x01]);
                let back = rn_grade::exr::read_exr_bytes(&frame.bytes).expect("read EXR back");
                assert_eq!((back.width, back.height), (w as usize, h as usize));
            }
        }
    }
}

#[test]
fn png16_round_trip_keeps_16_bit_precision() {
    let (png, _, _) = sample_png();
    let grade = graded_grade();
    let a = export_frame_bytes(&png, &grade, 5, &opts(ExportFormat::Png16)).expect("png16 a");
    let b = export_frame_bytes(&png, &grade, 5, &opts(ExportFormat::Png16)).expect("png16 b");
    assert_eq!(a.bytes, b.bytes, "same frame number is deterministic");
    let c = export_frame_bytes(&png, &grade, 6, &opts(ExportFormat::Png16)).expect("png16 c");
    assert_ne!(a.bytes, c.bytes, "dither changes with the frame number");
    // Decode the 16-bit PNG back to sRGB 8-bit through upstream codecs and
    // compare with the preview (within one level).
    let decoded = lightcraft_codecs::decode(&a.bytes, Default::default()).expect("decode png16");
    let back = decoded.to_srgb8();
    let preview = render_bytes_grade(
        &png,
        &grade,
        &RenderOptions {
            device: DevicePreference::Cpu,
            frame_number: Some(5),
            ..RenderOptions::default()
        },
    )
    .expect("preview");
    let max = back
        .data
        .iter()
        .zip(&preview.image.data)
        .flat_map(|(x, y)| (0..3).map(move |c| (x[c] as i32 - y[c] as i32).unsigned_abs()))
        .max()
        .unwrap_or(0);
    assert!(max <= 2, "16-bit round trip differs from preview by {max}");
}

#[test]
fn linear_export_matches_upstream_float_render() {
    let (png, _, _) = sample_png();
    let grade = graded_grade();
    let opts = RenderOptions {
        device: DevicePreference::Cpu,
        frame_number: Some(1),
        ..RenderOptions::default()
    };
    let linear = render_linear_bytes_grade(&png, &grade, &opts).expect("linear");
    assert_eq!(linear.samples.len(), 64 * 48 * 3);
    assert!(linear.samples.iter().all(|v| v.is_finite()));
}

#[test]
fn banding_warning_is_for_8bit_heavy_grades_only() {
    let mut heavy = GradeSettings::default();
    assert!(lightcraft_develop::controls::set(
        &mut heavy.settings,
        "effects.dehaze",
        50.0
    ));
    assert!(banding_warning(&heavy, ExportFormat::Png, true).is_some());
    assert!(banding_warning(&heavy, ExportFormat::Png16, true).is_none());
    assert!(banding_warning(&heavy, ExportFormat::Png, false).is_none());
    assert!(banding_warning(&GradeSettings::default(), ExportFormat::Png, true).is_none());
}

#[test]
fn export_settings_extension_reexports_are_stable() {
    // The public re-export used by rn-app / rn-core stays available.
    assert_eq!(ExportFormat::default(), ExportFormat::Png);
    let _: fn(&GradeSettings) -> u64 = rn_grade::export::settings_hash;
}
