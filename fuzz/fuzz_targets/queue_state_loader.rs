#![no_main]
// Fuzz the queue-state loader and its migrations.
use libfuzzer_sys::fuzz_target;
use rn_core::persistence::queue_persistence::QueuePersistence;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = QueuePersistence::import_or_migrate_state(text);
    }
});
