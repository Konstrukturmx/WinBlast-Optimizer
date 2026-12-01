//! When a tweak takes effect, and the live steps that make Windows use it without a restart.
//!
//! Every tweak of the catalog is listed here by hand (a test checks that none is missing). A
//! tweak counts as live only when a step below refreshes it, or when what it changes is read
//! each time it is used (a policy read by an app at its start, a service, a scheduled task, a
//! power setting, a removed app). Anything not known to be read again counts as `Restart`.

use std::collections::BTreeSet;

use crate::core::backend::SystemBackend;
use crate::core::risk::{TweakAction, TweakDefinition};

/// When a change of a tweak takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakesEffect {
    /// At once, or the next time the affected app or feature is used.
    Now,
    /// After a restart of Explorer, which Instant Mode does itself.
    Explorer,
    /// After signing out and in again.
    Signout,
    /// After a restart of the PC.
    Restart,
}

impl TakesEffect {
    /// Instant Mode can bring it into effect; the others are labelled and skipped there.
    pub fn is_live(self) -> bool {
        matches!(self, TakesEffect::Now | TakesEffect::Explorer)
    }
}

/// Live: read when used, or refreshed by a [`LiveStep`].
const NOW: &[&str] = &[
    "disable_generative_ai_app_access",
    "disable_paint_ai_features",
    "disable_edge_ai_policies",
    "disable_office_ai_copilot",
    "block_silent_preinstalled_apps",
    "disable_extra_telemetry_policies",
    "disable_typing_and_inking_telemetry",
    "block_onedrive_kfm_auto_backup",
    "disable_bitlocker_auto_encryption",
    "disable_extra_telemetry_scheduled_tasks",
    "disable_windows_ai_scheduled_tasks",
    "disable_office_actions_scheduled_task",
    "disable_optional_bloat_services",
    "disable_xbox_live_services",
    "disable_ai_fabric_service",
    "deny_global_camera_mic_diagnostics",
    "remove_bing_weather",
    "remove_bing_news",
    "remove_get_help",
    "remove_getstarted_tips",
    "remove_solitaire",
    "remove_people",
    "remove_windows_maps",
    "remove_groove_music",
    "remove_zune_video",
    "remove_clipchamp",
    "remove_todos",
    "remove_bing_search_appx",
    "remove_feedback_hub",
    "remove_copilot_appx",
    "remove_edge_game_assist",
    "remove_dev_home",
    "remove_power_automate_desktop",
    "remove_office_hub",
    "remove_family_safety",
    "remove_3d_viewer_and_mixed_reality",
    "remove_outlook_for_windows",
    "remove_your_phone_link",
    "remove_sound_recorder_and_sticky_notes",
    "remove_ms_teams_and_quick_assist",
    "remove_webexperience_package",
    "disable_driver_search_order_probing",
    "disable_fast_user_switching",
    "disable_remote_desktop_udp",
    "disable_ip_source_routing",
    "disable_smart_card_service",
    "enable_windowed_game_optimizations",
    "disable_core_parking",
    "disable_cstates",
    "enable_game_mode",
    "disable_fullscreen_optimizations",
    "disable_animations",
    "disable_transparency",
    "disable_ntfs_last_access",
    "disable_sticky_keys",
    "high_performance_power_plan",
    "disable_game_bar_presence_writer",
    "gamedvr_config_store",
    "gamedvr_app_capture",
    "gamedvr_policy_disable",
    "consumer_features_disable",
    "disable_telemetry_scheduled_tasks",
    "disable_windows_error_reporting",
    "enable_long_file_paths",
    "disable_background_search_toggle_and_app_policy",
    "extend_webclient_file_size_limit",
    "enable_directx_windowed_game_optimizations",
    "nvidia_dlss_debug_indicator",
    "disable_game_bar_tips_and_capture",
    "optimize_mouse_thresholds_and_hover",
    "harden_windows_update_ux_and_store",
    "disable_storage_sense_policy",
    "disable_advertising_id",
    "disable_online_speech_recognition",
    "disable_tailored_experiences",
    "disable_windows_recall",
    "disable_cloud_content_spotlight",
    "disable_location_tracking",
    "spotlight_desktop_disable",
    "spotlight_features_disable",
    "disable_settings_ads",
    "disable_start_menu_suggested_apps",
    "disable_hardware_companion_software",
    "disable_ms_office_telemetry",
    "disable_background_apps_global",
    "disable_finish_setup_ads",
    "disable_lockscreen_spotlight_ads",
    "disable_welcome_experience_ads",
    "disable_general_tips_ads",
    "win32_priority_separation",
    "menu_show_delay",
    "disable_wer_queue",
    "auto_end_tasks",
    "disable_fast_startup",
    "disable_mouse_acceleration",
    "enable_hardware_task_offload",
    "optimize_default_ttl",
    "increase_max_connections_per_server",
    "enable_ultimate_performance_plan",
    "disable_windows_search_indexer",
    "disable_nvidia_telemetry_service",
    "disable_nvidia_telemetry_tasks",
    "disable_adobe_update_service",
    "disable_edge_update",
    "disable_chrome_update",
    "disable_steam_client_service",
    "disable_razer_telemetry",
    "disable_diagtrack",
    "disable_dmwappushservice",
    "disable_telemetry_registry",
    "disable_compat_telrunner",
    "disable_ceip",
    "disable_wer_service",
    "disable_connected_user_experiences",
    "disable_diagnostic_data_viewer",
    "disable_delivery_optimization_p2p",
    "disable_diagnostic_execution_service",
    "wersvc_service_disable",
    "disable_remote_registry",
    "disable_disk_diagnostic_task",
    "disable_winsat_task",
    "explorer_disable_startup_delay_and_jpeg_compression",
    "explorer_desktop_this_pc_and_disable_autoplay",
    "taskbar_win11_power_layout_and_end_task",
    "hide_win10_meet_now_tray",
    "enable_windows_dark_mode_and_clock_seconds",
    "disable_startup_sound_and_audio_ducking",
    "enable_verbose_logon_status",
    "disable_lock_screen_pro",
    "enable_windows_developer_mode",
    "start_menu_show_more_pins",
    "disable_taskbar_people_button",
    "repair_ndu_graph",
    "set_this_pc_as_default_explorer",
    "enable_taskbar_end_task",
    "disable_oobe_privacy_experience",
    "disable_explorer_sync_provider_ads",
    "disable_taskbar_task_view",
    "hide_taskbar_meet_now",
];

