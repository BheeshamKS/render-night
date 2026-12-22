//! Phase G0 spike for the LightCraft-based Quick Grade.
//!
//! Proves, on this machine, the facts the Quick Grade plan depends on:
//! a) Render Night PNG through upstream CPU and wgpu GPU paths, timings and agreement;
//! b) EXR support and how scene-linear float enters the pipeline;
//! c) identity: default settings reproduce an 8-bit PNG;
//! d) temporal stability of every image-analysis stage on 24 noisy static frames;
//! e) film grain seeding;
//! f) CPU fallback when the GPU is disabled.
//!
//! Usage:
//!   rn-grade-spike --controls <out.json>
//!   RN_REPO=<repo checkout> rn-grade-spike [out-dir]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use lightcraft_codecs::{decode, encode_png, DecodeOptions, EncodeImage, EncodeMeta};
use lightcraft_develop::{controls, DevelopSettings};
use lightcraft_pipeline::auto::{auto_bw_mix, auto_fix, auto_tone, auto_wb};
use lightcraft_pipeline::{RenderRequest, Rendered, SourceInfo};
use lightcraft_raster::{Rgb32f, Rgba8};

const UPSTREAM_SHA: &str = "6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() == 2 && args[0] == "--controls" {
        dump_controls(Path::new(&args[1]));
        return;
    }
    let out = PathBuf::from(args.first().cloned().unwrap_or_else(|| "spike-out".into()));
    std::fs::create_dir_all(&out).expect("create out dir");
    let repo =
        std::env::var("RN_REPO").unwrap_or_else(|_| "/mnt/SSD_Storage/Coding/Render-Night".into());
    let repo = PathBuf::from(repo);

    println!("== rn-grade-spike: LightCraft Quick Grade G0 ==");
    println!("upstream commit: {UPSTREAM_SHA}");
    println!("out dir: {}", out.display());
    println!("repo fixtures: {}", repo.display());
    println!("rustc: {}", rustc_version());
    println!();

    println!("-- device --");
    println!("gpu available: {}", lightcraft_gpu::available());
    println!("gpu adapter: {:?}", lightcraft_gpu::adapter_name());
    println!(
        "gpu unavailable reason: {:?}",
        lightcraft_gpu::unavailable_reason()
    );
    println!();

    let info = SourceInfo::default();
    let cycles = repo.join("docs/evidence/f3/cycles-frame-0001.png");
    let eevee = repo.join("docs/evidence/phase-t/eevee/frame_0001.png");
    let frame1 = repo.join("test-sequences/1080p_png/frame_0001.png");
    let frame2 = repo.join("test-sequences/1080p_png/frame_0002.png");
    let frame4k = repo.join("test-sequences/4k_png/frame_0001.png");
    let exr_path = repo.join("test-sequences/exr/frame_0001.exr");

    identity_section(&cycles, &eevee, &frame1, &info, &out);
    png_cpu_gpu_section(&frame1, &frame2, &frame4k, &info, &out);
    scene_linear_section(&info);
    exr_section(&exr_path, &info, &out);
    temporal_section(&info, &out);
    grain_section(&info, &out);
    fallback_section(&frame1, &info);

    println!();
    println!("-- shutdown --");
    lightcraft_gpu::begin_shutdown();
    let idle = lightcraft_gpu::wait_idle(std::time::Duration::from_secs(10));
    println!("gpu idle after shutdown: {idle}");
    println!("== done ==");
}

