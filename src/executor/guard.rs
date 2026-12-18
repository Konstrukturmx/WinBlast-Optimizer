//! Settings Guard (2.0): finds tweaks that WinBlast applied (the undo history says they are in
//! effect) but that a scan no longer shows as applied, typically because a Windows update or
//! another program put the old values back. It never changes anything by itself: the window
//! offers Restore (apply again, recorded in the history as usual) and Ignore.

use std::collections::BTreeSet;

use crate::core::risk::TweakDefinition;
use crate::scanner::{ScanResult, TweakState};

/// Catalog tweaks applied through WinBlast whose values are no longer all in place, in catalog
/// order. `ignored` are ones the user chose to leave as Windows set them.
pub fn find_resets(
    active: &BTreeSet<String>,
    scan: &[ScanResult],
    catalog: &[TweakDefinition],
    ignored: &BTreeSet<String>,
) -> Vec<String> {
    catalog
        .iter()
        .filter(|t| active.contains(&t.id) && !ignored.contains(&t.id))
        .filter(|t| {
            scan.iter().find(|r| r.tweak_id == t.id).is_some_and(|r| {
                matches!(r.current_state, TweakState::NotOptimized | TweakState::PartiallyOptimized)
            })
        })
        .map(|t| t.id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::risk::load_embedded_rules;

    fn result(id: &str, state: TweakState, catalog: &[TweakDefinition]) -> ScanResult {
        let t = catalog.iter().find(|t| t.id == id).unwrap();
        let mut r = crate::scanner::scan_single_tweak_with(&crate::backend::SandboxEnv::new(), t, 26100, "Pro");
        r.current_state = state;
        r
    }

    #[test]
    fn only_applied_tweaks_that_lost_their_values_are_reported() {
        let catalog = load_embedded_rules();
        let active: BTreeSet<String> =
            ["menu_show_delay", "disable_taskbar_task_view", "disable_settings_ads"].map(String::from).into();
        let scan = vec![
            result("menu_show_delay", TweakState::NotOptimized, &catalog),
            result("disable_taskbar_task_view", TweakState::AlreadyOptimized, &catalog),
            result("disable_settings_ads", TweakState::PartiallyOptimized, &catalog),
            // Not applied through WinBlast: never reported.
            result("disable_cloud_content_spotlight", TweakState::NotOptimized, &catalog),
        ];
        let none = BTreeSet::new();
        let got = find_resets(&active, &scan, &catalog, &none);
        assert_eq!(got.len(), 2);
        assert!(got.contains(&"menu_show_delay".to_string()) && got.contains(&"disable_settings_ads".to_string()));
        let ignored: BTreeSet<String> = ["menu_show_delay".to_string()].into();
        assert_eq!(find_resets(&active, &scan, &catalog, &ignored), ["disable_settings_ads".to_string()]);
        assert!(find_resets(&BTreeSet::new(), &scan, &catalog, &none).is_empty());
    }
}
