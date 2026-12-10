#![no_main]
// Fuzz the custom frame range parser: errors are fine, panics are not.
use libfuzzer_sys::fuzz_target;
use rn_core::ranges::frame_range::parse_custom_range;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        if let Ok(frames) = parse_custom_range(text) {
            // A successful parse must be usable: bounded, sorted by the caller,
            // and never larger than the plain count of the expression implies.
            assert!(frames.len() < 1_000_000, "range parser produced a huge list");
        }
    }
});
