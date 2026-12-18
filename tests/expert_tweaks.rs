//! Catalog 2.0: tweaks that weaken a Windows protection are Expert tweaks and are never chosen
//! for the user, and the rule files refuse unknown fields.

use winblast0::core::risk::{load_embedded_rules, SecurityImpact, TweakCatalog};
use winblast0::tools::automation::{create_auto_tune_plan, AutoTuneProfile};

const EXPERT: [&str; 9] = [
    "disable_ntfs_encryption_driver",
    "disable_vbs_deviceguard",
    "disable_hvci_memory_integrity",
    "disable_spectre_meltdown_mitigations",
    "disable_kernel_mitigations_audit",
    "disable_edge_update",
    "disable_chrome_update",
    "disable_adobe_update_service",
    "disable_bitlocker_auto_encryption",
];

#[test]
fn security_weakening_tweaks_are_marked_expert() {
    let tweaks = load_embedded_rules();
    let mut marked: Vec<&str> = tweaks.iter().filter(|t| t.is_expert()).map(|t| t.id.as_str()).collect();
    marked.sort_unstable();
    let mut want = EXPERT.to_vec();
    want.sort_unstable();
    assert_eq!(marked, want);
}

#[test]
fn expert_tweaks_are_not_in_easy_mode_or_any_auto_tune_profile() {
    let tweaks = load_embedded_rules();
    for t in tweaks.iter().filter(|t| t.is_expert()) {
        assert!(!t.easy_mode_included, "{} is in Easy mode", t.id);
    }
    for profile in AutoTuneProfile::all() {
        let plan = create_auto_tune_plan(&tweaks, *profile);
        for id in &plan.recommended_tweak_ids {
            assert!(!EXPERT.contains(&id.as_str()), "{profile:?} picks Expert tweak {id}");
        }
    }
}

#[test]
fn an_unknown_field_in_a_rule_file_is_refused() {
    let base = r#"
[[tweaks]]
id = "x"
title = "X"
category = "Privacy"
description = "X"
easy_mode_included = false
[tweaks.os_req]
min_build = 19041
editions = []
[tweaks.valuation]
stability_risk = "Safe"
performance_gain = 1
privacy_gain = 1
reversibility = "Instant"
broken_features = []
security = "Weakens"
[[tweaks.actions]]
type = "RegistryDword"
hive = "HKCU"
path = "Software\\X"
name = "Y"
optimized_value = 1
default_value = 0
"#;
    let ok: TweakCatalog = toml::from_str(base).expect("the valid file parses");
    assert_eq!(ok.tweaks[0].valuation.security, SecurityImpact::Weakens);
    for (from, to) in [
        ("easy_mode_included = false", "easy_mode_included = false\nsource_link = \"x\""),
        ("broken_features = []", "broken_features = []\nstabilty_risk = \"Safe\""),
        ("min_build = 19041", "min_build = 19041\nmin_bulid = 1"),
        ("default_value = 0", "default_value = 0\ndefualt = 1"),
    ] {
        let bad = base.replace(from, to);
        assert!(toml::from_str::<TweakCatalog>(&bad).is_err(), "accepted a misspelled field: {to}");
    }
}

#[test]
fn the_tweak_list_shows_expert_tweaks_only_with_the_setting_or_while_applied() {
    use std::sync::Arc;
    use winblast0::app::AppState;
    use winblast0::backend::SandboxEnv;
    use winblast0::scanner::{scan_single_tweak_with, TweakState};
    use winblast0::ui_slint::views::matrix::expert_visible;

    let tweaks = load_embedded_rules();
    let sbx = SandboxEnv::new();
    sbx.seed_all_tweaks(&tweaks);
    let state_backend = Arc::new(sbx.clone());
    let mut s = AppState::new_with_backend(state_backend);
    let expert = tweaks.iter().find(|t| t.id == "disable_hvci_memory_integrity").unwrap();
    let plain = tweaks.iter().find(|t| t.id == "menu_show_delay").unwrap();
    let mut r = scan_single_tweak_with(&sbx, expert, 26100, "Pro");
    let p = scan_single_tweak_with(&sbx, plain, 26100, "Pro");
    r.current_state = TweakState::NotOptimized;

    assert!(!s.show_expert, "off by default");
    assert!(!expert_visible(&s, &r), "hidden while off and not applied");
    assert!(expert_visible(&s, &p), "ordinary tweaks are always listed");
    r.current_state = TweakState::AlreadyOptimized;
    assert!(expert_visible(&s, &r), "an applied Expert tweak stays listed so it can be undone");
    r.current_state = TweakState::NotOptimized;
    s.show_expert = true;
    assert!(expert_visible(&s, &r), "listed with the setting on");
    assert!(!winblast0::core::settings::UserSettings::default().show_expert);
}
