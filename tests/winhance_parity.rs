//! Every item of docs/winhance-parity-plan.md: 116 missing settings and 29 partial ones. Nothing can
//! be dropped without changing this list.

use winblast0::core::wintune_catalog::find;

#[derive(Debug)]
enum Where {
    /// Setting of the Windows settings page.
    S(&'static str),
    /// Tweak that contains this text in one of its actions.
    T(&'static str, &'static str),
    /// The DNS panel of the network page.
    Dns,
}
use Where::{Dns, S, T};

#[rustfmt::skip]
const PLAN: &[(&str, Where)] = &[
    ("WU-1", S("wu_policy")),
    ("WU-2", S("wu_latest_early")),
    ("WU-3", S("wu_other_products")),
    ("WU-4", S("wu_restart_asap")),
    ("WU-5", S("wu_notifications")),
    ("WU-6", S("wu_restart_notice")),
    ("WU-7", S("wu_metered_download")),
    ("WU-8", S("wu_coinstallers")),
    ("P-WU1", S("wu_delivery")),
    ("PW-1", S("power_display_off")),
    ("PW-2", S("power_disk_off")),
    ("PW-3", S("power_js_timer")),
    ("PW-4", S("power_slideshow")),
    ("PW-5", S("power_wifi_saving")),
    ("PW-6", S("power_sleep_after")),
    ("PW-7", S("power_wake_timers")),
    ("PW-8", S("power_hibernate_after")),
    ("PW-9", S("power_hybrid_sleep")),
    ("PW-10", S("power_menu_hibernate")),
    ("PW-11", S("power_menu_lock")),
    ("PW-12", S("power_menu_sleep")),
    ("PW-13", S("power_usb_hub_timeout")),
    ("PW-14", S("power_intel_gpu")),
    ("PW-15", S("power_button_action")),
    ("PW-16", S("power_sleep_button")),
    ("PW-17", S("power_lid")),
    ("PW-18", S("power_cpu_dec_policy")),
    ("PW-19", S("power_cpu_inc_threshold")),
    ("PW-20", S("power_cpu_dec_threshold")),
    ("PW-21", S("power_media_sharing")),
    ("PW-22", S("power_video_bias")),
    ("PW-23", S("power_video_playing")),
    ("PW-24", S("power_bat_critical_notify")),
    ("PW-25", S("power_bat_critical_action")),
    ("PW-26", S("power_bat_critical_level")),
    ("PW-27", S("power_bat_low_notify")),
    ("PW-28", S("power_bat_low_action")),
    ("PW-29", S("power_bat_low_level")),
    ("PW-30", S("power_bat_reserve_level")),
    ("PW-31", S("power_es_level")),
    ("PW-32", S("power_es_brightness")),
    ("PW-33", S("power_es_policy")),
    ("PW-34", S("power_amd_slider")),
    ("PW-35", S("power_ati_powerplay")),
    ("PW-36", S("power_switchable_gpu")),
    ("P-PW1", S("power_cpu_min")),
    ("P-PW2", S("power_cpu_max")),
    ("P-PW3", S("power_cpu_cooling")),
    ("P-PW4", S("power_cpu_boost")),
    ("P-PW5", S("power_cpu_inc_policy")),
    ("P-PW6", S("power_cpu_epp")),
    ("P-PW7", S("power_parking_min")),
    ("P-PW8", S("power_parking_max")),
    ("P-PW9", S("power_pcie")),
    ("P-PW10", S("power_usb_suspend")),
    ("P-PW11", S("power_usb3_link")),
    ("PS-1", S("uac_level")),
    ("PS-2", S("smart_app_control")),
    ("PS-3", S("ps_policy_machine")),
    ("PS-4", S("app_source")),
    ("PS-5", S("auto_maintenance")),
    ("PS-6", S("lock_workstation")),
    ("PS-7", S("notepad_ai")),
    ("PS-8", S("store_suggestions")),
    ("PS-9", S("share_suggestions")),
    ("PS-10", S("get_started")),
    ("PS-11", S("settings_home")),
    ("PS-12", S("narrator_online")),
    ("PS-13", S("narrator_scripting")),
    ("PS-14", S("ads_suggestions")),
    ("P-PS1", T("disable_wpbt_execution", "DisableWpbtExecution")),
    ("P-PS2", S("wifi_hotspot_defaults")),
    ("P-PS3", T("disable_advertising_id", "CPSS\\Store\\AdvertisingInfo")),
    ("P-PS4", T("disable_typing_and_inking_telemetry", "CPSS\\Store\\ImproveInkingAndTyping")),
    ("P-PS5", T("disable_typing_and_inking_telemetry", "CPSS\\Store\\InkingAndTypingPersonalization")),
    ("P-PS6", T("disable_telemetry_registry", "ShowedToastAtLevel")),
    ("P-PS7", S("copilot_key_pc")),
    ("P-PS8", T("disable_paint_ai_features", "DisableCocreator")),
    ("P-PS9", T("disable_paint_ai_features", "DisableImageCreator")),
    ("P-PS10", T("disable_paint_ai_features", "DisableGenerativeFill")),
    ("P-PS11", T("disable_paint_ai_features", "DisableGenerativeErase")),
    ("P-PS12", T("disable_paint_ai_features", "DisableRemoveBackground")),
    ("NT-1", S("notify_all")),
    ("NT-2", S("notify_sound")),
    ("NT-3", S("notify_lock_screen")),
    ("NT-4", S("notify_lock_calls")),
    ("NT-5", S("notify_bell")),
    ("NT-6", S("notify_duration")),
    ("NT-7", S("notify_usb")),
    ("NT-8", S("notify_capability")),
    ("NT-9", S("notify_startup")),
    ("NT-10", S("notify_maintenance")),
    ("NT-11", S("notify_clock")),
    ("NT-12", S("notify_location")),
    ("NT-13", S("notify_defender")),
    ("SN-1", S("sound_narrator_duck")),
    ("SN-2", S("sound_voice_activation")),
    ("SN-3", S("sound_voice_activation")),
    ("SN-4", S("sound_access_activation")),
    ("SN-5", S("sound_access_warning")),
    ("P-SN1", T("disable_startup_sound_and_audio_ducking", "UserSetting_DisableStartupSound")),
    ("GP-1", S("storage_temp")),
    ("GP-2", S("storage_schedule")),
    ("GP-3", S("storage_recycle")),
    ("GP-4", S("storage_downloads")),
    ("GP-5", S("storage_archive")),
    ("GP-6", S("search_whole_fs")),
    ("GP-7", S("search_webview")),
    ("GP-8", S("alt_tab_tabs")),
    ("GP-9", S("system_protection")),
    ("GP-10", S("games_gpu_priority")),
    ("GP-11", S("auto_hdr")),
    ("GP-12", S("desktop_composition")),
    ("GP-13", S("auto_color")),
    ("GP-14", S("visual_preset")),
    ("GP-15", S("thumb_cache")),
    ("GP-16", S("thumbnails")),
    ("GP-17", S("drag_contents")),
    ("GP-18", S("font_smoothing")),
    ("GP-19", S("scrollbars")),
    ("GP-20", S("svc_spooler")),
    ("GP-21", S("svc_cdp")),
    ("GP-22", S("svc_pca")),
    ("GP-23", S("svc_insider")),
    ("GP-24", S("svc_phone")),
    ("GP-25", S("svc_openxr")),
    ("GP-26", S("svc_hotspot")),
    ("GP-27", S("svc_sms")),
    ("GP-28", S("svc_family")),
    ("GP-29", S("svc_nfc")),
    ("GP-30", S("svc_spot")),
    ("GP-31", S("svc_rasman")),
    ("GP-32", S("svc_rasauto")),
    ("GP-33", S("svc_rdp")),
    ("GP-34", S("svc_rdp_config")),
    ("GP-35", S("svc_rdp_ports")),
    ("GP-36", S("svc_biometric")),
    ("GP-37", S("svc_text_input")),
    ("GP-38", S("svc_telephony")),
    ("GP-39", S("svc_sensor_monitor")),
    ("GP-40", S("svc_sensor_data")),
    ("P-GP1", Dns),
    ("P-GP2", T("disable_smart_card_service", "SCPolicySvc")),
    ("P-GP3", T("disable_windows_ai_scheduled_tasks", "RecallPipeline")),
    ("P-GP4", S("vbs_locks")),
];

#[test]
fn every_planned_item_is_built() {
    assert_eq!(PLAN.len(), 145);
    let mut ids: Vec<&str> = PLAN.iter().map(|(i, _)| *i).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 145, "an id is listed twice");
    let count = |p: &str| PLAN.iter().filter(|(i, _)| i.starts_with(p)).count();
    assert_eq!(["WU-", "PW-", "PS-", "NT-", "SN-", "GP-"].map(count), [8, 36, 14, 13, 5, 40]);
    assert_eq!(["P-WU", "P-PW", "P-PS", "P-SN", "P-GP"].map(count), [1, 11, 12, 1, 4]);

