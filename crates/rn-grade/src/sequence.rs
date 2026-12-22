//! Sequence-stable plan for Quick Grade (G1).
//!
//! LightCraft is a photo editor: several stages analyse the frame's content
//! and would therefore jitter from frame to frame on a video sequence (G0
//! audit). In sequence-stable mode the analysis runs once on a reference frame
//! and the result is frozen for the whole sequence.
//!
//! What is frozen in this skeleton (using existing upstream public API, no
//! upstream source change):
//! - Auto white balance (`WbMode::Auto`, which Auto Fix also sets): resolved
//!   from the reference frame to an explicit `Custom` white balance.
//! - Auto tone / Auto B&W mix values for the reference frame are recorded in
//!   the plan (upstream `develop.auto` already writes explicit settings, so
//!   they do not re-analyse per frame).
//!
//! TODO(patch-1, not merged upstream): the remaining per-frame analysis stages
//! cannot be frozen through the current public API: Dehaze airlight
//! (`pipeline::local::frame_airlight`), process V18+ Highlights/Shadows frame
//! range (`pipeline::hs_range::wanted`), noise-reduction noise model
//! (`pipeline::colour_noise`, `pipeline::black_noise`) and any content-based
//! mask heuristics. Upstream patch 1 adds a frozen-analysis render entry point
//! (see `docs/adr/grade-lightcraft.md` section 10, `third_party/lightcraft/PATCHES.md`).
//! Until that patch lands, those stages still recompute per frame.

use lightcraft_develop::{DevelopSettings, WbMode};
use lightcraft_pipeline::auto::{auto_bw_mix, auto_tone, auto_wb, AutoTone};
use lightcraft_pipeline::local::normalize_wb;
use lightcraft_pipeline::SourceInfo;
use lightcraft_raster::Rgb32f;

/// Analysis values frozen from a reference frame.
#[derive(Clone, Debug, PartialEq)]
pub struct SequenceStablePlan {
    /// Reference frame auto white balance: `(temp, tint)` from `pipeline::auto::auto_wb`.
    pub auto_wb: (f64, f64),
    /// Reference frame auto tone (exposure, contrast, highlights, shadows, whites, blacks,
    /// vibrancy, saturation).
    pub auto_tone: AutoTone,
    /// Reference frame auto B&W mix (8 bands).
    pub auto_bw_mix: [f64; 8],
    /// Where the analysis came from: `info.raw` and the reference size, for diagnostics.
    pub reference_raw: bool,
    pub reference_size: (usize, usize),
}

impl SequenceStablePlan {
    /// Analyse the reference frame once. Pass the same working-space source the
    /// renderer will use (for rendered frames: linear Rec.2020).
    pub fn from_reference(
        reference: &Rgb32f,
        info: &SourceInfo,
        settings: &DevelopSettings,
    ) -> Self {
        let positive = lightcraft_pipeline::negative::positive(reference, settings);
        let wb = auto_wb(&positive, info);
        let tone = auto_tone(&positive, info, settings);
        let bw = auto_bw_mix(&positive, info, settings);
        Self {
            auto_wb: wb,
            auto_tone: tone,
            auto_bw_mix: bw,
            reference_raw: info.raw,
            reference_size: (reference.width, reference.height),
        }
    }

    /// Resolve settings for one frame of the sequence.
    ///
    /// Replaces `WbMode::Auto` with the frozen reference white balance on the
    /// source's own scale (`Custom`), so the white balance matrix does not
    /// change from frame to frame.
    pub fn apply(&self, settings: &DevelopSettings, info: &SourceInfo) -> DevelopSettings {
        let mut out = settings.clone();
        if out.wb.mode == WbMode::Auto {
            normalize_wb(&mut out, info);
            out.wb.mode = WbMode::Custom;
            out.wb.temp = self.auto_wb.0.clamp(2000.0, 50000.0);
            out.wb.tint = self.auto_wb.1.clamp(-150.0, 150.0);
        }
        // TODO(patch-1): inject the frozen dehaze airlight, V18+ highlight/shadow
        // frame range and NR noise model here once upstream exposes a frozen plan.
        out
    }
}