fn rustc_version() -> String {
    std::process::Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn dump_controls(path: &Path) {
    let controls_json = serde_json::to_value(controls::CONTROLS).expect("serialize controls");
    let indexed_json = serde_json::to_value(controls::INDEXED).expect("serialize indexed");
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    for c in controls::CONTROLS {
        *counts.entry(c.section.label().to_string()).or_default() += 1;
    }
    let root = serde_json::json!({
        "_meta": {
            "source": "LightCraft develop controls",
            "upstream": "https://github.com/storytold/lightcraft",
            "commit": UPSTREAM_SHA,
            "license": "MIT OR Apache-2.0",
            "attribution": "Control specs generated from lightcraft-develop crates/develop/src/controls.rs (Copyright (c) 2026 ArtCraft Team and the LightCraft contributors), MIT OR Apache-2.0.",
            "generated_by": "crates/rn-grade-spike --controls",
            "control_count": controls::CONTROLS.len(),
            "indexed_template_count": controls::INDEXED.len(),
            "section_counts": counts,
        },
        "controls": controls_json,
        "indexed": indexed_json,
    });
    std::fs::write(
        path,
        serde_json::to_string_pretty(&root).expect("pretty json"),
    )
    .expect("write controls json");
    println!(
        "wrote {} ({} controls, {} indexed templates)",
        path.display(),
        controls::CONTROLS.len(),
        controls::INDEXED.len()
    );
    for (section, n) in counts {
        println!("  {section}: {n}");
    }
}

fn decode_png(path: &Path) -> (lightcraft_codecs::Decoded, Rgb32f) {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let decoded = decode(&bytes, DecodeOptions::default())
        .unwrap_or_else(|e| panic!("decode {}: {e}", path.display()));
    let working = decoded.to_working();
    (decoded, working)
}

fn render_cpu(
    src: &Rgb32f,
    info: &SourceInfo,
    s: &DevelopSettings,
    req: &RenderRequest,
) -> Rendered {
    lightcraft_pipeline::render(src, info, s, req)
}

fn render_gpu(
    src: &Arc<Rgb32f>,
    info: &SourceInfo,
    s: &DevelopSettings,
    req: &RenderRequest,
) -> Result<Rendered, String> {
    lightcraft_gpu::try_render(src, info, s, req, None).map_err(|f| format!("{f:?}"))
}

fn png_bytes(img: &Rgba8) -> Vec<u8> {
    encode_png(&EncodeImage::rgba8(img), &EncodeMeta::default()).expect("encode png")
}

fn compare(a: &Rgba8, b: &Rgba8) -> (u32, usize, usize) {
    assert_eq!(a.width, b.width);
    assert_eq!(a.height, b.height);
    let mut max = 0u32;
    let mut over1 = 0usize;
    let mut differing = 0usize;
    for (pa, pb) in a.data.iter().zip(&b.data) {
        let mut any = false;
        for c in 0..3 {
            let d = (pa[c] as i32 - pb[c] as i32).unsigned_abs();
            if d > 0 {
                any = true;
            }
            if d > max {
                max = d;
            }
            if d > 1 {
                over1 += 1;
            }
        }
        if any {
            differing += 1;
        }
    }
    (max, over1, differing)
}

fn mean_rgb(img: &Rgba8) -> [f64; 3] {
    let n = img.data.len().max(1) as f64;
    let mut sum = [0.0f64; 3];
    for p in &img.data {
        for c in 0..3 {
            sum[c] += p[c] as f64;
        }
    }
    [sum[0] / n, sum[1] / n, sum[2] / n]
}

fn luma(m: [f64; 3]) -> f64 {
    0.2126 * m[0] + 0.7152 * m[1] + 0.0722 * m[2]
}

fn mean_abs_diff(a: &Rgba8, b: &Rgba8) -> f64 {
    let n = a.data.len().max(1) as f64;
    let sum: f64 = a
        .data
        .iter()
        .zip(&b.data)
        .map(|(p, q)| {
            (0..3)
                .map(|c| (p[c] as i32 - q[c] as i32).abs() as f64)
                .sum::<f64>()
                / 3.0
        })
        .sum();
    sum / n
}

fn identity_section(cycles: &Path, eevee: &Path, frame1: &Path, info: &SourceInfo, out: &Path) {
    println!("-- c) identity: default settings reproduce 8-bit PNG --");
    let s = DevelopSettings::default();
    println!("default process: {:?}", s.process);
    for path in [cycles, eevee, frame1] {
        if !path.exists() {
            println!("missing fixture {}", path.display());
            continue;
        }
        let (decoded, working) = decode_png(path);
        let baseline = decoded.to_srgb8();
        let (w, h) = (working.width, working.height);
        let req = RenderRequest::exact(w, h);
        let cpu = render_cpu(&working, info, &s, &req).image;
        let (max, over1, differing) = compare(&baseline, &cpu);
        let arc = Arc::new(working.clone());
        let gpu_res = render_gpu(&arc, info, &s, &req);
        let gpu_text = match &gpu_res {
            Ok(r) => {
                let (gmax, gover1, gdiff) = compare(&baseline, &r.image);
                format!("max diff {gmax}, >1: {gover1}, differing pixels {gdiff}")
            }
            Err(e) => format!("unavailable/failed: {e}"),
        };
        // Encode the CPU render back to PNG and decode it again: full PNG round trip.
        let png = png_bytes(&cpu);
        let redecoded = decode(&png, DecodeOptions::default())
            .expect("decode rendered png")
            .to_srgb8();
        let (rt_max, rt_over1, rt_diff) = compare(&baseline, &redecoded);
        println!(
            "{} ({}x{}, {}): input bits {}, float={}, space {:?}",
            path.file_name().unwrap_or_default().to_string_lossy(),
            w,
            h,
            std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
            decoded.bit_depth,
            decoded.float,
            decoded.space
        );
        println!("  CPU vs decoded sRGB: max diff {max}/255, channels >1: {over1}, differing pixels {differing}/{w}x{h}");
        println!("  GPU vs decoded sRGB: {gpu_text}");
        println!("  CPU encode PNG -> decode vs input: max diff {rt_max}, >1: {rt_over1}, differing pixels {rt_diff}");
        if path
            .file_name()
            .is_some_and(|n| n == "frame_0001.png" && w >= 512)
        {
            let small = downscale_rgba(&cpu, 512);
            std::fs::write(out.join("identity-1080p-cpu-512.png"), png_bytes(&small)).ok();
        }
    }
    println!();
}

fn png_cpu_gpu_section(
    frame1: &Path,
    frame2: &Path,
    frame4k: &Path,
    info: &SourceInfo,
    out: &Path,
) {
    println!("-- a) Render Night PNG through upstream pipeline: CPU vs wgpu GPU --");
    let s = DevelopSettings::default();

    for path in [frame1, frame2, frame4k] {
        if !path.exists() {
            println!("missing fixture {}", path.display());
            continue;
        }
        let t0 = Instant::now();
        let (_, working) = decode_png(path);
        let decode_ms = t0.elapsed().as_secs_f64() * 1e3;
        let (w, h) = (working.width, working.height);
        let req = RenderRequest::exact(w, h);
        let arc = Arc::new(working);

        // CPU timing: one warm-up then 3 timed renders
        let _ = render_cpu(&arc, info, &s, &req);
        let mut cpu_ms = Vec::new();
        let mut cpu_img = None;
        for _ in 0..3 {
            let t = Instant::now();
            let r = render_cpu(&arc, info, &s, &req);
            cpu_ms.push(t.elapsed().as_secs_f64() * 1e3);
            cpu_img = Some(r.image);
        }
        let cpu_img = cpu_img.unwrap();

        // GPU: first render includes device + shader setup
        let gpu_cold = Instant::now();
        let first = render_gpu(&arc, info, &s, &req);
        let gpu_cold_ms = gpu_cold.elapsed().as_secs_f64() * 1e3;
        match first {
            Ok(r0) => {
                let mut gpu_ms = Vec::new();
                let mut gpu_img = r0.image;
                for _ in 0..3 {
                    let t = Instant::now();
                    match render_gpu(&arc, info, &s, &req) {
                        Ok(r) => {
                            gpu_ms.push(t.elapsed().as_secs_f64() * 1e3);
                            gpu_img = r.image;
                        }
                        Err(e) => {
                            println!("GPU failed after warmup: {e}");
                            break;
                        }
                    }
                }
                let (max, over1, differing) = compare(&cpu_img, &gpu_img);
                println!(
                    "{} ({}x{}): decode {decode_ms:.1} ms; CPU render {:?} ms; GPU cold {gpu_cold_ms:.1} ms, warm {:?} ms",
                    path.file_name().unwrap_or_default().to_string_lossy(),
                    w,
                    h,
                    round3(&cpu_ms),
                    round3(&gpu_ms)
                );
                println!("  CPU vs GPU: max diff {max}/255, channels >1: {over1}, differing pixels {differing}/{}", w * h);
                if w >= 512 {
                    let small = downscale_rgba(&gpu_img, 512);
                    std::fs::write(out.join("graded-1080p-gpu-512.png"), png_bytes(&small)).ok();
                }
            }
            Err(e) => {
                println!(
                    "{} ({}x{}): decode {decode_ms:.1} ms; CPU render {:?} ms; GPU failed after {gpu_cold_ms:.1} ms: {e}",
                    path.file_name().unwrap_or_default().to_string_lossy(),
                    w,
                    h,
                    round3(&cpu_ms)
                );
            }
        }
    }

    // A real grade (LightCraft's own look) on 1080p, CPU vs GPU
    if frame1.exists() {
        let (_, working) = decode_png(frame1);
        let (w, h) = (working.width, working.height);
        let req = RenderRequest::exact(w, h);
        let arc = Arc::new(working);
        let mut graded = DevelopSettings::default();
        for (id, v) in [
            ("light.contrast", 20.0),
            ("light.highlights", -35.0),
            ("light.shadows", 30.0),
            ("color.vibrance", 25.0),
            ("effects.clarity", 20.0),
            ("effects.dehaze", 15.0),
            ("grain.amount", 30.0),
        ] {
            assert!(controls::set(&mut graded, id, v), "{id}");
        }
        let t = Instant::now();
        let cpu = render_cpu(&arc, &SourceInfo::default(), &graded, &req);
        let cpu_ms = t.elapsed().as_secs_f64() * 1e3;
        let t = Instant::now();
        let gpu = render_gpu(&arc, &SourceInfo::default(), &graded, &req);
        let gpu_ms = t.elapsed().as_secs_f64() * 1e3;
        match gpu {
            Ok(g) => {
                let (max, over1, differing) = compare(&cpu.image, &g.image);
                println!("graded 1080p (contrast+20, highlights-35, shadows+30, vibrance+25, clarity+20, dehaze+15, grain 30): CPU {cpu_ms:.1} ms, GPU {gpu_ms:.1} ms, max diff {max}/255, >1: {over1}, differing pixels {differing}");
                let small = downscale_rgba(&g.image, 512);
                std::fs::write(out.join("graded-real-1080p-512.png"), png_bytes(&small)).ok();
            }
            Err(e) => println!("graded 1080p: CPU {cpu_ms:.1} ms, GPU failed: {e}"),
        }
    }
    println!();
}

fn round3(v: &[f64]) -> Vec<f64> {
    v.iter().map(|x| (x * 10.0).round() / 10.0).collect()
}

fn downscale_rgba(img: &Rgba8, max_w: usize) -> Rgba8 {
    if img.width <= max_w {
        return img.clone();
    }
    let scale = img.width as f64 / max_w as f64;
    let w = max_w;
    let h = ((img.height as f64) / scale).round().max(1.0) as usize;
    let mut out = Rgba8::new(w, h);
    for y in 0..h {
        let sy = ((y as f64 + 0.5) * scale).min(img.height as f64 - 1.0) as usize;
        for x in 0..w {
            let sx = ((x as f64 + 0.5) * scale).min(img.width as f64 - 1.0) as usize;
            out.data[y * w + x] = img.data[sy * img.width + sx];
        }
    }
    out
}

fn scene_linear_section(info: &SourceInfo) {
    println!("-- b2) scene-linear vs display-referred input --");
    let values = [0.0f32, 0.18, 0.5, 1.0, 2.0, 4.0];
    let patch = 32usize;
    let width = values.len() * patch;
    let height = 16usize;
    let src = Rgb32f::from_fn(width, height, |x, _| {
        let v = values[x / patch];
        [v, v, v]
    });
    let req = RenderRequest::exact(width, height);
    let sample = |img: &Rgba8| -> Vec<u8> {
        values
            .iter()
            .enumerate()
            .map(|(i, _)| img.data[(height / 2) * width + i * patch + patch / 2][0])
            .collect()
    };
    let line = |label: &str, s: &DevelopSettings, info: &SourceInfo| {
        let r = render_cpu(&src, info, s, &req);
        println!(
            "  {label}: input {:?} -> 8-bit sRGB {:?}",
            values,
            sample(&r.image)
        );
    };
    let mut def = DevelopSettings::default();
    line("default (raw=false, display-referred source)", &def, info);
    let mut raw_info = info.clone();
    raw_info.raw = true;
    line("default (raw=true, camera-referred)", &def, &raw_info);
    let mut exp_up = DevelopSettings::default();
    controls::set(&mut exp_up, "light.exposure", 1.0);
    line("exposure +1 EV (raw=false, V22+ shoulder)", &exp_up, info);
    line("exposure +1 EV (raw=true)", &exp_up, &raw_info);
    let mut exp_dn = DevelopSettings::default();
    controls::set(&mut exp_dn, "light.exposure", -2.0);
    line("exposure -2 EV (raw=false)", &exp_dn, info);
    // 18% grey through a normal 8-bit PNG path vs direct linear path
    let _ = &mut def;
    println!();
}

fn exr_section(path: &Path, info: &SourceInfo, out: &Path) {
    println!("-- b) EXR handling --");
    if !path.exists() {
        println!("missing EXR fixture {}", path.display());
        return;
    }
    let bytes = std::fs::read(path).expect("read exr");
    println!(
        "EXR fixture: {} bytes, header starts {:?}",
        bytes.len(),
        &bytes[..4]
    );
    println!(
        "lightcraft_codecs::sniff: {:?}",
        lightcraft_codecs::sniff(&bytes)
    );
    match decode(&bytes, DecodeOptions::default()) {
        Ok(d) => println!(
            "lightcraft_codecs::decode: Ok({:?}, {}x{})",
            d.format, d.width, d.height
        ),
        Err(e) => println!("lightcraft_codecs::decode: Err({e})"),
    }

    // Read with the `exr` crate (the same crate craft-image-codecs enables by default).
    let meta = match exr::prelude::MetaData::read_from_file(path, false) {
        Ok(m) => m,
        Err(e) => {
            println!("exr metadata error: {e:?}");
            return;
        }
    };
    if let Some(h) = meta.headers.first() {
        println!(
            "exr header: size {}x{}, compression {:?}, channels {:?}, chromaticities {:?}",
            h.layer_size.width(),
            h.layer_size.height(),
            h.compression,
            h.channels
                .list
                .iter()
                .map(|c| c.name.clone())
                .collect::<Vec<_>>(),
            h.shared_attributes.chromaticities
        );
    }
    use exr::prelude::{ReadChannels as _, ReadLayers as _};
    let image = match exr::prelude::read()
        .no_deep_data()
        .largest_resolution_level()
        .all_channels()
        .all_layers()
        .all_attributes()
        .from_file(path)
    {
        Ok(i) => i,
        Err(e) => {
            println!("exr read error: {e:?}");
            return;
        }
    };
    let layer = match image.layer_data.first() {
        Some(l) => l,
        None => {
            println!("exr has no layers");
            return;
        }
    };
    let (w, h) = (layer.size.width(), layer.size.height());
    let n = w * h;
    let mut rgb_lin = vec![[0.0f32; 3]; n];
    let mut channels_seen = Vec::new();
    for ch in &layer.channel_data.list {
        channels_seen.push(ch.name.clone());
        let name = ch.name.to_string();
        let idx = match name.as_str() {
            "R" | "r" => 0,
            "G" | "g" => 1,
            "B" | "b" => 2,
            _ => continue,
        };
        for (i, v) in ch.sample_data.values_as_f32().enumerate().take(n) {
            rgb_lin[i][idx] = v;
        }
    }
    let mut mn = f32::INFINITY;
    let mut mx = f32::NEG_INFINITY;
    let mut sum = 0.0f64;
    let mut nonfinite = 0usize;
    for p in &rgb_lin {
        for &v in p {
            if !v.is_finite() {
                nonfinite += 1;
                continue;
            }
            mn = mn.min(v);
            mx = mx.max(v);
            sum += v as f64;
        }
    }
    let mean = sum / (n as f64 * 3.0);
    println!("exr read: {w}x{h}, channels {channels_seen:?}, linear RGB min {mn:.4}, max {mx:.4}, mean {mean:.4}, non-finite {nonfinite}");

    // Scene-linear EXR from Blender is linear Rec.709 (sRGB primaries), D65. Convert to the
    // pipeline working space (linear Rec.2020 D65).
    let to_working = lightcraft_color::SRGB.to_space(&lightcraft_color::REC2020);
    let working = Rgb32f {
        width: w,
        height: h,
        data: rgb_lin.iter().map(|p| to_working.apply_f32(*p)).collect(),
    };
    let arc = Arc::new(working);
    let req = RenderRequest::exact(w, h);
    let def = DevelopSettings::default();
    let t = Instant::now();
    let cpu = render_cpu(&arc, info, &def, &req);
    let cpu_ms = t.elapsed().as_secs_f64() * 1e3;
    let t = Instant::now();
    let gpu = render_gpu(&arc, info, &def, &req);
    let gpu_ms = t.elapsed().as_secs_f64() * 1e3;
    match gpu {
        Ok(g) => {
            let (max, over1, diff) = compare(&cpu.image, &g.image);
            println!("exr default render {w}x{h}: CPU {cpu_ms:.1} ms, GPU {gpu_ms:.1} ms, CPU/GPU max diff {max}/255, >1: {over1}, differing pixels {diff}");
        }
        Err(e) => println!("exr default render: CPU {cpu_ms:.1} ms, GPU failed: {e}"),
    }
    let mut graded = DevelopSettings::default();
    controls::set(&mut graded, "light.exposure", 0.5);
    controls::set(&mut graded, "light.contrast", 15.0);
    controls::set(&mut graded, "color.vibrance", 20.0);
    let t = Instant::now();
    let g = render_cpu(&arc, info, &graded, &req);
    println!(
        "exr graded render (exposure +0.5, contrast +15, vibrance +20): CPU {:.1} ms ({}x{})",
        t.elapsed().as_secs_f64() * 1e3,
        w,
        h
    );
    let small = downscale_rgba(&g.image, 960);
    std::fs::write(
        out.join("exr-default-960.png"),
        png_bytes(&downscale_rgba(&cpu.image, 960)),
    )
    .ok();
    std::fs::write(out.join("exr-graded-960.png"), png_bytes(&small)).ok();
    println!();
}

fn temporal_frame(w: usize, h: usize, frame: u32) -> Rgb32f {
    Rgb32f::from_fn(w, h, |x, y| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;
        // Static scene: sky gradient, a warm sun, dark hills and a few colour patches.
        let mut c = [
            0.03 + 0.25 * v + 0.05 * u,
            0.05 + 0.35 * v + 0.03 * u,
            0.10 + 0.55 * v,
        ];
        let dx = u - 0.72;
        let dy = v - 0.25;
        if dx * dx + dy * dy < 0.012 {
            c = [0.85, 0.55, 0.22];
        }
        if v > 0.72 + 0.05 * (u * 9.0).sin() {
            c = [
                0.02 + 0.03 * (u * 7.0).cos(),
                0.04 + 0.02 * (u * 5.0).sin(),
                0.025,
            ];
        }
        if (0.12..0.30).contains(&u) && (0.55..0.68).contains(&v) {
            c = [0.45, 0.10, 0.10];
        }
        if (0.40..0.56).contains(&u) && (0.55..0.68).contains(&v) {
            c = [0.10, 0.38, 0.12];
        }
        if (0.66..0.84).contains(&u) && (0.55..0.68).contains(&v) {
            c = [0.12, 0.16, 0.42];
        }
        if (0.82..0.94).contains(&u) && (0.08..0.18).contains(&v) {
            c = [0.62, 0.60, 0.56];
        }
        // Slight per-frame sensor noise: uniform +/- 0.004 in linear light (~0.5..1 level at mid grey).
        let noise = hash_noise(x as u32, y as u32, frame) * 0.008 - 0.004;
        [c[0] + noise, c[1] + noise * 0.8, c[2] + noise * 1.1]
    })
}