    let tweaks = winblast0::core::risk::load_embedded_rules();
    for (id, place) in PLAN {
        match place {
            S(s) => assert!(find(s).is_some(), "{id}: setting {s}"),
            T(t, text) => {
                let t = tweaks.iter().find(|x| x.id == *t).unwrap_or_else(|| panic!("{id}: tweak {t}"));
                let json = serde_json::to_string(&t.actions).unwrap().replace("\\\\", "\\");
                assert!(json.contains(text), "{id}: {text} not in {}", t.id);
            }
            Dns => assert_eq!(winblast0::tools::dns_config::LEDGER_ID, "dns_config"),
        }
    }
}

/// Values the gap list names that WinBlast does not write, each with the reason.
const NOT_WRITTEN: &[(&str, &str)] = &[
    ("NoAUShutdownOption", "older policy; a pause ends by itself without it"),
    ("AlwaysAutoRebootAtScheduledTime", "older policy; a pause ends by itself without it"),
    ("AutoInstallMinorUpdates", "policy for Windows 8.1 and older"),
    ("UseWUServer", "only for an own update server"),
    ("BranchReadinessLevel", "belongs to preview builds"),
    ("DisableWpbExecution", "the misspelled value of the old bug"),
    ("SpeechOneCore", "Windows reads Speech_OneCore, which is written"),
];