/// Live after the Explorer restart Instant Mode does.
const EXPLORER: &[&str] = &[
    "disable_copilot_shell_and_hardware_key",
    "disable_search_cloud_and_history",
    "disable_mouse_shadow",
    "disable_bing_search_start",
    "disable_windows_copilot",
    "disable_widgets_news",
    "disable_bing_search_start_menu",
    "disable_cortana_autostart",
    "disable_cortana",
    "enable_classic_context_menu",
    "explorer_power_user_defaults",
    "explorer_hide_win11_home_gallery_nav",
    "disable_visual_effects_userpreferencesmask_bits",
];

/// Read once per sign-in.
const SIGNOUT: &[&str] = &[
    "disable_extra_accessibility_hotkeys",
    "disable_activity_history",
    "disable_activity_cloud_sync",
    "disable_cdp_service",
    "disable_dwm_animations_per_process",
];

#[cfg(test)]
/// Read when Windows or a driver starts, or not known to be read again.
const RESTART: &[&str] = &[
    "disable_windows_ai_recall_extended",
    "disable_wmi_telemetry_autologgers",
    "disable_wifi_sense_and_location_extras",
    "disable_recall_optional_feature",
    "remove_legacy_steps_recorder_ie_wordpad",
    "optimize_usb_selective_suspend_hub",
    "disable_netsh_teredo_tunneling",
    "optimize_kerberos_ticket_cache",
    "optimize_tcp_syn_attack_protection",
    "disable_network_adapter_power_saving",
    "enable_hags",
    "disable_mpo",
    "gpu_shader_cache_size",
    "4433ce93-b632-4d67-ae71-0241c31099c0",
    "8a4b4c4d-000e-42db-8bd7-293067f8fae7",
    "a3836587-c461-4beb-9c4c-88493b36c138",
    "db379bb5-fc8c-4ad3-be32-11be09e76fba",
    "df8739ff-e322-4958-b369-df584bb9b0c1",
    "ebfb0ded-5d1a-4cd1-b5c0-4f7018dd6054",
    "fa58802f-b98c-4e98-aa67-067c5a394296",
    "9e7702be-9e03-4c96-a316-c4e435cb993e",
    "5f1a2b3c-4d5e-6f7a-8b9c-0d1e2f3a4b5c",
    "disable_nagle_algorithm",
    "disable_hpet_synthetic_timer",
    "optimize_tcp_congestion_tuning",
    "reduce_services_pipe_timeout",
    "mmcss_scheduler_full_optimization",
    "disable_hardware_overlays_and_min_fps",
    "nvidia_restore_legacy_sharpening",
    "disable_smart_multi_homed_name_resolution",
    "power_settings_pcie_usb_nvme_epb",
    "consolidate_svchost_split_threshold",
    "disable_vbs_deviceguard",
    "disable_hvci_memory_integrity",
    "disable_prefetch_and_sysmain",
    "mmcss_gpu_priority",
    "mouse_data_queue_size",
    "keyboard_response",
    "network_throttling_disable",
    "system_responsiveness_gaming",
    "ntfs_disable_last_access",
    "disable_paging_executive",
    "large_system_cache",
    "ntfs_disable_8dot3",
    "increase_mft_zone_reservation",
    "tcp_ack_frequency",
    "tcp_no_delay_global",
    "disable_spectre_meltdown_mitigations",
    "optimize_ntfs_memory_usage",
    "increase_irp_stack_size",
    "disable_page_file_encryption",
    "disable_memory_compression",
    "increase_nonpaged_pool_quota",
    "disable_kernel_mitigations_audit",
    "optimize_additional_critical_worker_threads",
    "disable_rss_base_cpu",
    "disable_netbios_over_tcp",
    "optimize_dns_cache_parameters",
    "disable_llmnr_protocol",
    "optimize_gpu_preemption_level",
    "disable_dwm_composition_throttle",
    "increase_gpu_tdr_timeout",
    "optimize_disk_io_page_lock_limit",
    "disable_ntfs_encryption_driver",
    "enable_large_ntfs_frs",
    "optimize_object_manager_quota",
    "optimize_mmcss_proaudio_scheduling",
    "optimize_timer_resolution_requests",
    "disable_threaded_dpc_optimization",
    "optimize_interrupt_steering",
    "disable_processor_idle_demote_threshold",
    "disable_wpbt_execution",
    "service_shutdown_timeout_15s",
];