fn hash_noise(x: u32, y: u32, frame: u32) -> f32 {
    let mut v = x
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add(y.wrapping_mul(0x85EB_CA6B))
        .wrapping_add(frame.wrapping_mul(0xC2B2_AE35));
    v ^= v >> 15;
    v = v.wrapping_mul(0x2C1B_3C6D);
    v ^= v >> 12;
    v = v.wrapping_mul(0x297A_2D39);
    v ^= v >> 15;
    (v & 0xFFFF) as f32 / 65535.0
}

fn drift_stats(means: &[[f64; 3]]) -> (f64, f64, f64) {
    // Returns (max adjacent luma drift, max adjacent channel drift, max range of luma) in 8-bit levels.
    let lumas: Vec<f64> = means.iter().map(|m| luma(*m)).collect();
    let mut adj_luma = 0.0f64;
    let mut adj_chan = 0.0f64;
    for i in 1..means.len() {
        adj_luma = adj_luma.max((lumas[i] - lumas[i - 1]).abs());
        for c in 0..3 {
            adj_chan = adj_chan.max((means[i][c] - means[i - 1][c]).abs());
        }
    }
    let min = lumas.iter().cloned().fold(f64::INFINITY, f64::min);
    let max = lumas.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    (adj_luma, adj_chan, max - min)
}

