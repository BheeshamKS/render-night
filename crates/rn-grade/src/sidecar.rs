//! Grade sidecar files with named versions and A/B slots.
//!
//! Layout: `<sequence_dir>/.rn-grade/<version>.json`, for example `v1.json`,
//! `v2.json`. Each file holds a named version with an A slot and an optional B
//! slot, the active slot, and the upstream LightCraft commit pin:
//!
//! ```json
//! {
//!   "schema_version": 1,
//!   "name": "v1",
//!   "upstream_commit": "6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025",
//!   "a": { "schema_version": 1, "upstream_commit": "...", "settings": { ... } },
//!   "b": null,
//!   "active": "a"
//! }
//! ```
//!
//! `v0` (legacy) files are a bare `GradeSettings` / upstream settings object
//! (or a named file with `a`/`b` but no `schema_version`) and migrate on read.
//! Source frames are never modified; only `.rn-grade/` is written.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::settings::{default_schema_version, default_upstream_commit, GradeSettings};
use crate::{GradeError, Result, UPSTREAM_COMMIT};

/// Directory name for grade sidecars inside the sequence folder.
pub const SIDECAR_DIR: &str = ".rn-grade";
/// Current sidecar file schema version.
pub const SIDECAR_SCHEMA_VERSION: u32 = 1;
const MAX_VERSION_NAME_LEN: usize = 64;

/// A/B slot of a named grade version.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AbSlot {
    #[default]
    A,
    B,
}

impl AbSlot {
    pub fn other(self) -> Self {
        match self {
            AbSlot::A => AbSlot::B,
            AbSlot::B => AbSlot::A,
        }
    }
}

/// One named version file: A/B settings and active slot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GradeVersionFile {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub name: String,
    #[serde(default = "default_upstream_commit")]
    pub upstream_commit: String,
    pub a: GradeSettings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b: Option<GradeSettings>,
    #[serde(default)]
    pub active: AbSlot,
}

impl GradeVersionFile {
    /// Create a new version file with settings in slot A.
    pub fn new(name: impl Into<String>, a: GradeSettings) -> Self {
        Self {
            schema_version: SIDECAR_SCHEMA_VERSION,
            name: name.into(),
            upstream_commit: a.upstream_commit.clone(),
            a,
            b: None,
            active: AbSlot::A,
        }
    }

    /// Settings of the active slot.
    pub fn active_settings(&self) -> &GradeSettings {
        match self.active {
            AbSlot::A => &self.a,
            AbSlot::B => self.b.as_ref().unwrap_or(&self.a),
        }
    }

    /// Mutable settings of the active slot.
    pub fn active_settings_mut(&mut self) -> &mut GradeSettings {
        match self.active {
            AbSlot::A => &mut self.a,
            AbSlot::B => self.b.as_mut().unwrap_or(&mut self.a),
        }
    }

    /// Settings for a slot (`None` when slot B is empty).
    pub fn settings(&self, slot: AbSlot) -> Option<&GradeSettings> {
        match slot {
            AbSlot::A => Some(&self.a),
            AbSlot::B => self.b.as_ref(),
        }
    }

    /// Put settings into a slot (creating B if needed).
    pub fn set_settings(&mut self, slot: AbSlot, grade: GradeSettings) {
        match slot {
            AbSlot::A => self.a = grade,
            AbSlot::B => self.b = Some(grade),
        }
    }

    pub fn to_json(&self) -> Result<String> {
        serde_json::to_string_pretty(self).map_err(|e| GradeError::Sidecar(e.to_string()))
    }

    /// Parse a version file with migration. `name` is the file stem.
    pub fn from_json(name: &str, bytes: &[u8]) -> Result<Self> {
        validate_version_name(name)?;
        let value: Value =
            serde_json::from_slice(bytes).map_err(|e| GradeError::Sidecar(e.to_string()))?;
        let version = match value.get("schema_version") {
            Some(v) => v
                .as_u64()
                .ok_or_else(|| GradeError::Sidecar("schema_version must be a number".into()))?
                as u32,
            None => 0,
        };
        if version > SIDECAR_SCHEMA_VERSION {
            return Err(GradeError::Sidecar(format!(
                "unsupported sidecar schema version {version} (this build reads up to {SIDECAR_SCHEMA_VERSION})"
            )));
        }
        let mut file = if version == 0 {
            migrate_v0(name, value)?
        } else {
            parse_v1(name, value)?
        };
        // Slots may themselves be older GradeSettings versions; re-read through
        // the settings migration.
        file.a = GradeSettings::from_json(
            serde_json::to_string(&file.a)
                .map_err(|e| GradeError::Sidecar(e.to_string()))?
                .as_bytes(),
        )?;
        if let Some(b) = file.b.take() {
            let bytes =
                serde_json::to_string(&b).map_err(|e| GradeError::Sidecar(e.to_string()))?;
            file.b = Some(GradeSettings::from_json(bytes.as_bytes())?);
        }
        file.schema_version = SIDECAR_SCHEMA_VERSION;
        if file.upstream_commit.trim().is_empty() {
            file.upstream_commit = file.a.upstream_commit.clone();
        }
        if file.name.trim().is_empty() {
            file.name = name.to_string();
        }
        if file.active == AbSlot::B && file.b.is_none() {
            file.active = AbSlot::A;
        }
        file.validate()?;
        Ok(file)
    }