/// When the tweak takes effect. Unknown ids count as needing a restart.
pub fn takes_effect(id: &str) -> TakesEffect {
    if NOW.contains(&id) {
        TakesEffect::Now
    } else if EXPLORER.contains(&id) {
        TakesEffect::Explorer
    } else if SIGNOUT.contains(&id) {
        TakesEffect::Signout
    } else {
        TakesEffect::Restart
    }
}

/// Key of the label text, `None` when the tweak works without the user doing anything.
pub fn label_key(id: &str) -> Option<&'static str> {
    match takes_effect(id) {
        TakesEffect::Now | TakesEffect::Explorer => None,
        TakesEffect::Signout => Some("WtRestartSignout"),
        TakesEffect::Restart => Some("WtRestartReboot"),
    }
}

/// One refresh of the running system. Values are read back from the registry, so the same step
/// works after applying and after undoing. None of these steps stores anything.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum LiveStep {
    /// Pointer thresholds and acceleration (`SPI_SETMOUSE`).
    Mouse([i32; 3]),
    MouseHoverTime(u32),
    MenuShowDelay(u32),
    WaitToKillTimeout(u32),
    HungAppTimeout(u32),
    MinimizeAnimation(bool),
    /// One bit of `UserPreferencesMask`.
    UiEffect { bit: u32, on: bool },
    StickyKeys(u32),
    FilterKeys(u32),
    ToggleKeys(u32),
    /// Running IPv4 value (`netsh ... store=active`).
    Ipv4 { key: &'static str, value: String },
    /// The service manager takes over a start type written to the registry.
    ServiceStart { name: String, start_type: u32 },
    /// A running service reads its settings again.
    ServiceReload(String),
}

