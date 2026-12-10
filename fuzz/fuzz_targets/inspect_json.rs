#![no_main]
// Fuzz the inspect JSON contract: a bad file must be an error, not a panic.
use libfuzzer_sys::fuzz_target;
use rn_core::schemas::inspect::InspectOutput;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = serde_json::from_str::<InspectOutput>(text);
    }
});
