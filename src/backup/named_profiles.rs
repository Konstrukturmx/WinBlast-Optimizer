//! Named profiles ("Work", "Gaming"): a name, a set of tweak ids or a preset, and optionally a
//! thermal mode. Kept per user next to the undo history as one JSON file with a version.
//!
//! This module holds the data, the file and the set arithmetic of a switch. What a switch does on
//! this PC (laptop rule, Expert tweaks, the confirmation) is decided in `app::profiles`; the
//! changes themselves go through the ledger like every other change.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::tools::automation::AutoTuneProfile;

/// File name, in the folder of the undo history.
pub const FILE_NAME: &str = "winblast0_named_profiles.json";
/// Version written to the file. A file with a higher version is left untouched.
pub const VERSION: u32 = 1;
/// Longest name, in characters (the tray menu has to show it).
pub const NAME_MAX: usize = 40;
/// Switches kept in the file's log.
const SWITCH_LOG: usize = 100;

/// One profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedProfile {
    /// Stable id; a rename keeps it.
    pub id: String,
    /// Name the user gave. Empty for a starting profile that was never renamed: it shows the
    /// preset's name in the current language.
    #[serde(default)]
    pub name: String,
    /// Tweaks of the profile (unused when `preset` is set).
    #[serde(default)]
    pub tweak_ids: Vec<String>,
    /// The profile follows a preset: its tweaks are the preset engine's picks for this PC at the
    /// time of the switch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<AutoTuneProfile>,
    /// Thermal mode switched together with the profile: "Auto" or a mode key ("Cool", ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
}

/// One switch, as the history of switches keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchRecord {
    /// RFC 3339 time.
    pub at: String,
    /// Profile that was active before (id).
    #[serde(default)]
    pub from: Option<String>,
    /// Profile switched to (id).
    pub to: String,
    /// Ledger batch of the changes this switch applied; `None` when it applied nothing.
    #[serde(default)]
    pub batch_id: Option<String>,
    #[serde(default)]
    pub applied: Vec<String>,
    #[serde(default)]
    pub undone: Vec<String>,
}

/// The whole file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileStore {
    pub version: u32,
    #[serde(default)]
    pub profiles: Vec<NamedProfile>,
    /// Profile of the last finished switch (id).
    #[serde(default)]
    pub active: Option<String>,
    /// Tweaks that profile switches applied and no later switch took back: tweak id → ledger
    /// batch of that switch. Only these are ever undone by a switch; a change the user made
    /// in another way is never in here.
    #[serde(default)]
    pub owned: BTreeMap<String, String>,
    #[serde(default)]
    pub switches: Vec<SwitchRecord>,
}

impl Default for ProfileStore {
    fn default() -> Self {
        Self { version: VERSION, profiles: Vec::new(), active: None, owned: BTreeMap::new(), switches: Vec::new() }
    }
}

/// Why a name or an id was not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileError {
    EmptyName,
    NameTooLong,
    NameTaken,
    NotFound,
}

/// One line of the tray's "Profiles" menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayEntry {
    pub id: String,
    pub name: String,
    pub active: bool,
}

/// What a switch changes in tweaks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SwitchSets {
    /// In the new profile and not in effect yet.
    pub apply: Vec<String>,
    /// In the new profile and already in effect: nothing is written.
    pub keep: Vec<String>,
    /// Applied by an earlier switch and not in the new profile: (tweak id, batch id).
    pub undo: Vec<(String, String)>,
}

/// The file next to the undo history (`profile_path` is the `.wb0` export path in the same folder).
pub fn path_next_to(profile_path: &Path) -> PathBuf {
    profile_path.with_file_name(FILE_NAME)
}

/// A trimmed name, or why it can't be used. Uniqueness is checked by the caller, which knows the
/// names starting profiles show.
pub fn clean_name(name: &str) -> Result<String, ProfileError> {
    let name: String = name.trim().chars().filter(|c| !c.is_control()).collect();
    if name.is_empty() {
        return Err(ProfileError::EmptyName);
    }
    if name.chars().count() > NAME_MAX {
        return Err(ProfileError::NameTooLong);
    }
    Ok(name)
}

/// Same name, ignoring case and surrounding spaces.
pub fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

impl ProfileStore {
    /// The starting profiles of a new file: two presets, shown with the preset's name until the
    /// user renames them.
    pub fn with_starting_profiles() -> Self {
        let mut s = Self::default();
        for (id, preset) in [("start-gaming", AutoTuneProfile::GamingLowLatency), ("start-work", AutoTuneProfile::WorkstationStability)] {
            s.profiles.push(NamedProfile { id: id.into(), name: String::new(), tweak_ids: Vec::new(), preset: Some(preset), mode: None });
        }
        s
    }

