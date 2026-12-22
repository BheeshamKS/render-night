#![no_main]
// Fuzz the native Blender stdout parser. It must return an error, never panic.
use libfuzzer_sys::fuzz_target;
use rn_core::render::stdout_parser::parse_stdout_line;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = parse_stdout_line(text);
    }
});