    pub fn validate(&self) -> Result<()> {
        validate_version_name(&self.name)?;
        if self.schema_version != SIDECAR_SCHEMA_VERSION {
            return Err(GradeError::Sidecar(format!(
                "unsupported sidecar schema version {}",
                self.schema_version
            )));
        }
        if self.upstream_commit.trim().is_empty() {
            return Err(GradeError::Sidecar(
                "sidecar file has no upstream_commit pin".into(),
            ));
        }
        self.a.validate()?;
        if let Some(b) = &self.b {
            b.validate()?;
        }
        if self.active == AbSlot::B && self.b.is_none() {
            return Err(GradeError::Sidecar(
                "active slot is B but slot B has no settings".into(),
            ));
        }
        Ok(())
    }
}

fn parse_v1(name: &str, value: Value) -> Result<GradeVersionFile> {
    let obj = value
        .as_object()
        .ok_or_else(|| GradeError::Sidecar("sidecar must be a JSON object".into()))?;
    let a_val = obj
        .get("a")
        .cloned()
        .ok_or_else(|| GradeError::Sidecar("sidecar v1 has no a slot".into()))?;
    let a = GradeSettings::from_value(a_val)?;
    let b = match obj.get("b") {
        Some(Value::Null) | None => None,
        Some(v) => Some(GradeSettings::from_value(v.clone())?),
    };
    let active = match obj.get("active") {
        Some(v) => serde_json::from_value::<AbSlot>(v.clone())
            .map_err(|e| GradeError::Sidecar(e.to_string()))?,
        None => AbSlot::A,
    };
    let pin = obj
        .get("upstream_commit")
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| a.upstream_commit.clone());
    let stored_name = obj
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(name)
        .to_string();
    Ok(GradeVersionFile {
        schema_version: SIDECAR_SCHEMA_VERSION,
        name: stored_name,
        upstream_commit: pin,
        a,
        b,
        active,
    })
}

/// Legacy v0: a bare grade/settings file, or an unversioned `a`/`b` object.
fn migrate_v0(name: &str, value: Value) -> Result<GradeVersionFile> {
    let obj = value
        .as_object()
        .ok_or_else(|| GradeError::Sidecar("legacy sidecar must be a JSON object".into()))?;
    if obj.contains_key("a") {
        let a = GradeSettings::from_value(
            obj.get("a")
                .cloned()
                .ok_or_else(|| GradeError::Sidecar("legacy sidecar has no a slot".into()))?,
        )?;
        let b = match obj.get("b") {
            Some(Value::Null) | None => None,
            Some(v) => Some(GradeSettings::from_value(v.clone())?),
        };
        let active = match obj.get("active") {
            Some(v) => serde_json::from_value::<AbSlot>(v.clone()).unwrap_or(AbSlot::A),
            None => AbSlot::A,
        };
        let pin = obj
            .get("upstream_commit")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&a.upstream_commit)
            .to_string();
        Ok(GradeVersionFile {
            schema_version: SIDECAR_SCHEMA_VERSION,
            name: name.to_string(),
            upstream_commit: pin,
            a,
            b,
            active,
        })
    } else {
        let a = GradeSettings::from_value(value)?;
        Ok(GradeVersionFile::new(name, a))
    }
}

/// Validate a version file stem: no path separators, no leading dot, safe chars.
pub fn validate_version_name(name: &str) -> Result<()> {
    if name.is_empty() || name.len() > MAX_VERSION_NAME_LEN {
        return Err(GradeError::Sidecar(format!(
            "invalid version name {name:?} (1..={MAX_VERSION_NAME_LEN} characters)"
        )));
    }
    if name.starts_with('.')
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(GradeError::Sidecar(format!(
            "invalid version name {name:?} (use letters, digits, '-' or '_')"
        )));
    }
    Ok(())
}