fn temporal_section(info: &SourceInfo, out: &Path) {
    println!("-- d) temporal stability audit: 24 consecutive noisy static frames --");
    let (w, h) = (480usize, 320usize);
    let frames: Vec<Rgb32f> = (0..24).map(|f| temporal_frame(w, h, f as u32)).collect();
    let req = RenderRequest::exact(w, h);
    println!("frames: {w}x{h}, 24 frames, static scene + per-frame linear noise +/-0.004");

    let stages: [(&str, Vec<(&str, f64)>); 5] = [
        ("default (no image analysis)", vec![]),
        (
            "dehaze +50 (per-frame airlight estimate)",
            vec![("effects.dehaze", 50.0)],
        ),
        (
            "highlights -50 (V18+ per-frame tonal range)",
            vec![("light.highlights", -50.0)],
        ),
        (
            "NR color 50 + luminance 50 (per-frame noise fit)",
            vec![("detail.nrColor", 50.0), ("detail.nrLuminance", 50.0)],
        ),
        (
            "clarity +40 + texture +20 (local spatial only)",
            vec![("effects.clarity", 40.0), ("effects.texture", 20.0)],
        ),
    ];

    for (name, settings) in &stages {
        let mut s = DevelopSettings::default();
        for (id, v) in settings {
            assert!(controls::set(&mut s, id, *v), "{id}");
        }
        let mut means = Vec::new();
        let mut first: Option<Rgba8> = None;
        let mut last = None;
        let mut prev: Option<Rgba8> = None;
        let mut adj_pixel = Vec::new();
        for (i, frame) in frames.iter().enumerate() {
            let r = render_cpu(frame, info, &s, &req);
            means.push(mean_rgb(&r.image));
            if let Some(p) = &prev {
                adj_pixel.push(mean_abs_diff(p, &r.image));
            }
            prev = Some(r.image.clone());
            if i == 0 {
                first = Some(r.image.clone());
            }
            if i == 23 {
                last = Some(r.image);
            }
        }
        let (adj_luma, adj_chan, range_luma) = drift_stats(&means);
        let (pix_max, pix_over1, pix_diff) =
            compare(first.as_ref().unwrap(), last.as_ref().unwrap());
        let adj_mean = adj_pixel.iter().sum::<f64>() / adj_pixel.len().max(1) as f64;
        println!(
            "  {name}: max adjacent luma drift {adj_luma:.3} levels, max adjacent channel drift {adj_chan:.3}, luma range {range_luma:.3}, mean per-pixel adjacent drift {adj_mean:.3} levels, frame0-vs-frame23 max pixel diff {pix_max} (>1: {pix_over1}, differing {pix_diff})"
        );
        if name.starts_with("dehaze") {
            std::fs::write(
                out.join("temporal-dehaze-frame0.png"),
                png_bytes(first.as_ref().unwrap()),
            )
            .ok();
        }
    }

    // Auto WB and Auto tone: measure both the chosen parameters and the graded output per frame.
    let mut wb_temp = Vec::new();
    let mut wb_tint = Vec::new();
    let mut tone_exp = Vec::new();
    let mut tone_contrast = Vec::new();
    let mut tone_highlights = Vec::new();
    let mut tone_shadows = Vec::new();
    let mut bw_mix = Vec::new();
    let mut auto_means = Vec::new();
    let mut auto_first = None;
    let mut auto_last = None;
    let base = DevelopSettings::default();
    let mut frozen_auto_means = Vec::new();
    let frozen_auto = auto_fix(&frames[0], info, &base);
    for (i, frame) in frames.iter().enumerate() {
        let r = render_cpu(frame, info, &frozen_auto, &req);
        frozen_auto_means.push(mean_rgb(&r.image));
        let (t, ti) = auto_wb(frame, info);
        wb_temp.push(t);
        wb_tint.push(ti);
        let tone = auto_tone(frame, info, &base);
        tone_exp.push(tone.exposure);
        tone_contrast.push(tone.contrast);
        tone_highlights.push(tone.highlights);
        tone_shadows.push(tone.shadows);
        bw_mix.push(auto_bw_mix(frame, info, &base));
        let fixed = auto_fix(frame, info, &base);
        let r = render_cpu(frame, info, &fixed, &req);
        auto_means.push(mean_rgb(&r.image));
        if i == 0 {
            auto_first = Some(r.image.clone());
        }
        if i == 23 {
            auto_last = Some(r.image);
        }
    }
    let span = |v: &[f64]| {
        v.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
            - v.iter().cloned().fold(f64::INFINITY, f64::min)
    };
    let (adj_luma, adj_chan, range_luma) = drift_stats(&auto_means);
    let (pix_max, pix_over1, pix_diff) =
        compare(auto_first.as_ref().unwrap(), auto_last.as_ref().unwrap());
    println!(
        "  Auto WB per frame: temp range {:.2} K (min {:.1}, max {:.1}), tint range {:.3}",
        span(&wb_temp),
        wb_temp.iter().cloned().fold(f64::INFINITY, f64::min),
        wb_temp.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        span(&wb_tint)
    );
    println!(
        "  Auto tone per frame: exposure range {:.4} EV, contrast range {:.2}, highlights range {:.2}, shadows range {:.2}; auto BW mix max range {:.2}",
        span(&tone_exp),
        span(&tone_contrast),
        span(&tone_highlights),
        span(&tone_shadows),
        (0..8).map(|b| span(&bw_mix.iter().map(|m| m[b]).collect::<Vec<_>>())).fold(0.0f64, f64::max)
    );
    println!(
        "  Auto Fix per frame (WB+tone applied): max adjacent luma drift {adj_luma:.3} levels, max adjacent channel drift {adj_chan:.3}, luma range {range_luma:.3}, frame0-vs-frame23 max pixel diff {pix_max} (>1: {pix_over1}, differing {pix_diff})"
    );
    let (f_luma, f_chan, f_range) = drift_stats(&frozen_auto_means);
    println!(
        "  Auto Fix frozen from frame 0 (applied to all 24): max adjacent luma drift {f_luma:.3} levels, max adjacent channel drift {f_chan:.3}, luma range {f_range:.3}"
    );
    std::fs::write(
        out.join("temporal-autofix-frame0.png"),
        png_bytes(auto_first.as_ref().unwrap()),
    )
    .ok();
    println!();
}

