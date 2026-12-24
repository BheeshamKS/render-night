//! Preset files and `.rngrade` settings files.
//!
//! - `.lcpreset`: LightCraft's preset file (`format: "lightcraft.preset"`,
//!   `version: 1`, `presets: [...]`), plus the bare preset object and array
//!   forms upstream accepts. Applying a preset uses upstream
//!   `lightcraft_develop::presets::Preset::apply_on`, so partial settings and
//!   the 0..200 % amount behave like LightCraft.
//! - `.rngrade`: Render Night's grade file: a `GradeSettings` wrapper with the
//!   upstream commit pin, plus optional name. Import also accepts a bare
//!   `GradeSettings` or legacy v0 settings JSON.

use std::path::Path;

use lightcraft_develop::presets::Preset;
use lightcraft_develop::DevelopSettings;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{GradeError, GradeSettings, Result};

/// LightCraft `.lcpreset` format tag.
pub const LCPRESET_FORMAT: &str = "lightcraft.preset";
/// Render Night `.rngrade` format tag.
pub const RNGRADE_FORMAT: &str = "render-night.grade";
/// Current `.rngrade` wrapper version.
pub const RNGRADE_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct LcpresetFile {
    format: String,
    version: u32,
    presets: Vec<Preset>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct RngradeFile {
    format: String,
    version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    upstream_commit: String,
    grade: GradeSettings,
}

/// Parse a `.lcpreset` file (or the bare object / array forms) into presets.
///
/// Mirrors LightCraft engine's preset-file reader: wrapper, array, or single
/// preset; BOM tolerated; empty name/group filled in; builtin/favorite cleared.
pub fn parse_lcpreset(name: &str, bytes: &[u8]) -> Result<Vec<Preset>> {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Preset")
        .to_string();
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}');
    let value: Value = serde_json::from_str(text)
        .map_err(|e| GradeError::Preset(format!("not a preset file: {e}")))?;
    let mut list: Vec<Preset> = match &value {
        Value::Object(obj) if obj.contains_key("presets") => {
            let file: LcpresetFile = serde_json::from_value(value.clone())
                .map_err(|e| GradeError::Preset(e.to_string()))?;
            if file.format != LCPRESET_FORMAT {
                return Err(GradeError::Preset(format!(
                    "unknown preset format `{}`",
                    file.format
                )));
            }
            file.presets
        }
        Value::Array(_) => {
            serde_json::from_value(value.clone()).map_err(|e| GradeError::Preset(e.to_string()))?
        }
        _ => {
            let preset: Preset = serde_json::from_value(value.clone())
                .map_err(|e| GradeError::Preset(e.to_string()))?;
            vec![preset]
        }
    };
    if list.is_empty() {
        return Err(GradeError::Preset("preset file contains no presets".into()));
    }
    for preset in &mut list {
        if !preset.settings.is_object() {
            return Err(GradeError::Preset(format!(
                "preset `{}` has no settings object",
                preset.name
            )));
        }
        preset.builtin = false;
        preset.favorite = false;
        if preset.name.trim().is_empty() {
            preset.name = stem.clone();
        }
        if preset.group.trim().is_empty() {
            preset.group = "Imported Presets".to_string();
        }
    }
    Ok(list)
}

/// Serialize presets as a `.lcpreset` file (single preset per file or a list).
pub fn to_lcpreset(presets: &[Preset]) -> Result<String> {
    if presets.is_empty() {
        return Err(GradeError::Preset("no presets to export".into()));
    }
    let file = LcpresetFile {
        format: LCPRESET_FORMAT.to_string(),
        version: 1,
        presets: presets
            .iter()
            .map(|p| Preset {
                favorite: false,
                builtin: false,
                ..p.clone()
            })
            .collect(),
    };
    serde_json::to_string_pretty(&file).map_err(|e| GradeError::Preset(e.to_string()))
}

/// Read a `.lcpreset` file from disk.
pub fn import_lcpreset(path: &Path) -> Result<Vec<Preset>> {
    let bytes = std::fs::read(path)?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Preset");
    parse_lcpreset(name, &bytes)
}

/// Write a `.lcpreset` file to disk.
pub fn export_lcpreset(path: &Path, presets: &[Preset]) -> Result<()> {
    write_parent(path, to_lcpreset(presets)?.as_bytes())
}

/// Serialize a grade as a `.rngrade` file.
pub fn to_rngrade(grade: &GradeSettings, name: Option<&str>) -> Result<String> {
    grade.validate()?;
    let file = RngradeFile {
        format: RNGRADE_FORMAT.to_string(),
        version: RNGRADE_VERSION,
        name: name.map(str::to_string),
        upstream_commit: grade.upstream_commit.clone(),
        grade: grade.clone(),
    };
    serde_json::to_string_pretty(&file).map_err(|e| GradeError::Settings(e.to_string()))
}

/// Parse a `.rngrade` file. A file without the `.rngrade` wrapper is read as a
/// bare `GradeSettings` / legacy settings JSON.
pub fn parse_rngrade(bytes: &[u8]) -> Result<GradeSettings> {
    let value: Value =
        serde_json::from_slice(bytes).map_err(|e| GradeError::Settings(e.to_string()))?;
    if value.get("format").and_then(Value::as_str) == Some(RNGRADE_FORMAT) {
        let version = value.get("version").and_then(Value::as_u64).unwrap_or(0) as u32;
        if version > RNGRADE_VERSION {
            return Err(GradeError::Settings(format!(
                "unsupported .rngrade version {version} (this build reads up to {RNGRADE_VERSION})"
            )));
        }
        let grade_val = value
            .get("grade")
            .cloned()
            .ok_or_else(|| GradeError::Settings(".rngrade file has no grade object".into()))?;
        let mut grade = GradeSettings::from_value(grade_val)?;
        if let Some(pin) = value
            .get("upstream_commit")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
        {
            grade.upstream_commit = pin.to_string();
        }
        grade.validate()?;
        Ok(grade)
    } else {
        GradeSettings::from_value(value)
    }
}

/// Read a `.rngrade` (or settings JSON) file from disk.
pub fn import_rngrade(path: &Path) -> Result<GradeSettings> {
    let bytes = std::fs::read(path)?;
    parse_rngrade(&bytes)
}

/// Write a `.rngrade` file to disk.
pub fn export_rngrade(path: &Path, grade: &GradeSettings, name: Option<&str>) -> Result<()> {
    write_parent(path, to_rngrade(grade, name)?.as_bytes())
}

/// Build a preset from the full current settings, naming the selected groups.
pub fn preset_from_settings(
    id: &str,
    name: &str,
    group: &str,
    settings: &DevelopSettings,
    groups: &[lightcraft_develop::presets::SettingsGroup],
) -> Preset {
    Preset::from_settings(id, name, group, settings, groups)
}

/// Apply a preset to settings at `amount` (1.0 = 100 %, clamped at 0).
/// Uses the photo's current state as both current and original.
pub fn apply_preset(settings: &DevelopSettings, preset: &Preset, amount: f64) -> DevelopSettings {
    preset.apply(settings, amount)
}

/// Apply a preset to a `GradeSettings` wrapper in place.
pub fn apply_preset_to_grade(
    grade: &mut GradeSettings,
    preset: &Preset,
    amount: f64,
) -> Result<()> {
    if !amount.is_finite() {
        return Err(GradeError::Preset("preset amount must be finite".into()));
    }
    grade.settings = apply_preset(&grade.settings, preset, amount);
    grade.validate()?;
    Ok(())
}

fn write_parent(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)?;
    Ok(())
}