/// Sidecar store rooted at a sequence folder.
#[derive(Clone, Debug)]
pub struct GradeSidecar {
    root: PathBuf,
}

impl GradeSidecar {
    pub fn new(sequence_dir: impl AsRef<Path>) -> Self {
        Self {
            root: sequence_dir.as_ref().to_path_buf(),
        }
    }

    pub fn sequence_dir(&self) -> &Path {
        &self.root
    }

    pub fn dir(&self) -> PathBuf {
        self.root.join(SIDECAR_DIR)
    }

    fn path_for(&self, name: &str) -> Result<PathBuf> {
        validate_version_name(name)?;
        Ok(self.dir().join(format!("{name}.json")))
    }

    /// Load one named version file.
    pub fn load(&self, name: &str) -> Result<GradeVersionFile> {
        let path = self.path_for(name)?;
        let bytes = std::fs::read(&path)
            .map_err(|e| GradeError::Sidecar(format!("cannot read {}: {e}", path.display())))?;
        GradeVersionFile::from_json(name, &bytes)
    }

    /// Load the file if it exists.
    pub fn try_load(&self, name: &str) -> Result<Option<GradeVersionFile>> {
        let path = self.path_for(name)?;
        if !path.exists() {
            return Ok(None);
        }
        self.load(name).map(Some)
    }

    /// Write one named version file into `.rn-grade/`.
    pub fn save(&self, file: &GradeVersionFile) -> Result<()> {
        file.validate()?;
        let path = self.path_for(&file.name)?;
        std::fs::create_dir_all(self.dir())?;
        std::fs::write(&path, file.to_json()?)?;
        Ok(())
    }

    /// Names of all version files, sorted (v1, v2, ... then other names).
    pub fn list_versions(&self) -> Result<Vec<String>> {
        let dir = self.dir();
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut names = Vec::new();
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if validate_version_name(stem).is_ok() {
                names.push(stem.to_string());
            }
        }
        names.sort_by_key(|a| version_sort_key(a));
        Ok(names)
    }

    /// Next free default version name (`v1`, `v2`, ...).
    pub fn next_version_name(&self) -> Result<String> {
        let names = self.list_versions()?;
        let mut next = 1u64;
        for name in &names {
            if let Some(n) = name.strip_prefix('v').and_then(|s| s.parse::<u64>().ok()) {
                next = next.max(n.saturating_add(1));
            }
        }
        loop {
            let candidate = format!("v{next}");
            if !names.contains(&candidate) {
                return Ok(candidate);
            }
            next = next.saturating_add(1);
        }
    }

    /// Create and save a new named version with `grade` in slot A.
    pub fn create_version(&self, grade: &GradeSettings) -> Result<GradeVersionFile> {
        let name = self.next_version_name()?;
        let file = GradeVersionFile::new(name, grade.clone());
        self.save(&file)?;
        Ok(file)
    }

    /// Save settings into a slot of a named version. Creates the version file
    /// when it does not exist yet.
    pub fn save_settings(
        &self,
        name: &str,
        slot: AbSlot,
        grade: GradeSettings,
    ) -> Result<GradeVersionFile> {
        validate_version_name(name)?;
        let mut file = match self.try_load(name)? {
            Some(file) => file,
            None => GradeVersionFile::new(name, grade.clone()),
        };
        file.set_settings(slot, grade);
        // Top-level pin follows slot A (both slots carry their own pin).
        if file.a.upstream_commit.trim().is_empty() {
            file.upstream_commit = UPSTREAM_COMMIT.to_string();
        } else {
            file.upstream_commit = file.a.upstream_commit.clone();
        }
        file.validate()?;
        self.save(&file)?;
        Ok(file)
    }

    /// Select the active A/B slot of a version.
    pub fn set_active(&self, name: &str, slot: AbSlot) -> Result<GradeVersionFile> {
        let mut file = self.load(name)?;
        if slot == AbSlot::B && file.b.is_none() {
            return Err(GradeError::Sidecar(format!(
                "version {name} has no B settings"
            )));
        }
        file.active = slot;
        self.save(&file)?;
        Ok(file)
    }
}

fn version_sort_key(name: &str) -> (u8, u64, String) {
    match name.strip_prefix('v').and_then(|s| s.parse::<u64>().ok()) {
        Some(n) => (0, n, String::new()),
        None => (1, 0, name.to_string()),
    }
}