/// `SPI_SET*` action of a `UserPreferencesMask` bit (`winuser.h`: 0x1000 + 2 * bit, set = +1).
pub fn ui_effect_action(bit: u32) -> u32 {
    0x1001 + 2 * bit
}

fn target(a: &TweakAction) -> Option<(&str, &str, &str)> {
    Some(match a {
        TweakAction::RegistryDword { hive, path, name, .. }
        | TweakAction::RegistryString { hive, path, name, .. }
        | TweakAction::RegistryBinaryBit { hive, path, name, .. } => (hive, path, name),
        _ => return None,
    })
}

/// The live steps of a tweak, with the values that are in the registry now.
pub fn live_steps(tweak: &TweakDefinition, b: &dyn SystemBackend) -> Vec<LiveStep> {
    let num = |hive: &str, path: &str, name: &str, default: u32| {
        b.reg_get_dword(hive, path, name)
            .or_else(|| {
                b.reg_get_string(hive, path, name, None).and_then(|v| v.value.trim().parse().ok())
            })
            .unwrap_or(default)
    };
    let mut out = BTreeSet::new();
    for a in &tweak.actions {
        let Some((hive, path, name)) = target(a) else { continue };
        let v = |default| num(hive, path, name, default);
        let step = match (path.to_ascii_lowercase().as_str(), name) {
            (r"control panel\mouse", "MouseSpeed" | "MouseThreshold1" | "MouseThreshold2") => {
                let m = |n, d| num(hive, path, n, d) as i32;
                LiveStep::Mouse([m("MouseThreshold1", 6), m("MouseThreshold2", 10), m("MouseSpeed", 1)])
            }
            (r"control panel\mouse", "MouseHoverTime") => LiveStep::MouseHoverTime(v(400)),
            (r"control panel\desktop", "MenuShowDelay") => LiveStep::MenuShowDelay(v(400)),
            (r"control panel\desktop", "WaitToKillAppTimeout") => LiveStep::WaitToKillTimeout(v(20_000)),
            (r"control panel\desktop", "HungAppTimeout") => LiveStep::HungAppTimeout(v(5_000)),
            (r"control panel\desktop\windowmetrics", "MinAnimate") => {
                LiveStep::MinimizeAnimation(v(1) != 0)
            }
            (r"control panel\desktop", "UserPreferencesMask") => {
                let TweakAction::RegistryBinaryBit { byte_index, bit_mask, .. } = a else { continue };
                let Some(byte) =
                    b.reg_get_binary(hive, path, name).and_then(|m| m.get(*byte_index).copied())
                else {
                    continue;
                };
                for i in (0..8).filter(|i| bit_mask & (1 << i) != 0) {
                    out.insert(LiveStep::UiEffect {
                        bit: *byte_index as u32 * 8 + i,
                        on: byte & (1 << i) != 0,
                    });
                }
                continue;
            }
            (r"control panel\accessibility\stickykeys", "Flags") => LiveStep::StickyKeys(v(510)),
            (r"control panel\accessibility\keyboard response", "Flags") => LiveStep::FilterKeys(v(126)),
            (r"control panel\accessibility\togglekeys", "Flags") => LiveStep::ToggleKeys(v(62)),
            (r"system\currentcontrolset\services\tcpip\parameters", "DefaultTTL") => {
                LiveStep::Ipv4 { key: "defaultcurhoplimit", value: v(128).to_string() }
            }
            (r"system\currentcontrolset\services\tcpip\parameters", "DisableTaskOffload") => {
                let on = if v(0) == 0 { "enabled" } else { "disabled" };
                LiveStep::Ipv4 { key: "taskoffload", value: on.into() }
            }
            (r"system\currentcontrolset\services\tcpip\parameters", "DisableIPSourceRouting") => {
                let mode = match v(1) {
                    0 => "forward",
                    1 => "dontforward",
                    _ => "drop",
                };
                LiveStep::Ipv4 { key: "sourceroutingbehavior", value: mode.into() }
            }
            (r"system\currentcontrolset\services\webclient\parameters", "FileSizeLimitInBytes") => {
                LiveStep::ServiceReload("WebClient".into())
            }
            (p, "Start") if p.starts_with(r"system\currentcontrolset\services\") => {
                let Some(service) = path.rsplit('\\').next() else { continue };
                let Some(start_type) = b.get_service_start_type(service) else { continue };
                LiveStep::ServiceStart { name: service.into(), start_type }
            }
            _ => continue,
        };
        out.insert(step);
    }
    out.into_iter().collect()
}