fn grain_section(info: &SourceInfo, out: &Path) {
    println!("-- e) film grain seeding --");
    let (w, h) = (320usize, 240usize);
    let src = Arc::new(temporal_frame(w, h, 0));
    let req = RenderRequest::exact(w, h);
    let mut s0 = DevelopSettings::default();
    controls::set(&mut s0, "grain.amount", 100.0);
    controls::set(&mut s0, "grain.size", 25.0);
    controls::set(&mut s0, "grain.roughness", 50.0);
    s0.grain.seed = 0;
    let mut s1 = s0.clone();
    s1.grain.seed = 1;

    let a = render_cpu(&src, info, &s0, &req).image;
    let b = render_cpu(&src, info, &s0, &req).image;
    let c = render_cpu(&src, info, &s1, &req).image;
    let same = a.data == b.data;
    let (max01, over01, diff01) = compare(&a, &c);
    let diffuse = |x: &Rgba8, y: &Rgba8| -> f64 {
        let n = x.data.len() as f64;
        let sum: f64 = x
            .data
            .iter()
            .zip(&y.data)
            .map(|(p, q)| {
                (0..3)
                    .map(|i| (p[i] as i32 - q[i] as i32).abs() as f64)
                    .sum::<f64>()
                    / 3.0
            })
            .sum();
        sum / n
    };
    println!(
        "default grain.seed = {}",
        DevelopSettings::default().grain.seed
    );
    println!("seed 0 rendered twice: byte-identical = {same}");
    println!("seed 0 vs seed 1: max pixel diff {max01}, channels >1: {over01}, differing pixels {diff01}, mean abs diff {:.3} levels", diffuse(&a, &c));
    // A different image with the same seed: the grain field is independent of image content.
    let other = Arc::new(temporal_frame(w, h, 7));
    let d = render_cpu(&other, info, &s1, &req).image;
    // GPU grain with seed 0 and seed 1 must match CPU within 1/255.
    for (label, s) in [("seed 0", &s0), ("seed 1", &s1)] {
        let cpu = render_cpu(&src, info, s, &req).image;
        match render_gpu(&src, info, s, &req) {
            Ok(g) => {
                let (max, over1, diff) = compare(&cpu, &g.image);
                println!("GPU grain {label} vs CPU: max pixel diff {max}/255, channels >1: {over1}, differing pixels {diff}");
            }
            Err(e) => println!("GPU grain {label}: unavailable/failed: {e}"),
        }
    }
    let _ = d;
    std::fs::write(out.join("grain-seed0.png"), png_bytes(&a)).ok();
    std::fs::write(out.join("grain-seed1.png"), png_bytes(&c)).ok();
    println!();
}

