//! GradeSettings schema/migrations and sidecar named versions with A/B.

use lightcraft_develop::DevelopSettings;
use rn_grade::settings::{GradeSettings, GRADE_SCHEMA_VERSION};
use rn_grade::sidecar::{validate_version_name, AbSlot, GradeSidecar, GradeVersionFile};
use rn_grade::UPSTREAM_COMMIT;
use serde_json::{json, Value};
use tempfile::tempdir;

fn graded() -> DevelopSettings {
    let mut s = DevelopSettings::default();
    assert!(lightcraft_develop::controls::set(
        &mut s,
        "light.exposure",
        0.75
    ));
    assert!(lightcraft_develop::controls::set(
        &mut s,
        "light.contrast",
        22.0
    ));
    s
}

#[test]
fn grade_settings_round_trip_and_pin() {
    let grade = GradeSettings::from_develop(graded());
    assert_eq!(grade.schema_version, GRADE_SCHEMA_VERSION);
    assert_eq!(grade.upstream_commit, UPSTREAM_COMMIT);
    assert!(grade.upstream_commit_matches());

    let json = grade.to_json().expect("to_json");
    let value: Value = serde_json::from_str(&json).expect("json");
    assert_eq!(value["schema_version"], json!(1));
    assert_eq!(value["upstream_commit"], json!(UPSTREAM_COMMIT));
    assert!(value["settings"].is_object());

    let back = GradeSettings::from_json(json.as_bytes()).expect("from_json");
    assert_eq!(back, grade);
    assert_eq!(back.settings.light.exposure, 0.75);
    assert_eq!(back.settings.light.contrast, 22.0);
}

#[test]
fn grade_settings_file_round_trip() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("grade.rngrade");
    let grade = GradeSettings::from_develop(graded());
    grade.save(&path).expect("save");
    let loaded = GradeSettings::load(&path).expect("load");
    assert_eq!(loaded, grade);
}

#[test]
fn grade_settings_migrates_v0_bare_and_wrapper() {
    // v0 bare upstream settings object.
    let legacy = serde_json::to_value(graded()).expect("legacy value");
    let migrated = GradeSettings::from_json(legacy.to_string().as_bytes()).expect("migrate");
    assert_eq!(migrated.schema_version, GRADE_SCHEMA_VERSION);
    assert_eq!(migrated.upstream_commit, UPSTREAM_COMMIT);
    assert_eq!(migrated.settings, graded());

    // v0 wrapper without schema_version keeps its pin.
    let wrapper = json!({
        "upstream_commit": "legacy-pin-123",
        "settings": legacy,
    });
    let migrated =
        GradeSettings::from_json(wrapper.to_string().as_bytes()).expect("migrate wrapper");
    assert_eq!(migrated.schema_version, GRADE_SCHEMA_VERSION);
    assert_eq!(migrated.upstream_commit, "legacy-pin-123");
    assert_eq!(migrated.settings, graded());

    // Older files stored inside a sidecar slot migrate too.
    let slot = json!({
        "schema_version": 0,
        "settings": migrated.settings,
    });
    let migrated_slot = GradeSettings::from_value(slot).expect("slot migration");
    assert_eq!(migrated_slot.settings, graded());
}

#[test]
fn grade_settings_rejects_future_version_and_non_object() {
    let future = json!({
        "schema_version": 99,
        "upstream_commit": UPSTREAM_COMMIT,
        "settings": {},
    });
    let err = GradeSettings::from_json(future.to_string().as_bytes()).expect_err("future");
    assert!(err.to_string().contains("unsupported grade schema version"));
    assert!(GradeSettings::from_json(b"[]").is_err());
}