/// What is left after the live steps of one or more tweaks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LiveOutcome {
    /// Explorer has to restart.
    pub explorer: bool,
    /// Tweaks that still need a restart: a step failed or a disabled service keeps running.
    pub pending: Vec<String>,
}

/// Bring tweaks into effect that were just applied or undone.
pub fn refresh(tweaks: &[&TweakDefinition], b: &dyn SystemBackend) -> LiveOutcome {
    let mut out = LiveOutcome::default();
    for t in tweaks {
        let effect = takes_effect(&t.id);
        let mut left = false;
        for step in live_steps(t, b) {
            if let Err(e) = b.run_live_step(&step) {
                tracing::warn!("{}: {step:?} did not work: {e}", t.id);
                left = true;
            }
        }
        if effect.is_live() {
            left |= t.actions.iter().filter_map(service_of).any(|s| {
                b.get_service_start_type(s) == Some(4) && b.service_keeps_running(s)
            });
            if left {
                out.pending.push(t.id.clone());
            }
        }
        out.explorer |= effect == TakesEffect::Explorer;
    }
    if !tweaks.is_empty() {
        b.broadcast_shell_settings_changed();
    }
    out
}

fn service_of(a: &TweakAction) -> Option<&str> {
    match a {
        TweakAction::ServiceState { service_name, .. } => Some(service_name.trim()),
        TweakAction::RegistryDword { path, name, .. }
            if name == "Start"
                && path.to_ascii_lowercase().starts_with(r"system\currentcontrolset\services\") =>
        {
            path.rsplit('\\').next()
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tweak_is_listed_once() {
        let mut seen = BTreeSet::new();
        for id in NOW.iter().chain(EXPLORER).chain(SIGNOUT).chain(RESTART) {
            assert!(seen.insert(*id), "{id} is listed twice");
        }
        let catalog = crate::core::risk::load_embedded_rules();
        let ids: BTreeSet<&str> = catalog.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(seen, ids);
    }

    #[test]
    fn optional_features_never_count_as_live() {
        for t in crate::core::risk::load_embedded_rules() {
            if t.actions.iter().any(|a| matches!(a, TweakAction::WindowsFeature { .. })) {
                assert!(!takes_effect(&t.id).is_live(), "{}", t.id);
            }
        }
    }

    #[test]
    fn ui_effect_actions_match_winuser() {
        assert_eq!(ui_effect_action(1), 0x1003); // SPI_SETMENUANIMATION
        assert_eq!(ui_effect_action(13), 0x101B); // SPI_SETCURSORSHADOW
        assert_eq!(ui_effect_action(18), 0x1025); // SPI_SETDROPSHADOW
        assert_eq!(ui_effect_action(33), 0x1043); // SPI_SETCLIENTAREAANIMATION
    }
}
