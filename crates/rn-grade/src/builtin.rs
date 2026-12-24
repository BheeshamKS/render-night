//! Built-in LightCraft presets and profiles.
//!
//! Source data: LightCraft 0.23.0 `crates/engine/src/presets.rs`
//! (commit `6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025`, MIT OR Apache-2.0).
//! The preset list is stored as LightCraft `.lcpreset` JSON so it is read with
//! the same parser as user preset files; no range or default is duplicated
//! here.

use std::sync::OnceLock;

use lightcraft_develop::Preset;
use serde::Deserialize;

use crate::presets::parse_lcpreset;

/// The 41 built-in LightCraft presets, in upstream group/order.
pub fn builtin_presets() -> Vec<Preset> {
    static PRESETS: OnceLock<Vec<Preset>> = OnceLock::new();
    PRESETS
        .get_or_init(|| {
            parse_lcpreset(
                "builtin.lcpreset",
                include_bytes!("../data/builtin_presets.json"),
            )
            .map(|mut presets| {
                for p in &mut presets {
                    p.builtin = true;
                }
                presets
            })
            .unwrap_or_default()
        })
        .clone()
}

/// One LightCraft creative profile entry (display data only).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ProfileInfo {
    pub id: String,
    pub name: String,
    pub group: String,
}

#[derive(Deserialize)]
struct ProfilesFile {
    profiles: Vec<ProfileInfo>,
}

/// The 22 built-in profiles from upstream `PROFILES`.
pub fn builtin_profiles() -> &'static [ProfileInfo] {
    static PROFILES: OnceLock<Vec<ProfileInfo>> = OnceLock::new();
    PROFILES.get_or_init(|| {
        serde_json::from_str::<ProfilesFile>(include_str!("../data/profiles.json"))
            .map(|f| f.profiles)
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_41_builtin_presets_and_22_profiles() {
        let presets = builtin_presets();
        assert_eq!(presets.len(), 41);
        assert!(presets.iter().all(|p| p.builtin && !p.id.is_empty()));
        let groups: std::collections::BTreeSet<_> =
            presets.iter().map(|p| p.group.clone()).collect();
        assert_eq!(groups.len(), 10);
        assert_eq!(builtin_profiles().len(), 22);
    }
}