fn fallback_section(frame1: &Path, info: &SourceInfo) {
    println!("-- f) CPU fallback (GPU disabled) --");
    if !frame1.exists() {
        println!("missing fixture {}", frame1.display());
        return;
    }
    let (_, working) = decode_png(frame1);
    let arc = Arc::new(working);
    let req = RenderRequest::fit(1280, 720);
    let s = DevelopSettings::default();
    // In-process switch, the same gate the app's GPU preference uses.
    lightcraft_gpu::set_enabled(false);
    println!(
        "after set_enabled(false): available={}, unavailable_reason={:?}, enabled={}",
        lightcraft_gpu::available(),
        lightcraft_gpu::unavailable_reason(),
        lightcraft_gpu::enabled()
    );
    match render_gpu(&arc, info, &s, &req) {
        Ok(_) => println!("gpu::try_render unexpectedly returned an image"),
        Err(e) => println!("gpu::try_render fallback: {e}"),
    }
    let t = Instant::now();
    let r = render_cpu(&arc, info, &s, &req);
    println!(
        "CPU fallback render 1280x720: {:.1} ms, {}x{}",
        t.elapsed().as_secs_f64() * 1e3,
        r.image.width,
        r.image.height
    );
    lightcraft_gpu::set_enabled(true);
    println!(
        "restored set_enabled(true): available={}, unavailable_reason={:?}",
        lightcraft_gpu::available(),
        lightcraft_gpu::unavailable_reason()
    );
    println!();
}
