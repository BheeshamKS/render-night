//! Auto device benchmark and cache per resolution.

use std::sync::Mutex;

use lightcraft_develop::DevelopSettings;
use lightcraft_raster::Rgb32f;
use rn_grade::{
    clear_device_cache, device_decision, device_decisions, render_working, set_gpu_enabled,
    DevicePreference, DeviceUsed, RenderOptions,
};

static GPU_LOCK: Mutex<()> = Mutex::new(());

fn graded() -> DevelopSettings {
    let mut s = DevelopSettings::default();
    assert!(lightcraft_develop::controls::set(
        &mut s,
        "light.exposure",
        0.4
    ));
    assert!(lightcraft_develop::controls::set(
        &mut s,
        "light.contrast",
        15.0
    ));
    s
}

fn source(w: usize, h: usize) -> Rgb32f {
    Rgb32f::from_fn(w, h, |x, y| {
        [
            0.1 + 0.7 * x as f32 / w as f32,
            0.15 + 0.6 * y as f32 / h as f32,
            0.25 + 0.4 * (x + y) as f32 / (w + h) as f32,
        ]
    })
}

fn cpu_reference(src: &Rgb32f) -> Vec<[u8; 4]> {
    let info = lightcraft_pipeline::SourceInfo::default();
    let opts = RenderOptions {
        device: DevicePreference::Cpu,
        ..RenderOptions::default()
    };
    render_working(src, &info, &graded(), &opts)
        .expect("CPU reference")
        .image
        .data
}

#[test]
fn auto_picks_faster_device_and_caches_per_resolution() {
    let _guard = GPU_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_gpu_enabled(true);
    clear_device_cache();

    let info = lightcraft_pipeline::SourceInfo::default();
    let auto = RenderOptions {
        device: DevicePreference::Auto,
        ..RenderOptions::default()
    };
    let small = source(32, 24);
    let large = source(160, 120);

    let first_small = render_working(&small, &info, &graded(), &auto).expect("small auto");
    let decision_small = device_decision(32, 24).expect("small decision cached");
    assert_eq!(decision_small.device, first_small.device_used);
    assert!(decision_small.cpu_ms > 0.0);
    if first_small.device_used == DeviceUsed::Gpu {
        assert!(decision_small.gpu_ms.unwrap() < decision_small.cpu_ms);
    } else {
        assert!(
            decision_small.reason.is_some()
                || decision_small.cpu_ms <= decision_small.gpu_ms.unwrap_or(f64::INFINITY),
            "CPU chosen without being faster or a fallback: {decision_small:?}"
        );
        assert_eq!(first_small.fallback_reason, decision_small.reason);
    }

    // Second call uses the cache: same decision record, no re-benchmark.
    let second_small = render_working(&small, &info, &graded(), &auto).expect("small again");
    assert_eq!(second_small.device_used, first_small.device_used);
    assert_eq!(device_decision(32, 24), Some(decision_small.clone()));

    // A different pixel size gets its own decision.
    let first_large = render_working(&large, &info, &graded(), &auto).expect("large auto");
    let decision_large = device_decision(160, 120).expect("large decision cached");
    assert_eq!(decision_large.device, first_large.device_used);
    let cached = device_decisions();
    assert!(cached.iter().any(|((w, h), _)| (*w, *h) == (32, 24)));
    assert!(cached.iter().any(|((w, h), _)| (*w, *h) == (160, 120)));

    // Image matches the chosen device.
    if first_small.device_used == DeviceUsed::Cpu {
        assert_eq!(first_small.image.data, cpu_reference(&small));
    } else {
        let cpu = cpu_reference(&small);
        let max_diff = first_small
            .image
            .data
            .iter()
            .zip(&cpu)
            .flat_map(|(a, b)| (0..3).map(move |c| (a[c] as i32 - b[c] as i32).unsigned_abs()))
            .max()
            .unwrap_or(0);
        assert!(max_diff <= 1, "GPU/CPU max diff {max_diff}");
    }

    clear_device_cache();
    assert!(device_decision(32, 24).is_none());
}

#[test]
fn auto_reports_cpu_fallback_when_gpu_is_disabled_and_clears_cache() {
    let _guard = GPU_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    clear_device_cache();
    set_gpu_enabled(false);
    let info = lightcraft_pipeline::SourceInfo::default();
    let src = source(40, 30);
    let opts = RenderOptions {
        device: DevicePreference::Auto,
        ..RenderOptions::default()
    };
    let out = render_working(&src, &info, &graded(), &opts).expect("auto disabled");
    assert_eq!(out.device_used, DeviceUsed::Cpu);
    let reason = out.fallback_reason.expect("fallback reason");
    assert!(reason.contains("disabled"), "reason: {reason}");
    let decision = device_decision(40, 30).expect("decision cached");
    assert_eq!(decision.device, DeviceUsed::Cpu);
    assert!(decision.gpu_ms.is_none());
    assert_eq!(decision.reason.as_deref(), Some(reason.as_str()));

    // Re-enabling clears the cached decision; next Auto runs fresh.
    set_gpu_enabled(true);
    assert!(device_decision(40, 30).is_none());
}