#[test]
fn sidecar_versions_and_ab_round_trip() {
    let dir = tempdir().expect("tempdir");
    let sidecar = GradeSidecar::new(dir.path());
    let a = GradeSettings::default();
    let b = GradeSettings::from_develop(graded());

    let v1 = sidecar.create_version(&a).expect("create v1");
    assert_eq!(v1.name, "v1");
    assert_eq!(v1.active, AbSlot::A);
    let path = dir.path().join(".rn-grade").join("v1.json");
    assert!(path.exists(), "sidecar path {}", path.display());

    let saved = sidecar
        .save_settings("v1", AbSlot::B, b.clone())
        .expect("save B");
    assert_eq!(saved.b, Some(b.clone()));
    assert_eq!(saved.active, AbSlot::A);
    let loaded = sidecar.load("v1").expect("load v1");
    assert_eq!(loaded.active_settings(), &a);
    assert_eq!(loaded.settings(AbSlot::B), Some(&b));

    let switched = sidecar.set_active("v1", AbSlot::B).expect("set active B");
    assert_eq!(switched.active, AbSlot::B);
    let loaded = sidecar.load("v1").expect("reload v1");
    assert_eq!(loaded.active_settings(), &b);

    let v2 = sidecar.create_version(&b).expect("create v2");
    assert_eq!(v2.name, "v2");
    assert_eq!(sidecar.list_versions().expect("list"), vec!["v1", "v2"]);
    assert_eq!(sidecar.next_version_name().expect("next"), "v3");

    let raw = std::fs::read_to_string(&path).expect("read sidecar");
    assert!(raw.contains("\"upstream_commit\""));
    assert!(raw.contains(UPSTREAM_COMMIT));
    assert!(raw.contains("\"active\": \"b\""));
}

#[test]
fn sidecar_migrates_legacy_v0_and_unversioned_ab() {
    let dir = tempdir().expect("tempdir");
    let sidecar = GradeSidecar::new(dir.path());
    let grade = GradeSettings::from_develop(graded());

    // Legacy v0 file: a bare grade/upstream settings JSON without schema_version.
    std::fs::create_dir_all(sidecar.dir()).expect("mkdir");
    let legacy_bare = serde_json::to_value(&grade.settings).expect("legacy value");
    std::fs::write(
        sidecar.dir().join("v1.json"),
        serde_json::to_string(&legacy_bare).expect("json"),
    )
    .expect("write");
    let loaded = sidecar.load("v1").expect("load legacy");
    assert_eq!(loaded.name, "v1");
    assert_eq!(loaded.active, AbSlot::A);
    assert_eq!(loaded.a.settings, grade.settings);
    assert_eq!(loaded.b, None);
    assert_eq!(loaded.upstream_commit, UPSTREAM_COMMIT);

    // Unversioned named file with A/B slots.
    let ab = json!({
        "a": serde_json::to_value(&grade).expect("a"),
        "b": serde_json::to_value(GradeSettings::default()).expect("b"),
        "active": "b",
    });
    std::fs::write(
        sidecar.dir().join("v2.json"),
        serde_json::to_string(&ab).expect("json"),
    )
    .expect("write");
    let loaded = sidecar.load("v2").expect("load ab");
    assert_eq!(loaded.active, AbSlot::B);
    assert_eq!(
        loaded.active_settings().settings,
        DevelopSettings::default()
    );
    assert_eq!(loaded.a.settings, grade.settings);
}

#[test]
fn sidecar_rejects_bad_names_and_future_versions() {
    let dir = tempdir().expect("tempdir");
    let sidecar = GradeSidecar::new(dir.path());
    for bad in ["", ".hidden", "../escape", "a/b", "a\\b", "v 1"] {
        assert!(validate_version_name(bad).is_err(), "accepted {bad:?}");
    }
    let future = json!({
        "schema_version": 99,
        "name": "v1",
        "upstream_commit": UPSTREAM_COMMIT,
        "a": GradeSettings::default(),
    });
    let err = GradeVersionFile::from_json("v1", future.to_string().as_bytes())
        .expect_err("future sidecar");
    assert!(err
        .to_string()
        .contains("unsupported sidecar schema version"));

    std::fs::create_dir_all(sidecar.dir()).expect("mkdir");
    assert!(sidecar
        .save_settings("bad/name", AbSlot::A, GradeSettings::default())
        .is_err());
    assert!(sidecar.set_active("missing", AbSlot::B).is_err());
}
