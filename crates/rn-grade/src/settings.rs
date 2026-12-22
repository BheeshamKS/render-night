//! Versioned `GradeSettings` wrapper over LightCraft's `DevelopSettings`.
//!
//! On disk a grade is:
//!
//! ```json
//! {
//!   "schema_version": 1,
//!   "upstream_commit": "6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025",
//!   "settings": { ... upstream DevelopSettings ... }
//! }
//! ```
//!
//! Older files migrate on read: a v0 file is a bare upstream settings object
//! (or `{ "upstream_commit", "settings" }` without `schema_version`). Unknown
//! newer versions are rejected instead of being read with lost fields.

use std::path::Path;

use lightcraft_develop::DevelopSettings;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{GradeError, Result, UPSTREAM_COMMIT};

/// Current schema version of [`GradeSettings`].
pub const GRADE_SCHEMA_VERSION: u32 = 1;

pub(crate) fn default_schema_version() -> u32 {
    GRADE_SCHEMA_VERSION
}

pub(crate) fn default_upstream_commit() -> String {
    UPSTREAM_COMMIT.to_string()
}

fn develop_settings_schema(_gen: &mut schemars::gen::SchemaGenerator) -> schemars::schema::Schema {
    let metadata = schemars::schema::Metadata {
        title: Some("DevelopSettings".to_string()),
        description: Some(
            "LightCraft develop settings object. Editable control ids, ranges and defaults are in \
             docs/lightcraft-controls.json (generated from upstream controls)."
                .to_string(),
        ),
        ..Default::default()
    };
    schemars::schema::SchemaObject {
        metadata: Some(Box::new(metadata)),
        instance_type: Some(schemars::schema::InstanceType::Object.into()),
        ..Default::default()
    }
    .into()
}

/// Render Night grade settings: upstream develop settings plus schema version and pin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GradeSettings {
    /// Wrapper schema version (`GRADE_SCHEMA_VERSION`).
    #[serde(default = "default_schema_version")]
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u32,
    /// LightCraft upstream commit the settings were made for.
    #[serde(default = "default_upstream_commit")]
    pub upstream_commit: String,
    /// Upstream LightCraft develop settings. The field list is upstream's schema;
    /// the editable control contract is `docs/lightcraft-controls.json`.
    #[serde(default)]
    #[schemars(schema_with = "develop_settings_schema")]
    pub settings: DevelopSettings,
}

impl Default for GradeSettings {
    fn default() -> Self {
        Self::from_develop(DevelopSettings::default())
    }
}

impl From<DevelopSettings> for GradeSettings {
    fn from(settings: DevelopSettings) -> Self {
        Self::from_develop(settings)
    }
}

impl GradeSettings {
    /// Wrap upstream `DevelopSettings` with the current schema version and pin.
    pub fn from_develop(settings: DevelopSettings) -> Self {
        Self {
            schema_version: GRADE_SCHEMA_VERSION,
            upstream_commit: UPSTREAM_COMMIT.to_string(),
            settings,
        }
    }

    /// True when the wrapped upstream settings equal upstream's defaults.
    pub fn is_default_settings(&self) -> bool {
        self.settings == DevelopSettings::default()
    }

    /// True when the file's pin matches the vendored upstream commit.
    pub fn upstream_commit_matches(&self) -> bool {
        self.upstream_commit == UPSTREAM_COMMIT
    }

    /// JSON Schema for the wrapper (schemars; the develop settings field is a
    /// documented object because upstream types do not derive JsonSchema).
    pub fn json_schema() -> Value {
        serde_json::to_value(schemars::schema_for!(GradeSettings)).unwrap_or(Value::Null)
    }

    /// Serialize to pretty JSON.
    pub fn to_json(&self) -> Result<String> {
        serde_json::to_string_pretty(self).map_err(|e| GradeError::Settings(e.to_string()))
    }

    /// Parse JSON (current version, legacy v0, or migrated).
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        let value: Value =
            serde_json::from_slice(bytes).map_err(|e| GradeError::Settings(e.to_string()))?;
        Self::from_value(value)
    }

    /// Parse a JSON value with migration.
    pub fn from_value(value: Value) -> Result<Self> {
        let value = migrate_grade_value(value)?;
        let grade: Self =
            serde_json::from_value(value).map_err(|e| GradeError::Settings(e.to_string()))?;
        grade.validate()?;
        Ok(grade)
    }

    /// Load a grade JSON file (with migration).
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path)?;
        Self::from_json(&bytes)
    }

    /// Save as pretty JSON.
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, self.to_json()?)?;
        Ok(())
    }

    /// Check wrapper invariants.
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != GRADE_SCHEMA_VERSION {
            return Err(GradeError::Settings(format!(
                "unsupported grade schema version {} (this build reads up to {})",
                self.schema_version, GRADE_SCHEMA_VERSION
            )));
        }
        if self.upstream_commit.trim().is_empty() {
            return Err(GradeError::Settings(
                "grade file has no upstream_commit pin".into(),
            ));
        }
        Ok(())
    }
}

/// Migrate a raw grade JSON value to the current schema version.
fn migrate_grade_value(mut value: Value) -> Result<Value> {
    let version = match value.get("schema_version") {
        Some(v) => v
            .as_u64()
            .ok_or_else(|| GradeError::Settings("schema_version must be a number".into()))?
            as u32,
        None => 0,
    };
    if version > GRADE_SCHEMA_VERSION {
        return Err(GradeError::Settings(format!(
            "unsupported grade schema version {version} (this build reads up to {GRADE_SCHEMA_VERSION})"
        )));
    }
    let mut current = version;
    while current < GRADE_SCHEMA_VERSION {
        value = match current {
            0 => migrate_v0_to_v1(value)?,
            _ => {
                return Err(GradeError::Settings(format!(
                    "no migration from grade schema version {current}"
                )));
            }
        };
        current += 1;
    }
    Ok(value)
}

/// v0 -> v1: a bare upstream DevelopSettings object, or a wrapper with
/// `settings` (and optional `upstream_commit`) but no `schema_version`.
fn migrate_v0_to_v1(mut value: Value) -> Result<Value> {
    let obj = value
        .as_object()
        .ok_or_else(|| GradeError::Settings("grade file must be a JSON object".into()))?;
    let is_wrapper = obj.contains_key("settings")
        && obj.keys().all(|k| {
            matches!(
                k.as_str(),
                "settings" | "upstream_commit" | "schema_version"
            )
        });
    let (settings, pin) = if is_wrapper {
        let settings = obj
            .get("settings")
            .cloned()
            .ok_or_else(|| GradeError::Settings("legacy grade has no settings object".into()))?;
        let pin = obj
            .get("upstream_commit")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(UPSTREAM_COMMIT)
            .to_string();
        (settings, pin)
    } else {
        // Bare upstream settings: drop a legacy schema_version marker if present.
        if let Some(o) = value.as_object_mut() {
            o.remove("schema_version");
        }
        (value, UPSTREAM_COMMIT.to_string())
    };
    Ok(json!({
        "schema_version": GRADE_SCHEMA_VERSION,
        "upstream_commit": pin,
        "settings": settings,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_declares_wrapper_fields() {
        let schema = GradeSettings::json_schema();
        let props = schema
            .get("properties")
            .and_then(Value::as_object)
            .expect("schema properties");
        for key in ["schema_version", "upstream_commit", "settings"] {
            assert!(props.contains_key(key), "schema missing {key}");
        }
    }
}