    /// Read the file. `Ok(None)`: there is none yet. An error (unreadable, broken, or written by a
    /// newer WinBlast) says why; the caller then leaves the file alone.
    pub fn load(path: &Path) -> Result<Option<Self>, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        let store: Self = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        if store.version > VERSION {
            return Err(format!("file version {} is newer than this program reads ({VERSION})", store.version));
        }
        Ok(Some(store))
    }

    /// Write the file (through a temporary file, so a crash leaves the old one whole).
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        let mut copy = self.clone();
        copy.version = VERSION;
        let json = serde_json::to_string_pretty(&copy).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
    }

    pub fn get(&self, id: &str) -> Option<&NamedProfile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    /// Add a profile; returns its id. The name must already be cleaned and unique.
    pub fn add(&mut self, name: String, tweak_ids: Vec<String>, preset: Option<AutoTuneProfile>, mode: Option<String>) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        let mut tweak_ids = tweak_ids;
        tweak_ids.sort();
        tweak_ids.dedup();
        self.profiles.push(NamedProfile { id: id.clone(), name, tweak_ids, preset, mode });
        id
    }

    pub fn rename(&mut self, id: &str, name: String) -> Result<(), ProfileError> {
        let p = self.profiles.iter_mut().find(|p| p.id == id).ok_or(ProfileError::NotFound)?;
        p.name = name;
        Ok(())
    }

    /// Remove a profile. Changes its switches made stay (and stay in `owned`, so a later switch
    /// can still take them back); they can also be undone from the history.
    pub fn delete(&mut self, id: &str) -> Result<NamedProfile, ProfileError> {
        let i = self.profiles.iter().position(|p| p.id == id).ok_or(ProfileError::NotFound)?;
        if self.active.as_deref() == Some(id) {
            self.active = None;
        }
        Ok(self.profiles.remove(i))
    }

    /// The tray's "Profiles" menu: every profile in order, the active one checked. `name` gives
    /// the name shown (starting profiles show their preset's name).
    pub fn tray_entries(&self, name: impl Fn(&NamedProfile) -> String) -> Vec<TrayEntry> {
        self.profiles
            .iter()
            .map(|p| TrayEntry { id: p.id.clone(), name: name(p), active: self.active.as_deref() == Some(p.id.as_str()) })
            .collect()
    }

    /// Note a finished switch: tweaks it undid (or found already undone) are no longer owned,
    /// tweaks it applied belong to its batch, and the new profile is active. `undo_failed` stay
    /// owned so a later switch tries again.
    pub fn record_switch(&mut self, to: &str, sets: &SwitchSets, batch_id: Option<&str>, applied: &[String], undone: &[String], undo_failed: &[String]) {
        let failed: BTreeSet<&str> = undo_failed.iter().map(String::as_str).collect();
        for (id, _) in &sets.undo {
            if !failed.contains(id.as_str()) {
                self.owned.remove(id);
            }
        }
        if let Some(batch) = batch_id {
            for id in applied {
                self.owned.insert(id.clone(), batch.to_string());
            }
        }
        let from = self.active.replace(to.to_string());
        self.switches.push(SwitchRecord {
            at: chrono::Utc::now().to_rfc3339(),
            from,
            to: to.to_string(),
            batch_id: batch_id.filter(|_| !applied.is_empty()).map(str::to_string),
            applied: applied.to_vec(),
            undone: undone.to_vec(),
        });
        let extra = self.switches.len().saturating_sub(SWITCH_LOG);
        self.switches.drain(..extra);
    }

    /// The profile switch a ledger batch belongs to (id of the profile switched to).
    pub fn switch_of_batch(&self, batch_id: &str) -> Option<&SwitchRecord> {
        self.switches.iter().rev().find(|r| r.batch_id.as_deref() == Some(batch_id))
    }
}

