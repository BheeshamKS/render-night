# Quick Grade G4 Grade export evidence (2026-12-24)

`grade-export-e2e.py` on Xvfb: opens the Grade export modal, clicks
Add & Start, follows the `grade` job Active→Done, checks 24 PNG outputs, and
verifies source frame hashes are byte-identical. Logs and report:
`export-e2e.log`, `report.json`; screenshots in `screenshots/`.
Core/CLI: `crates/rn-core/tests/grade_job_test.rs` (8 tests),
`crates/rn-cli/tests/grade_cli_test.rs` (2 tests, includes real `kill -9`
resume).