/// Every registry value name and power GUID of the gap list is in a setting or a tweak, so a value
/// cannot be missing inside a setting that exists.
#[test]
fn every_value_the_gap_list_names_is_written_or_has_a_reason() {
    let list = include_str!("../docs/winhance-gap-list.md");
    let mut written = serde_json::to_string(winblast0::core::wintune_catalog::catalog()).unwrap();
    written += &serde_json::to_string(&winblast0::core::risk::load_embedded_rules()).unwrap();
    let written = written.to_lowercase();
    // Words of the text that look like value names.
    let words = ["WinBlast", "WebView2", "MMCSS", "CPSS", "VoIP", "PowerShell", "BitLocker", "PowerPlay"];
    let mut seen = 0;
    let mut missing = Vec::new();
    for line in list.lines().filter(|l| l.starts_with("- [") || l.starts_with("Partial")) {
        for w in line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-') {
            let guid = w.len() == 36 && w.matches('-').count() == 4;
            let uppers = w.chars().filter(char::is_ascii_uppercase).count();
            let camel = w.len() > 7
                && uppers >= 2
                && w.starts_with(|c: char| c.is_ascii_uppercase())
                && w.chars().any(|c| c.is_ascii_lowercase())
                && !w.contains('-');
            if !(guid || camel || w.starts_with("NOC_")) || words.contains(&w) {
                continue;
            }
            seen += 1;
            if !written.contains(&w.to_lowercase()) && !NOT_WRITTEN.iter().any(|(n, _)| *n == w) {
                missing.push(w);
            }
        }
    }
    assert!(seen > 100, "only {seen} names found");
    assert!(missing.is_empty(), "{missing:?}");
}