/// What switching to a profile with the tweaks `target` changes. `in_effect` says whether a tweak
/// is applied now (scan). Only tweaks in `owned` (applied by an earlier switch) are undone.
pub fn switch_sets(owned: &BTreeMap<String, String>, target: &[String], in_effect: impl Fn(&str) -> bool) -> SwitchSets {
    let wanted: BTreeSet<&str> = target.iter().map(String::as_str).collect();
    let mut sets = SwitchSets::default();
    for id in &wanted {
        if in_effect(id) {
            sets.keep.push(id.to_string());
        } else {
            sets.apply.push(id.to_string());
        }
    }
    for (id, batch) in owned {
        if !wanted.contains(id.as_str()) {
            sets.undo.push((id.clone(), batch.clone()));
        }
    }
    sets
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file() -> PathBuf {
        std::env::temp_dir().join(format!("wb0_named_{}", uuid::Uuid::new_v4())).join(FILE_NAME)
    }

    #[test]
    fn names_are_trimmed_and_limited() {
        assert_eq!(clean_name("  Work \n"), Ok("Work".into()));
        assert_eq!(clean_name("   "), Err(ProfileError::EmptyName));
        assert_eq!(clean_name(&"x".repeat(NAME_MAX + 1)), Err(ProfileError::NameTooLong));
        assert!(same_name("gaming ", "Gaming"));
    }

    #[test]
    fn save_load_rename_delete() {
        let path = temp_file();
        assert_eq!(ProfileStore::load(&path), Ok(None));
        let mut s = ProfileStore::with_starting_profiles();
        let id = s.add("Work".into(), vec!["b".into(), "a".into(), "a".into()], None, Some("Cool".into()));
        s.save(&path).unwrap();
        let back = ProfileStore::load(&path).unwrap().unwrap();
        assert_eq!(back, s);
        assert_eq!(back.get(&id).unwrap().tweak_ids, vec!["a".to_string(), "b".to_string()]);
        s.rename(&id, "Office".into()).unwrap();
        assert_eq!(s.get(&id).unwrap().name, "Office");
        s.active = Some(id.clone());
        s.delete(&id).unwrap();
        assert!(s.get(&id).is_none());
        assert_eq!(s.active, None);
        assert_eq!(s.delete(&id), Err(ProfileError::NotFound));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_newer_or_broken_file_is_reported_not_read() {
        let path = temp_file();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"version": 99, "profiles": []}"#).unwrap();
        assert!(ProfileStore::load(&path).unwrap_err().contains("99"));
        std::fs::write(&path, "{ not json").unwrap();
        assert!(ProfileStore::load(&path).is_err());
        // Unknown fields of a later minor change are ignored.
        std::fs::write(&path, r#"{"version": 1, "profiles": [{"id": "x", "name": "A", "tweak_ids": ["t"], "later": 1}]}"#).unwrap();
        assert_eq!(ProfileStore::load(&path).unwrap().unwrap().profiles[0].tweak_ids, vec!["t".to_string()]);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn the_tray_lists_every_profile_and_checks_the_active_one() {
        let mut s = ProfileStore::default();
        let a = s.add("A".into(), vec![], None, None);
        let b = s.add("B".into(), vec![], None, None);
        s.active = Some(b.clone());
        let entries = s.tray_entries(|p| p.name.clone());
        assert_eq!(
            entries,
            vec![TrayEntry { id: a, name: "A".into(), active: false }, TrayEntry { id: b, name: "B".into(), active: true }]
        );
    }

    #[test]
    fn a_switch_undoes_only_what_earlier_switches_applied() {
        let mut owned = BTreeMap::new();
        owned.insert("x".to_string(), "batch-a".to_string());
        owned.insert("y".to_string(), "batch-a".to_string());
        // "u" is in effect because the user applied it; it is not owned.
        let sets = switch_sets(&owned, &["y".into(), "z".into(), "u".into()], |id| id == "u" || id == "y");
        assert_eq!(sets.apply, vec!["z".to_string()]);
        assert_eq!(sets.keep, vec!["u".to_string(), "y".to_string()]);
        assert_eq!(sets.undo, vec![("x".to_string(), "batch-a".to_string())]);

        let mut s = ProfileStore { owned, ..Default::default() };
        s.record_switch("B", &sets, Some("batch-b"), &["z".into()], &["x".into()], &[]);
        assert_eq!(s.owned.get("x"), None);
        assert_eq!(s.owned.get("y").map(String::as_str), Some("batch-a"), "kept, still the first switch's change");
        assert_eq!(s.owned.get("z").map(String::as_str), Some("batch-b"));
        assert_eq!(s.owned.get("u"), None);
        assert_eq!(s.active.as_deref(), Some("B"));
        assert_eq!(s.switch_of_batch("batch-b").unwrap().to, "B");

        // An undo that failed stays owned.
        let sets = switch_sets(&s.owned, &[], |_| false);
        s.record_switch("C", &sets, None, &[], &["z".into()], &["y".into()]);
        assert_eq!(s.owned.keys().collect::<Vec<_>>(), vec!["y"]);
        assert_eq!(s.switches.last().unwrap().from.as_deref(), Some("B"));
        assert_eq!(s.switches.last().unwrap().batch_id, None);
    }
}
