# Graph Report - WinBlast0  (2026-12-01)

## Corpus Check
- 196 files · ~483,035 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 123 file(s) not represented in the graph (top: .slint 80, .toml 19, .ttf 7)
- WARNING: 123 of 361 files seen (34%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 6857 nodes · 14650 edges · 354 communities (200 shown, 154 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 926 edges (avg confidence: 0.77)
- Token cost: 13,424 input · 14,275 output

## Graph Freshness
- Built from commit: `a606166d`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Core UI Internationalization & Text Catalog
- action_button_guarded
- spawn_guarded_worker
- AppState
- .Toggle .Set .Apply
- AppState
- FailAtMutationBackend
- Integration Suite: Tweak Sandbox E2E
- automation.rs
- MutationGuard
- astar.rs
- theme.rs
- app.rs
- astar.rs
- power.rs
- in_progress_hud.rs
- full_telemetry_audit_with
- gaming.rs
- topological_scheduler.rs
- AppState
- WorkerEvent
- load_embedded_rules
- updater.rs
- System Architecture Changelog
- clean_apps.rs
- Appx Package() Prefixes
- UiThemeStyle
- GPU Silicon & Hardware Tuning Policies
- Hardware Diagnostics & GPU Silicon Tuning
- registry_scanner.rs
- Win32 Registry Scanner & Mutator
- RealBackend
- cleaner.rs
- live_steps.rs
- wgpu.rs
- registry_scanner.rs
- SettingDefinition
- game_prereqs.rs
- parking.rs
- risk.rs
- monitor.rs
- StateLedger
- features_apps.rs
- svc_mutator.rs
- wgpu.rs
- test_wave1_ledger_rollback_and_concurrency_regressions
- vm_wintune.rs
- wmi_lite.rs
- fans.rs
- ui_render_preview.rs
- GLItemRenderer<'a, R>
- ui_views.rs
- LazyPayload
- CoreEvent
- AppxCache
- task_scanner.rs
- live_effect.rs
- driver_update.rs
- real_windows_env.rs
- WinBlast Optimizer
- FilterStrictSelection
- FeatureInstallState
- SandboxEnv
- thermal_modes.rs
- wintune_scanner.rs
- autounattend.rs
- TaskCache
- i-slint-renderer-femtovg/lib.rs
- net_latency.rs
- reg_mutator.rs
- tools/startup.rs
- ps_runner.rs
- PlatformSecurityInfo
- rc
- thermal.rs
- app.rs
- backend.rs
- core/theme.rs
- .brush_to_paint
- shell.rs
- ThermalMode
- diff_sync.rs
- trust.rs
- wintune_sandbox_e2e.rs
- nvml.rs
- ColorScheme
- .set_status_spec
- edge_cases_unorthodox.rs
- Texture
- tbw.rs
- dns_config.rs
- restore_point.rs
- tweak_explain.rs
- pdh.rs
- InstalledAppxPackage
- Project History & Release Version Ledger
- SettingError
- ui_parity.rs
- SegmentPen
- palette.rs
- background.rs
- HibernationStatus
- PdhParkingCollector
- bugfix_regressions.rs
- Changelog
- font_coverage.rs
- GameOverlaySettings
- ui_scrollbar_test.rs
- storage.rs
- raster.rs
- tools/game_overlay.rs
- views/startup.rs
- lazy_loader.rs
- dns_sandbox_e2e.rs
- fan_modes_background.rs
- Lever
- reg_helpers.rs
- images.rs
- MonotonicCubicProgress
- adaptive_tuning.rs
- test_wave1_compound_actions_deep_edge_cases
- CleanTargetKind
- wintune_i18n.rs
- elevation.rs
- parking.rs
- disks.rs
- ui_layout_collision.rs
- RenderMode
- BackendTweakValue
- dijkstra.rs
- task_scanner.rs
- hardware.rs
- deserialize
- .setup
- ColorScheme
- d3dkmt.rs
- diff.rs
- VendorKind
- MaintenanceTaskKind
- test_disks.ps1
- image_source.rs
- BitSet256
- PresetPackage
- winblast_glyphs.rs
- componenthandle
- windows_repair.rs
- dns_sandbox_e2e.rs
- src/engine.rs
- WinBlast Optimizer — Developer & Architecture Guide
- DriverUpdateItem
- main.rs
- active_logical_core_count
- Ctx
- sensors.rs
- process.rs
- restore_originals
- LiveStep
- BitSet256
- Spring
- text_render.rs
- dashboard.rs
- TweakAction
- hashset
- .navigate
- instant_mode.rs
- DnsProblem
- planner.rs
- instant
- TextureImporter
- GameOverlaySettings
- AutoTuneProfile
- ShelfPacker
- matrix.rs
- DnsRequest
- WindowsInfo
- run_parking_action
- .state_read
- autounattend.rs
- execute_clean_targets
- cpu.rs
- PipeReader
- SettingValues
- GameProfile
- Source
- service_scanner.rs
- sys_inventory.rs
- .sample
- views/latency.rs
- LiveServiceInfo
- RestorePoint
- hashmap
- spawn_guarded_worker
- trf
- PowerCapabilities
- tools/automation.rs
- network_diag.rs
- LiveGameTelemetry
- contrast.rs
- TaskCache
- drivers.rs
- GpuPowerLimits
- .sign
- dns_engine.rs
- curated_windows_features_meta
- sysprep_engine.rs
- CleanTargetScan
- apply_lever_with
- BitSetIter
- uninstall_onedrive_safe
- PresetKey
- PowerSchemeInfo
- UpdateState
- UpdateStatus
- gpu_fans
- DriverUpdateState
- PdhParkingCollector
- main_window
- AutoGovernor
- OverallHealthGrade
- NodeCost
- MemoryTrimResult
- LiveServiceInfo
- NetAction

## God Nodes (most connected - your core abstractions)
1. `TextKey` - 658 edges
2. `AppState` - 393 edges
3. `ViewTextKey` - 249 edges
4. `SystemBackend` - 240 edges
5. `SandboxEnv` - 202 edges
6. `WorkerEvent` - 130 edges
7. `RealBackend` - 124 edges
8. `StatusMessageSpec` - 108 edges
9. `StateLedger` - 90 edges
10. `SlowScanBackend` - 85 edges

## Surprising Connections (you probably didn't know these)
- `Changelog` --references--> `AppState`  [EXTRACTED]
  CHANGELOG.md → src/app.rs
- `WinBlast Optimizer — Developer & Architecture Guide` --references--> `AppState`  [EXTRACTED]
  DEVELOPMENT.md → src/app.rs
- `Changelog` --references--> `SystemBackend`  [EXTRACTED]
  CHANGELOG.md → src/core/backend.rs
- `WinBlast Optimizer — Developer & Architecture Guide` --references--> `SystemBackend`  [EXTRACTED]
  DEVELOPMENT.md → src/core/backend.rs
- `WinBlast Optimizer — Developer & Architecture Guide` --references--> `SandboxEnv`  [EXTRACTED]
  DEVELOPMENT.md → src/core/backend.rs

## Import Cycles
- 1-file cycle: `src/ui_sync/diff_sync.rs -> src/ui_sync/diff_sync.rs`
- 2-file cycle: `src/backup/restore_point.rs -> src/core/backend.rs -> src/backup/restore_point.rs`
- 2-file cycle: `src/core/backend.rs -> src/hardware/parking.rs -> src/core/backend.rs`
- 2-file cycle: `src/ui_slint/palette.rs -> src/ui_slint/shell.rs -> src/ui_slint/palette.rs`
- 2-file cycle: `vendor/i-slint-renderer-femtovg/itemrenderer.rs -> vendor/i-slint-renderer-femtovg/lib.rs -> vendor/i-slint-renderer-femtovg/itemrenderer.rs`
- 2-file cycle: `vendor/i-slint-renderer-femtovg/images.rs -> vendor/i-slint-renderer-femtovg/itemrenderer.rs -> vendor/i-slint-renderer-femtovg/images.rs`
- 2-file cycle: `vendor/i-slint-renderer-femtovg/lib.rs -> vendor/i-slint-renderer-femtovg/wgpu.rs -> vendor/i-slint-renderer-femtovg/lib.rs`
- 3-file cycle: `vendor/i-slint-renderer-femtovg/images.rs -> vendor/i-slint-renderer-femtovg/itemrenderer.rs -> vendor/i-slint-renderer-femtovg/lib.rs -> vendor/i-slint-renderer-femtovg/images.rs`
- 4-file cycle: `src/core/backend.rs -> src/hardware/fans.rs -> src/hardware/nvml.rs -> src/hardware/thermal_modes.rs -> src/core/backend.rs`
- 5-file cycle: `src/core/backend.rs -> src/hardware/fans.rs -> src/hardware/nvml.rs -> src/hardware/thermal_modes.rs -> src/hardware/parking.rs -> src/core/backend.rs`

## Communities (354 total, 154 thin omitted)

### Community 0 - "Core UI Internationalization & Text Catalog"
Cohesion: 0.00
Nodes (633): TextKey, AboutBuiltWith, AboutNew1, AboutNew2, AboutNew3, AboutNew4, AboutNew5, AboutNew6 (+625 more)

### Community 1 - "action_button_guarded"
Cohesion: 0.01
Nodes (241): ViewTextKey, AboutActiveBadge, AboutBullet1, AboutBullet2, AboutBullet3, AboutBullet4, AboutBullet5, AboutBullet6 (+233 more)

### Community 2 - "spawn_guarded_worker"
Cohesion: 0.02
Nodes (101): StatusMessageSpec, ActionMessage, AppxFeatureScanFailed, AppxFeatureScanned, AppxFeatureScanning, AppxUninstalled, AppxUninstallFailed, BaselineResetCompleted (+93 more)

### Community 3 - "AppState"
Cohesion: 0.06
Nodes (27): aot_prewarm_and_zero_alloc_borrowed_reads(), atomic_epoch_invalidation_fences_all_entries_in_o1(), CacheMetrics, CacheMetricsSnapshot, CachePadded, CacheSet, CacheSet<K, V>, CacheSlot (+19 more)

### Community 4 - ".Toggle .Set .Apply"
Cohesion: 0.07
Nodes (42): BLOCKING_FILE_CALLS, BLOCKING_REGISTRY_CALLS, BOUNDS_CHECK_MARKERS, BugRule, IntegerTruncationCast, OutOfBoundsIndexing, UnbufferedBlockingLoop, UncheckedUnwrapOrExpect (+34 more)

### Community 5 - "AppState"
Cohesion: 0.03
Nodes (9): AppState, StartupStatusFilter, ActiveOnly, All, InactiveOnly, AutoTuneCompleted, MemoryTrimmed, RollbackCompleted (+1 more)

### Community 6 - "FailAtMutationBackend"
Cohesion: 0.03
Nodes (13): SystemBackend, ABSENT_SENTINEL, action_for(), action_of(), also_kept(), apply_imported(), check_order(), ImportReport (+5 more)

### Community 8 - "Integration Suite: Tweak Sandbox E2E"
Cohesion: 0.04
Nodes (3): PanickingBackend, SlowScanBackend, test_epoch_and_stale_scan_fencing_preserves_instant_mutation()

### Community 11 - "astar.rs"
Cohesion: 0.15
Nodes (14): Item, AStarNode, AStarPlanner, BitSet256, brute(), MAX_CANDIDATES, OptimizationGoal, OptimizationPlan (+6 more)

### Community 12 - "theme.rs"
Cohesion: 0.06
Nodes (46): ADMIN_RUN_MSG, ERROR_PREFIX_TABLE, fmt1(), fmt2(), fmt3(), idx(), KFM_REDIRECT_MSG, localize_error_text() (+38 more)

### Community 13 - "app.rs"
Cohesion: 0.07
Nodes (44): Language, .ALL, Chinese, English, French, German, Japanese, Russian (+36 more)

### Community 14 - "astar.rs"
Cohesion: 0.04
Nodes (49): ScanDetailKind, AppxInstalled, AppxInstalledPs, AppxNoPackage, AppxRemovedOptimized, AppxRemovedPs, BinaryMatch, BinaryNotConfigured (+41 more)

### Community 15 - "power.rs"
Cohesion: 0.07
Nodes (27): create_and_activate_performance_plan(), fallback_scheme_name(), format_guid(), get_active_power_scheme(), is_on_ac_power(), list_power_schemes(), LocalGuidPtr, map_win32_err() (+19 more)

### Community 16 - "in_progress_hud.rs"
Cohesion: 0.07
Nodes (33): load_embedded_rules(), a1_write_ahead_rows_are_committed(), a2_foreign_prior_types_round_trip_byte_exact(), a2_rollback_removes_created_keys(), a4_reset_to_default_leaves_absent_values_absent(), a4_undo_restores_user_value_not_default(), a5_reapply_records_nothing(), a7_ledger_migration_and_foreign_schema() (+25 more)

### Community 17 - "full_telemetry_audit_with"
Cohesion: 0.05
Nodes (43): UiCommand, ApplyStagedTweaks, AssessSystemHealth, BatchToggleSelectedStartup, BatchToggleSelectedTasks, CreateSystemRestorePoint, DeselectAllCleanTargets, DeselectFilteredTweaks (+35 more)

### Community 18 - "gaming.rs"
Cohesion: 0.10
Nodes (13): GamingSubTab, FpsBenchmark, GameOverlay, GameProfiles, GameSuitability, LiveMonitor, GameSuitabilityReport, SuitabilityCheck (+5 more)

### Community 19 - "topological_scheduler.rs"
Cohesion: 0.22
Nodes (14): assert_valid_permutation(), position_of(), schedule_optimizations_topological(), test_blocking_reboot_precedes_pure_tail_reboot(), test_cyclic_dependency_lowest_weight_break(), test_diamond_dependency_graph(), test_linear_dependency_sequence(), test_max_capacity_256_nodes() (+6 more)

### Community 20 - "AppState"
Cohesion: 0.05
Nodes (42): AppState, changed_ids(), is_list(), PAGES, power_label(), read_data(), satisfies(), SettingLive (+34 more)

### Community 21 - "WorkerEvent"
Cohesion: 0.05
Nodes (38): Failed, WorkerEvent, AppxAndFeaturesLoaded, AppxScanFailed, CleanScanFailed, CleanTargetsScanned, CoreParkingActionCompleted, CoreParkingRefreshFailed (+30 more)

### Community 22 - "load_embedded_rules"
Cohesion: 0.18
Nodes (25): diff(), guard(), hive(), key_values(), Maker, PARKING_SETTINGS, powercfg_q(), probe() (+17 more)

### Community 23 - "updater.rs"
Cohesion: 0.12
Nodes (25): relaunch_as_admin(), apply_and_restart(), check_latest_release(), clean_exe_path(), CURL_HTTPS_ONLY, download_release_asset(), DOWNLOAD_URL_PREFIX, fetch_url_json() (+17 more)

### Community 24 - "System Architecture Changelog"
Cohesion: 0.06
Nodes (31): ActiveView, AdvancedMatrix, .ALL_VIEWS, AutomationCenter, BackupCenter, CleanAndApps, CoreParking, DiskHealth (+23 more)

### Community 25 - "clean_apps.rs"
Cohesion: 0.17
Nodes (9): CleanAppsSubTab, AppxFeatures, DiskCleaner, WinGetInstaller, CleanAppsView, folded(), format_mb(), target_id() (+1 more)

### Community 26 - "Appx Package() Prefixes"
Cohesion: 0.05
Nodes (7): broadcast_shell_settings_changed(), EnvBlockGuard, file_operation_running(), HandleCloser, request_system_reboot(), restart_explorer_safely(), restart_explorer_with()

### Community 27 - "UiThemeStyle"
Cohesion: 0.09
Nodes (13): style_previews_follow_mode_and_scheme(), SurfaceSpec, ThemePalette, UiThemeStyle, .ALL, Classic, Compact, Glassy (+5 more)

### Community 28 - "GPU Silicon & Hardware Tuning Policies"
Cohesion: 0.12
Nodes (24): lookup(), tweak_description(), tweak_title(), lookup(), tweak_description(), tweak_title(), lookup(), tweak_description() (+16 more)

### Community 29 - "Hardware Diagnostics & GPU Silicon Tuning"
Cohesion: 0.07
Nodes (31): PresetError, CollectionTooLarge, ConflictingTweaks, DependencyUnsatisfied, DigestMismatch, DuplicateTweakId, EmptyField, ExecutionFailed (+23 more)

### Community 30 - "registry_scanner.rs"
Cohesion: 0.12
Nodes (31): Result, check_dword(), connected_monitor_ids(), DISPLAY_CLASS_LOWER, evaluate_dword(), evaluate_dword_value(), evaluate_dword_value_with_kind(), get_binary() (+23 more)

### Community 31 - "Win32 Registry Scanner & Mutator"
Cohesion: 0.08
Nodes (24): BinaryReader, DIGEST_LEN, FORMAT_REVISION_V1, HEADER_LEN, MAX_AUTHOR_LEN, MAX_DESCRIPTION_LEN, MAX_OVERRIDE_COUNT, MAX_PACKAGE_BYTES (+16 more)

### Community 32 - "RealBackend"
Cohesion: 0.04
Nodes (3): RealBackend, resolve_persistent_app_dir(), usb_root_hub_parameter_keys()

### Community 33 - "cleaner.rs"
Cohesion: 0.12
Nodes (12): delete_dir_contents(), dir_meta_if_real(), ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION, ERROR_USER_MAPPED_FILE, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_REPARSE_POINT, is_reparse_point() (+4 more)

### Community 34 - "live_steps.rs"
Cohesion: 0.12
Nodes (5): FilterKeys, key_flags(), KeyFlags, run(), spi()

### Community 35 - "wgpu.rs"
Cohesion: 0.09
Nodes (3): FemtoVGWGPURenderer, FemtoVGWGPURendererExt, wgpu_take_snapshot_pixels()

### Community 36 - "registry_scanner.rs"
Cohesion: 0.15
Nodes (30): CachedScanBackend, RiskValuation, TweakDefinition, ActionEval, Evaluated, FeatureAuthRequired, SkippedPower, evaluate_single_action() (+22 more)

### Community 37 - "SettingDefinition"
Cohesion: 0.09
Nodes (26): BuildRange, EMBEDDED, Kind, Choice, Power, LEDGER_PREFIX, OpFlags, PolicyRef (+18 more)

### Community 39 - "game_prereqs.rs"
Cohesion: 0.11
Nodes (28): catalog_undetected(), detect_directx_legacy(), detect_dotnet_desktop_8(), detect_dotnet_desktop_9(), detect_dotnet_framework_481(), detect_openal(), detect_vcredist_2015_2022_x64(), detect_vcredist_2015_2022_x86() (+20 more)

### Community 40 - "parking.rs"
Cohesion: 0.10
Nodes (20): detect_dxgi_vram_table(), detect_gpus(), detect_vendor(), DetectedGpu, DevInfoGuard, DISPLAY_CLASS_PREFIX, GpuVendor, Amd (+12 more)

### Community 41 - "risk.rs"
Cohesion: 0.07
Nodes (26): EMBEDDED_CATALOG_AI_PRIVACY_EXT, EMBEDDED_CATALOG_APPX, EMBEDDED_CATALOG_GAMING_LATENCY_ULTRA, EMBEDDED_CATALOG_HARDWARE, EMBEDDED_CATALOG_OS_SETTINGS, EMBEDDED_CATALOG_PERF_POWER_EXT, EMBEDDED_CATALOG_PRIVACY, EMBEDDED_CATALOG_REGISTRY_LAG (+18 more)

### Community 42 - "monitor.rs"
Cohesion: 0.12
Nodes (13): CPU_SAMPLE_MIN_INTERVAL, GetPerformanceInfo(), NtQueryTimerResolution(), PerformanceInformation, query_nt_timer_resolution(), query_system_perf_info(), query_system_process_and_thread_counts(), query_system_thread_count() (+5 more)

### Community 43 - "StateLedger"
Cohesion: 0.04
Nodes (75): is_reversible_action(), LedgerEntry, LedgerEntryView<'a>, StateLedger, .SCHEMA_VERSION, SystemBaseline, test_ledger_crud(), is_unsupported_power_guid_error() (+67 more)

### Community 45 - "features_apps.rs"
Cohesion: 0.11
Nodes (25): AI_BLOAT_PREFIXES, classify_appx_package(), CURATED_WINGET_APPS, DISM_LOCK, extract_appx_short_name(), extract_winget_error_detail(), is_appx_arch(), is_appx_version() (+17 more)

### Community 46 - "svc_mutator.rs"
Cohesion: 0.10
Nodes (24): test_error_formatting(), test_error_helpers(), WinBlastError, AppX, Backup, Com, Database, DatabaseConversion (+16 more)

### Community 47 - "wgpu.rs"
Cohesion: 0.05
Nodes (20): BeginRendering, Acquired, Skipped, GraphicsBackend, .NAME, WindowSurface, composite_alpha_mode(), femtovg::renderer::WGPURenderOutput (+12 more)

### Community 49 - "vm_wintune.rs"
Cohesion: 0.15
Nodes (19): split_key(), guard(), key_dump(), offered(), op_key(), powercfg_value(), reg_query(), run() (+11 more)

### Community 50 - "wmi_lite.rs"
Cohesion: 0.07
Nodes (7): Com, MAX_ROWS, property(), reads_the_operating_system_and_survives_missing_classes(), ROW_TIMEOUT_MS, text(), Wmi

### Community 51 - "fans.rs"
Cohesion: 0.14
Nodes (28): asus(), ASUS_FANS, asus_rpm(), asus_status_word(), block(), chassis(), chassis_fans(), ChassisReader (+20 more)

### Community 52 - "ui_render_preview.rs"
Cohesion: 0.07
Nodes (14): EngineMode, Instant, Normal, encode_hex(), test_unorthodox_concurrent_worker_event_stress(), test_unorthodox_extreme_registry_corruption(), test_unorthodox_micro_and_ultrawide_viewports(), H (+6 more)

### Community 53 - "GLItemRenderer<'a, R>"
Cohesion: 0.05
Nodes (9): append_rect_with_radius_to_path(), GLItemRenderer<'a, R>, is_drawn_by_wrapping_opacity(), passes_to_wrapped_backdrop_blur(), rect_to_path(), rect_with_radius_to_path(), PhysicalBorderRadius, PhysicalPoint (+1 more)

### Community 55 - "ui_views.rs"
Cohesion: 0.10
Nodes (63): about_shows_real_version_and_style_studio_switches_style(), automation_profiles_autotune_trim_health_and_maintenance(), backup_ledger_undo_reverts_an_applied_tweak(), backup_restore_point_profile_and_unattend_roundtrip_in_sandbox(), clean_apps_appx_filter_protected_core_and_selection(), clean_apps_disk_cleaner_scan_toggle_and_clean_in_sandbox(), clean_apps_sub_tabs_drive_state(), clean_apps_winget_catalog_filter_and_selection() (+55 more)

### Community 56 - "LazyPayload"
Cohesion: 0.10
Nodes (11): background_panic_is_contained_and_clears_in_flight_flag(), background_probe_delivers_payload_without_blocking(), extract_panic_message(), InFlightGuard, LazyLoader, LazyPayload, Bios, Disks (+3 more)

### Community 57 - "CoreEvent"
Cohesion: 0.09
Nodes (23): CoreEvent, AutoTuneCompleted, BiosInfoLoaded, CleanerCleanCompleted, CleanerScanCompleted, DiskReportLoaded, DriverScanCompleted, HealthScoreUpdated (+15 more)

### Community 58 - "AppxCache"
Cohesion: 0.16
Nodes (9): appx_package_matches_family(), AppxCache, check_package_removed(), check_package_removed_ps(), split_appx_name_and_publisher(), test_appx_cache_loaded_empty_no_fallback(), test_appx_publisher_suffix_matching(), test_evaluate_package_with_kind_all_cache_branches() (+1 more)

### Community 59 - "task_scanner.rs"
Cohesion: 0.07
Nodes (24): SandboxOp, AppxRemove, BlockHosts, CleanExecuted, CreateRestorePoint, ExplorerRestarted, FeatureSet, GpuMsi (+16 more)

### Community 60 - "live_effect.rs"
Cohesion: 0.12
Nodes (16): EXPLORER, NOW, optional_features_never_count_as_live(), RESTART, service_of(), SIGNOUT, takes_effect(), TakesEffect (+8 more)

### Community 61 - "driver_update.rs"
Cohesion: 0.11
Nodes (25): backup_root(), cim_and_store_json_parse(), compare_versions(), create_sandbox_test_item(), enumerate_pnputil_devices(), enumerate_pnputil_driver_store(), json_items(), json_str() (+17 more)

### Community 62 - "real_windows_env.rs"
Cohesion: 0.08
Nodes (8): is_known_numeric_reg_sz(), test_known_numeric_reg_sz(), FILE_ATTRIBUTE_REPARSE_POINT, HkcuTestEnvGuard, TempTestEnvGuard, test_ntfs_junction_and_readonly_cleanup_sandbox(), test_real_backend_readonly_live_host_audit(), test_real_win32_registry_types_numeric_sz_binary_and_tree_roundtrip()

### Community 63 - "WinBlast Optimizer"
Cohesion: 0.10
Nodes (20): 1. 🦀 Pure-Rust Rune Engine & Zero-Lag GUI, 2. 🛡️ Dual-Layer Transactional Rollback & Safety, 3. ⏱️ NT Kernel Telemetry & Microsecond Latency Suite, 4. 🧠 Intelligent Hardware & CPU Core Parking Engine, Advanced Optimization Matrix (168 Curated Tweaks), Build Commands, Building & Verification, Comprehensive Quality Assurance & Test Matrix (+12 more)

### Community 64 - "FilterStrictSelection"
Cohesion: 0.13
Nodes (8): MAX_TWEAKS, ConfirmationRequirement, Confirmed, NotRequired, Required, FilterableEntry, FilterStrictSelection, SelectionMetrics

### Community 65 - "FeatureInstallState"
Cohesion: 0.14
Nodes (11): FeatureInstallState, Disabled, DisablePending, Enabled, EnablePending, Removed, OptionalFeatureKind, Capability (+3 more)

### Community 66 - "SandboxEnv"
Cohesion: 0.09
Nodes (4): optional_feature_matches(), SandboxState, validate_registry_mutation_path(), validate_feature_name()

### Community 67 - "thermal_modes.rs"
Cohesion: 0.08
Nodes (22): ACTION_KIND, ASUS_THROTTLE_POLICY, GetOverlayFn, GPU_PL_STATUS, LEDGER_ID, nvidia_smi(), OVERLAY_BALANCED, OVERLAY_BEST_EFFICIENCY (+14 more)

### Community 68 - "wintune_scanner.rs"
Cohesion: 0.04
Nodes (67): decode_hex_rejects_non_ascii_without_panicking(), is_list_of(), list_items(), list_items_are_edited_without_touching_the_rest(), merge_composite_pair(), merge_list_item(), parse_composite_pairs(), read_composite_entry() (+59 more)

### Community 69 - "autounattend.rs"
Cohesion: 0.08
Nodes (18): OsRequirement, Reversibility, Instant, RequiresLogoff, RequiresPackageReinstall, RequiresReboot, RiskLevel, Extreme (+10 more)

### Community 70 - "TaskCache"
Cohesion: 0.13
Nodes (14): DriverCategory, Audio, Biometric, Bluetooth, Camera, Chipset, Display, Input (+6 more)

### Community 71 - "i-slint-renderer-femtovg/lib.rs"
Cohesion: 0.06
Nodes (7): FemtoVGOpenGLRenderer, FemtoVGOpenGLRendererExt, FemtoVGRenderer<B>, FemtoVGRenderer<opengl::OpenGLBackend>, FemtoVGRendererExt, PhysicalSize, select_render_target()

### Community 72 - "net_latency.rs"
Cohesion: 0.20
Nodes (10): DpcJitterResult, LatencyBenchmarkSnapshot, measure_dpc_jitter(), PING_TARGETS, PingTarget, probe_network_target(), run_full_latency_benchmark(), TargetPingResult (+2 more)

### Community 73 - "reg_mutator.rs"
Cohesion: 0.21
Nodes (22): normalize_reg_value_name(), delete_key_if_empty(), delete_tree(), delete_value(), delete_value_for_vendor(), delete_value_literal(), REG_DELETE_RIGHT, restore_tree() (+14 more)

### Community 74 - "tools/startup.rs"
Cohesion: 0.08
Nodes (32): CRITICAL_CORE_SERVICES, encode_startup_approved_bytes(), enum_scm_services_by_type(), expand_system_root_vars(), expand_system_root_vars_handles_multibyte_paths(), is_microsoft_run_command(), is_microsoft_service_binary(), is_protected_core_service() (+24 more)

### Community 75 - "ps_runner.rs"
Cohesion: 0.11
Nodes (16): block_telemetry_hosts(), block_telemetry_hosts_in_content(), find_exact_marker_line(), HOSTS_BLOCK_FOOTER, HOSTS_BLOCK_HEADER, hosts_file_path(), hosts_not_yet_blocked(), hosts_not_yet_blocked_lists_only_new_hosts() (+8 more)

### Community 77 - "rc"
Cohesion: 0.06
Nodes (11): FemtoVGRenderer<OpenGLBackend>, GLWindowSurface, Screen, Snapshot, OpenGLBackend, .NAME, OpenGLInterface, SnapshotTargetGuard (+3 more)

### Community 78 - "thermal.rs"
Cohesion: 0.14
Nodes (16): cached_disk_report(), ComponentThermal, cpu_zone(), health(), Kept, kept(), trusted_cpu_temp(), read_cpu_temp() (+8 more)

### Community 79 - "app.rs"
Cohesion: 0.04
Nodes (59): ActiveDropdown, ColorScheme, Language, None, ThemeMode, ThemeStyle, AppMode, Advanced (+51 more)

### Community 80 - "backend.rs"
Cohesion: 0.09
Nodes (9): MetricsSampler, SandboxMetricsSampler, SandboxTempDir, SystemMonitor, temp_ledger(), test_parking_action_fails_closed_when_unreadable(), test_parking_undo_is_pinned_to_original_plan(), test_restore_stock_allows_parking_and_is_undoable() (+1 more)

### Community 81 - "core/theme.rs"
Cohesion: 0.09
Nodes (40): ACCENT, ACCENT_HOVER, ACCENT_PRESS, accent_stays_distinct_from_danger_and_success(), BADGE_ALPHA, BG_CARD, BG_CARD_HOVER, BG_PRIMARY (+32 more)

### Community 82 - ".brush_to_paint"
Cohesion: 0.14
Nodes (6): GlyphBrush, Fill, Stroke, to_femtovg_color(), to_femtovg_stops(), PhysicalLength

### Community 83 - "shell.rs"
Cohesion: 0.09
Nodes (12): every_view_is_listed_once_and_resolves(), _assert_model_types(), elapsed_formatting(), every_view_name_resolves(), format_elapsed(), LANGUAGE_EN_NAMES, MAX_TOASTS, Shell (+4 more)

### Community 84 - "ThermalMode"
Cohesion: 0.11
Nodes (16): AutoInput, Load, Temperature, decide(), decide_respects_ceiling_and_heat(), governor_cools_at_once_and_comes_back_slowly(), governor_follows_load_up_within_seconds_and_down_slowly(), heat_tweak_order() (+8 more)

### Community 86 - "diff_sync.rs"
Cohesion: 0.09
Nodes (18): StackFmt, BackendTweakStatus, Applied, Failed, Pending, Queued, Running, Skipped (+10 more)

### Community 87 - "trust.rs"
Cohesion: 0.11
Nodes (10): is_admin_owned(), is_link(), is_own(), is_trusted(), is_trusted_installer(), Ownership, ownership(), restrict_to_admins() (+2 more)

### Community 88 - "wintune_sandbox_e2e.rs"
Cohesion: 0.07
Nodes (93): parse_catalog(), undo_tweak_with(), apply_setting(), undo_setting(), scan_setting(), vm_windows_update_agent_sees_the_policy(), a_failure_halfway_restores_everything(), a_pause_chosen_in_windows_or_expired_is_not_taken_for_ours() (+85 more)

### Community 89 - "nvml.rs"
Cohesion: 0.21
Nodes (14): available(), Dev, err(), fan_control(), FanSpeedInfo, first(), gpus(), Lib (+6 more)

### Community 90 - "ColorScheme"
Cohesion: 0.09
Nodes (16): MAX_ZOOM, MIN_ZOOM, out_of_range_values_are_clamped(), partial_json_keeps_other_defaults(), roundtrip_via_env_override(), UserSettings, ColorScheme, .ALL (+8 more)

### Community 91 - ".set_status_spec"
Cohesion: 0.08
Nodes (7): PresetKind, Gaming, LaptopBattery, ProAudio, ApplyCompleted, LedgerLoaded, PerfBenchmarkCompleted

### Community 92 - "edge_cases_unorthodox.rs"
Cohesion: 0.19
Nodes (13): apply_legacy_f8_boot_menu(), BitLockerProtectionState, Indeterminate, ProtectedOn, ProtectionOff, BootMenuPolicyResult, AppliedLegacy, RestoredStandard (+5 more)

### Community 93 - "Texture"
Cohesion: 0.10
Nodes (16): Texture, TextureCache, blur_and_colorize(), CanvasRc, FemtovgBoxShadowCache, GLItemRenderer, ItemGraphicsCache, ItemGraphicsCacheEntry (+8 more)

### Community 94 - "tbw.rs"
Cohesion: 0.12
Nodes (23): controller_variants_without_phison_firmware_are_not_guessed(), crucial_bx100_bx200_are_not_matched(), F1, F6, is_phison_firmware(), is_virtual_disk_model(), known_families_resolve(), lookup_sata_write_counter() (+15 more)

### Community 95 - "dns_config.rs"
Cohesion: 0.16
Nodes (14): DohServer, find_adapter(), FIND_DEFAULT, guid_ok(), LEDGER_ID, only_plain_https_templates_and_real_adapter_ids_pass(), parse(), powershell_output_is_understood() (+6 more)

### Community 96 - "restore_point.rs"
Cohesion: 0.23
Nodes (6): ensure_preflight_restore_point(), ensure_preflight_restore_point_with(), is_recent_restore_point_present_with(), parse_restore_point_time(), test_ensure_preflight_restore_point_sandbox(), test_parse_restore_point_time_formats()

### Community 97 - "tweak_explain.rs"
Cohesion: 0.12
Nodes (22): accented_languages_are_not_transliterated(), DATA, every_catalog_tweak_has_explanation_and_impact(), every_ledger_action_id_has_explanation(), Explain, get(), Impact, impact() (+14 more)

### Community 98 - "pdh.rs"
Cohesion: 0.11
Nodes (8): decikelvin_to_c(), engine_name_drops_the_process(), engine_of(), GpuLoad, missing_counter_is_none_and_reading_never_panics(), PdhCounter, ThermalZones, zone_temperature_conversion_rejects_nonsense()

### Community 99 - "InstalledAppxPackage"
Cohesion: 0.19
Nodes (7): AppxSafetyTier, AiBloat, Caution, ProtectedCore, SafeBloat, InstalledAppxPackage, list_installed_appx_from_cache()

### Community 100 - "Project History & Release Version Ledger"
Cohesion: 0.27
Nodes (11): apply_chassis_governor(), ChassisProfile, evaluate_chassis_profile(), FormFactor, Desktop, Laptop, Unknown, probe_system_form_factor() (+3 more)

### Community 101 - "SettingError"
Cohesion: 0.12
Nodes (17): SettingError, AboveOther, BelowOther, ChangedLater, ForeignType, ManagedByPolicy, NotAllowed, NotAvailable (+9 more)

### Community 102 - "ui_parity.rs"
Cohesion: 0.19
Nodes (14): changelog_toggle_and_rollback_id_validation(), diff_modal_shows_inspected_tweak_and_closes(), easy_advanced_and_engine_mode_switches(), every_slint_translation_key_exists_in_the_catalogs(), every_theme_combination_reaches_slint(), harness(), hud_follows_background_work_and_can_be_dismissed(), language_switch_relocalizes_live_without_restart() (+6 more)

### Community 104 - "palette.rs"
Cohesion: 0.29
Nodes (10): ACTIONS, clean_label(), empty_query_lists_actions_first_without_tweak_row(), item(), MAX_RESULTS, query_matches_are_ranked_and_end_with_tweak_search(), rank(), search() (+2 more)

### Community 105 - "background.rs"
Cohesion: 0.21
Nodes (10): efficiency_can_be_switched_back(), listen_for_second_start(), request_show(), RESTARTED_ARG, RESTARTED_ARG_W, set_efficiency(), SHOW_EVENT, show_request_is_taken_once() (+2 more)

### Community 106 - "HibernationStatus"
Cohesion: 0.24
Nodes (3): HibernationStatus, query_hibernation_and_standby(), set_hibernation_enabled()

### Community 108 - "bugfix_regressions.rs"
Cohesion: 0.14
Nodes (10): a_task_or_service_that_is_gone_has_nothing_to_restore(), an_absent_service_is_not_counted_as_changed(), another_users_hkcu_is_neither_changed_nor_undone(), clearing_the_changelog_keeps_what_undo_needs(), off(), one_row_that_cannot_be_restored_does_not_block_the_others(), revert_never_applies_the_other_selected_tweaks(), scanned() (+2 more)

### Community 109 - "Changelog"
Cohesion: 0.12
Nodes (16): Added, Changed, Changelog, Fixed, Fixed & Improved, Highlights, v0.1.0] - 2026-10-28, v0.2.0] - 2026-11-03 (+8 more)

### Community 110 - "font_coverage.rs"
Cohesion: 0.27
Nodes (10): files(), font(), inter_covers_all_non_cjk_ui_letters(), missing(), mono_covers_ascii_and_turkish(), root(), TURKISH, ui_letters() (+2 more)

### Community 112 - "ui_scrollbar_test.rs"
Cohesion: 0.25
Nodes (5): I18n, test_all_languages_and_all_keys_exhaustive(), test_i18n_all_languages_populated(), test_left_menu_translations_all_8_languages(), TRANSLATIONS

### Community 113 - "storage.rs"
Cohesion: 0.13
Nodes (19): test_windows_info_detect_host(), AdaptiveTuningConfig, apply_adaptive_tuning(), evaluate_adaptive_tuning(), MemoryStats, query_physical_ram(), test_apply_adaptive_tuning_sandbox(), test_evaluate_adaptive_tuning_high_spec_nvme() (+11 more)

### Community 114 - "raster.rs"
Cohesion: 0.21
Nodes (13): coverage_equals_exact_area_for_fractional_square(), flattened_circle_area_matches_pi_r_squared(), Flattener, hole_with_opposite_winding_is_empty_and_overlap_is_clamped(), pixel_aligned_square_is_fully_covered_inside_and_empty_outside(), Point, points_outside_the_bitmap_are_clamped_without_panicking(), polygon() (+5 more)

### Community 115 - "tools/game_overlay.rs"
Cohesion: 0.42
Nodes (10): format_sc_output(), is_running(), keeps_running(), output_has_sc_code(), reload_service(), sc_start_mode(), set_service_start_type(), start_service() (+2 more)

### Community 116 - "views/startup.rs"
Cohesion: 0.16
Nodes (14): StartupSortMode, NameAsc, NameDesc, Source, StatusActiveFirst, StatusInactiveFirst, build_rows(), is_run_once() (+6 more)

### Community 117 - "lazy_loader.rs"
Cohesion: 0.20
Nodes (10): DriverProgress, BackingUp, Comparing, Complete, Downloading, Failed, Idle, Installing (+2 more)

### Community 118 - "dns_sandbox_e2e.rs"
Cohesion: 0.29
Nodes (13): apply(), undo(), a_failed_lookup_is_reported_and_stays_undoable(), ledger(), mistakes_are_named_and_nothing_is_written(), now(), open_rows(), presets_leave_ipv6_and_encryption_alone() (+5 more)

### Community 120 - "fan_modes_background.rs"
Cohesion: 0.15
Nodes (20): run_thermal_mode(), ThermalOutcome, label_key(), LiveOutcome, refresh(), a_click_during_a_change_is_not_lost(), a_mode_reaches_the_system_without_restart_steps(), app() (+12 more)

### Community 121 - "Lever"
Cohesion: 0.12
Nodes (16): apply_lever_with(), Lever, .ALL, Boost, CoolingPolicy, Epp, GpuFan, GpuPower (+8 more)

### Community 122 - "reg_helpers.rs"
Cohesion: 0.22
Nodes (7): PresetCategory, Custom, Gaming, Latency, PowerEfficiency, Privacy, Workstation

### Community 123 - "images.rs"
Cohesion: 0.11
Nodes (5): base_image_flags(), image_buffer_to_image_source(), Texture<R>, TextureCache<R>, TextureCacheKey

### Community 124 - "MonotonicCubicProgress"
Cohesion: 0.25
Nodes (4): BatchDescriptor, HudFrame, MAX_BATCHES, MonotonicCubicProgress

### Community 126 - "test_wave1_compound_actions_deep_edge_cases"
Cohesion: 0.12
Nodes (3): RegStringValue, test_wave1_compound_actions_deep_edge_cases(), windowed_games_tweak_keeps_other_directx_settings()

### Community 127 - "CleanTargetKind"
Cohesion: 0.13
Nodes (13): CleanExecutionReport, CleanTargetKind, .ALL, DeliveryOptimizationCache, Prefetch, RecycleBin, ThumbnailCache, UserTemp (+5 more)

### Community 129 - "wintune_i18n.rs"
Cohesion: 0.23
Nodes (21): catalog(), find(), ledger_title(), DATA, error_text(), errors_are_localized_with_their_details(), every_text_exists_in_all_languages_and_english_matches(), group() (+13 more)

### Community 130 - "elevation.rs"
Cohesion: 0.17
Nodes (6): check_elevation(), is_elevated(), is_session_user(), OwnedHandle, token_user_sid(), secure_staging_dir()

### Community 131 - "parking.rs"
Cohesion: 0.10
Nodes (22): apply_parking_snapshot(), BALANCED_SCHEME, capture_parking_snapshot(), capture_parking_snapshot_with(), compute_is_fully_unparked(), CoreParkingState, CoreStatus, CPMAXCORES (+14 more)

### Community 132 - "disks.rs"
Cohesion: 0.06
Nodes (43): ata_fixture_goodram_cx400_g2_unknown_unit_is_not_available(), ata_receive_drive_data(), DiskPerformanceSnapshot, DiskSubsystemReport, DriveSmartData, extract_null_terminated_str(), HandleGuard, hex_fixture() (+35 more)

### Community 133 - "ui_layout_collision.rs"
Cohesion: 0.20
Nodes (15): check_view(), Harness, harness(), HEIGHT, is_text(), key(), no_text_collisions_or_overflow_at_any_width(), overlap_y() (+7 more)

### Community 134 - "RenderMode"
Cohesion: 0.10
Nodes (20): config(), CONTRAST, DEFAULT_CONTRAST, GENERATION, generation(), MODE, RenderMode, .ALL (+12 more)

### Community 135 - "BackendTweakValue"
Cohesion: 0.22
Nodes (8): BackendTweakValue, Bool, Int, Megabytes, MillisTenths, None, PercentTenths, Static

### Community 136 - "dijkstra.rs"
Cohesion: 0.26
Nodes (10): DijkstraScheduler, equal_cost_keeps_catalog_order_and_odd_input_is_survived(), ExecutionOrder, ExecutionStep, only_the_cycle_is_broken_and_the_rest_keeps_its_order(), test_dijkstra_cycle_resolution(), test_dijkstra_dependency_order(), test_dijkstra_empty_schedule() (+2 more)

### Community 137 - "task_scanner.rs"
Cohesion: 0.18
Nodes (15): canonical_task_path(), ComGuard, decode_oem_bytes(), get_task_enabled(), is_disabled_status(), normalize_task_path(), parse_csv_line(), parse_task_state_lines() (+7 more)

### Community 138 - "hardware.rs"
Cohesion: 0.23
Nodes (4): cpu_title(), HardwareView, kv(), power_plan_name()

### Community 139 - "deserialize"
Cohesion: 0.08
Nodes (14): LedgerEntryView, BiosSystemInfo, DisplayDriverInfo, FaultAction, ClearCbsRebootFlags, ClearMinidumps, ClearPendingRenames, RestartSystem (+6 more)

### Community 141 - ".setup"
Cohesion: 0.12
Nodes (10): panic_payload_to_string(), CpuDetected, ExplorerRestarted, LatencyUpdated, MetricsSnapshot, MonitorStopped, RestorePointsLoaded, StatusUpdate (+2 more)

### Community 143 - "ColorScheme"
Cohesion: 0.16
Nodes (5): SlintBridge, TICK, TICK_BACKGROUND, TrayKey, write_bmp()

### Community 144 - "d3dkmt.rs"
Cohesion: 0.16
Nodes (15): AdapterInfo, AdapterPerfData, AdapterRegistryInfo, adapters(), D3DKMTCloseAdapter(), D3DKMTEnumAdapters2(), D3DKMTQueryAdapterInfo(), EnumAdapters2 (+7 more)

### Community 145 - "diff.rs"
Cohesion: 0.28
Nodes (13): diff_pair_card(), diff_single_card(), diff_view(), DiffRow, directed_pair(), header_with_dir(), rows_for(), Tone (+5 more)

### Community 146 - "VendorKind"
Cohesion: 0.22
Nodes (10): powershell(), read_asus(), read_lenovo(), real_set_vendor_fan_mode(), real_vendor_fan_control(), vendor_target(), VendorFan, VendorKind (+2 more)

### Community 147 - "MaintenanceTaskKind"
Cohesion: 0.17
Nodes (10): install_maintenance_task(), is_maintenance_task_installed(), MaintenanceTaskKind, DailyMemoryPurge, TelemetryGuard, WeeklyTempCleaner, MaintenanceTaskStatus, query_all_maintenance_tasks() (+2 more)

### Community 148 - "test_disks.ps1"
Cohesion: 0.33
Nodes (4): GpuVendor, Amd, Intel, Nvidia

### Community 149 - "image_source.rs"
Cohesion: 0.13
Nodes (6): image_tracks_source(), init_offscreen_platform(), OffscreenPlatform, OffscreenWindow, poll_once(), solid_image()

### Community 150 - "BitSet256"
Cohesion: 0.24
Nodes (6): BitSet256, find_min_weight_cycle_edge(), kahn_schedule(), resolve_cycles(), SccResult, tarjan_scc()

### Community 151 - "PresetPackage"
Cohesion: 0.17
Nodes (18): OverrideKey, ParamValue, Bool, Bytes, I64, Str, U64, PresetGuards (+10 more)

### Community 152 - "winblast_glyphs.rs"
Cohesion: 0.11
Nodes (5): GlyphKey, Atlas, ATLAS_SIZE, Slot, try_draw()

### Community 153 - "componenthandle"
Cohesion: 0.11
Nodes (6): AboutView, REPO_NAME, REPO_URL, DiagnosticsView, ISSUES_URL, open_external()

### Community 154 - "windows_repair.rs"
Cohesion: 0.30
Nodes (8): decode_tool_output(), icon_cache_files(), last_lines(), progress_lines_are_dropped(), RepairTask, run_tool(), summary(), utf16_output_is_decoded()

### Community 155 - "dns_sandbox_e2e.rs"
Cohesion: 0.20
Nodes (9): DnsForm, DnsPage, DnsReport, DnsState, DnsWanted, DohMode, Automatic, Off (+1 more)

### Community 156 - "src/engine.rs"
Cohesion: 0.10
Nodes (23): chinese_font_and_grafted_symbols_rasterize(), contrast_darkens_thin_strokes(), coords_key(), crisp_mode_puts_vertical_stems_on_full_pixels(), darkest_row(), draw(), every_bundled_font_draws_turkish_text_in_every_mode(), flat_bottomed_letters_sit_on_the_baseline_row() (+15 more)

### Community 157 - "WinBlast Optimizer — Developer & Architecture Guide"
Cohesion: 0.18
Nodes (11): Adding a New Declarative Tweak, Checklist for Adding Tweaks:, Coding & Safety Guidelines, WinBlast Optimizer — Developer & Architecture Guide, Key Subsystems:, Running Tests:, System Architecture, Testing with `SystemBackend` & `SandboxEnv` (+3 more)

### Community 158 - "DriverUpdateItem"
Cohesion: 0.16
Nodes (17): backup_driver(), download_and_install_driver(), download_and_install_driver_with_progress(), DriverError, BackupFailed, DownloadFailed, InstallFailed, Other (+9 more)

### Community 159 - "main.rs"
Cohesion: 0.29
Nodes (8): WorkerDropGuard<P>, acquire_single_instance(), acquire_single_instance_or_wait(), detect_screen_workarea(), main(), run_slint(), show_already_running(), apply_settings()

### Community 160 - "active_logical_core_count"
Cohesion: 0.23
Nodes (10): active_logical_core_count(), compute_nt_cpu_deltas(), compute_nt_cpu_deltas_into(), NtCpuSampler, NtQuerySystemInformation(), query_nt_processor_performance(), query_nt_processor_performance_into(), query_processor_group_bases() (+2 more)

### Community 161 - "Ctx"
Cohesion: 0.10
Nodes (4): Ctx, AutomationView, BackupView, Views

### Community 163 - "sensors.rs"
Cohesion: 0.12
Nodes (6): new_model(), sync_vec(), sync_vec_grows_shrinks_and_updates(), DASH, SensorsView, temp_tone()

### Community 165 - "process.rs"
Cohesion: 0.11
Nodes (19): default_timeout(), hand_to_explorer(), hung_command_is_stopped_after_its_timeout(), kill_process_tree(), known_folder(), known_local_app_data_dir(), known_program_data_dir(), open_url_unelevated() (+11 more)

### Community 166 - "restore_originals"
Cohesion: 0.16
Nodes (23): apply_lever(), apply_levers(), automatic_cycling_never_grows_the_ledger(), class1_variants_recorded_when_present(), failed_write_is_reported_and_not_recorded(), gpu_fan_runs_full_only_in_max_and_goes_back_exactly(), lever_of(), open_entries() (+15 more)

### Community 168 - "LiveStep"
Cohesion: 0.19
Nodes (15): live_steps(), LiveStep, FilterKeys, HungAppTimeout, Ipv4, MenuShowDelay, MinimizeAnimation, Mouse (+7 more)

### Community 171 - "BitSet256"
Cohesion: 0.08
Nodes (6): BitSet256, .EMPTY, BitSetIter, CellBitSet256, contains_ascii_icase(), WORDS

### Community 182 - "Spring"
Cohesion: 0.16
Nodes (10): EASING_CLASSIC, EASING_COMPACT, EASING_GLASSY, EASING_MATERIALISTIC, EASING_MINIMALISTIC, Spring, .BOUNCY, .NONE (+2 more)

### Community 183 - "text_render.rs"
Cohesion: 0.21
Nodes (13): CJK_SC_FAMILY, DEFAULT_TEXT_CONTRAST, DEFAULT_TEXT_RENDERING, DEFAULT_UI_FONT, effective_family(), font_index(), font_override(), fonts_and_modes_resolve_with_safe_fallbacks() (+5 more)

### Community 184 - "dashboard.rs"
Cohesion: 0.26
Nodes (6): category_buckets(), DashboardView, health_caption(), health_counts(), health_score(), health_tone()

### Community 185 - "TweakAction"
Cohesion: 0.08
Nodes (23): DynamicDwordFormula, LogicalCoreCount, TotalRamInKb, TotalRamInKbPlusMargin, PowerTargetScope, AcAndDc, AcOnly, DcOnly (+15 more)

### Community 186 - "hashset"
Cohesion: 0.31
Nodes (6): a_tweak_that_lost_does_not_remove_others(), ConflictResolution, RavenEngine, test_raven_pareto_dominance(), test_raven_weighted_conflict_resolution(), TweakCriteria

### Community 187 - ".navigate"
Cohesion: 0.10
Nodes (6): BiosInfoLoaded, DiskReportLoaded, DriverScanCompleted, GameTelemetryProbed, PrereqsScanned, ThermalSnapshot

### Community 188 - "instant_mode.rs"
Cohesion: 0.36
Nodes (12): a_service_that_does_not_stop_is_reported_and_labelled(), auto_tune_skips_them_in_instant_mode(), batch_applies_the_live_ones_and_says_how_many_it_skipped(), click(), count(), explorer_restarts_once_for_several_changes_and_not_while_copying(), instant_app(), is_on() (+4 more)

### Community 192 - "DnsProblem"
Cohesion: 0.25
Nodes (9): DnsError, Failed, Problem, DnsProblem, BadTemplate, NoTemplate, NotIpv4, NotIpv6 (+1 more)

### Community 256 - "instant"
Cohesion: 0.24
Nodes (6): BenchmarkRunner, BenchmarkScore, disk_read_is_measured(), measure_disk_read_mb_s(), measure_ram_latency_ns(), ram_latency_is_measured_not_fixed()

### Community 257 - "TextureImporter"
Cohesion: 0.31
Nodes (3): femtovg::renderer::OpenGl, femtovg::renderer::WGPURenderer, TextureImporter

### Community 258 - "GameOverlaySettings"
Cohesion: 0.16
Nodes (7): GameOverlaySettings, OverlaySetting, DvrDisabled, GameBarDisabled, GameModeEnabled, read_u32(), write_u32()

### Community 259 - "AutoTuneProfile"
Cohesion: 0.15
Nodes (10): AutoTunePlan, AutoTuneProfile, GamingLowLatency, LaptopBatterySaving, ProAudioDpc, WorkstationStability, create_auto_tune_plan(), test_iso_29119_auto_tune_plan_generation_all_profiles() (+2 more)

### Community 260 - "ShelfPacker"
Cohesion: 0.31
Nodes (5): allocations_never_overlap_and_stay_inside(), PADDING, Shelf, ShelfPacker, too_big_fails_and_reset_frees_space()

### Community 261 - "matrix.rs"
Cohesion: 0.08
Nodes (21): MatrixQuery, MatrixSortMode, Category, Default, NameAsc, NameDesc, Risk, Status (+13 more)

### Community 262 - "DnsRequest"
Cohesion: 0.19
Nodes (10): AppState, problem_text(), Work, Apply, Read, Undo, DnsRequest, Automatic (+2 more)

### Community 264 - "run_parking_action"
Cohesion: 0.36
Nodes (4): ParkingAction, RestoreStock, UnparkAll, run_parking_action()

### Community 266 - "autounattend.rs"
Cohesion: 0.22
Nodes (14): display_reg_value_name(), escape_win32_quoted_arg(), escape_xml(), format_reg_add_cmd(), format_reg_delete_cmd(), generate_autounattend_xml(), map_hive(), sanitize_computer_name() (+6 more)

### Community 267 - "execute_clean_targets"
Cohesion: 0.40
Nodes (5): CleanTargetResult, ComStaGuard, empty_recycle_bin(), init_com_sta(), query_recycle_bin()

### Community 268 - "cpu.rs"
Cohesion: 0.23
Nodes (6): classify_efficiency_records(), CpuInfo, query_win32_core_topology(), test_classify_efficiency_records_hybrid_and_non_ht_and_uniform(), test_cpu_detect_host_safe(), Win32CoreTopology

### Community 271 - "SettingValues"
Cohesion: 0.23
Nodes (10): export_profile(), export_profile_with_settings(), import_profile(), import_profile_with_settings(), test_profile_export_import(), TweakProfile, SettingValues, preset_packages_carry_settings() (+2 more)

### Community 273 - "Source"
Cohesion: 0.29
Nodes (7): Source, Asus, Dell, Hp, Hwinfo, Monitor, SOURCES

### Community 274 - "service_scanner.rs"
Cohesion: 0.31
Nodes (9): check_service_start_type(), dependents(), evaluate_service(), evaluate_service_value(), evaluate_service_value_with_kind(), get_service_start_type(), start_type_name(), test_evaluate_absent_optional_service() (+1 more)

### Community 275 - "sys_inventory.rs"
Cohesion: 0.05
Nodes (23): detect_platform_security_info(), DriveMediaKind, Hdd, Nvme, Removable, Ssd, Unknown, HandleGuard (+15 more)

### Community 276 - ".sample"
Cohesion: 0.53
Nodes (3): SystemMonitor, test_monitor_cold_main_thread_never_sleeps_or_spikes(), test_monitor_sample()

### Community 278 - "views/latency.rs"
Cohesion: 0.29
Nodes (5): better(), comparison(), jitter_text(), LatencyView, ping_text()

### Community 281 - "LiveServiceInfo"
Cohesion: 0.36
Nodes (3): list_live_tasks_from_cache(), LiveScheduledTaskInfo, test_iso_25010_fault_tolerance_concurrency_and_corruption_recovery()

### Community 287 - "spawn_guarded_worker"
Cohesion: 0.05
Nodes (20): spawn_guarded_worker(), Waker, WorkerDropGuard, AppxBatchRemoved, BaselineReset, CleanExecuted, DiskTrimCompleted, FaultActionDone (+12 more)

### Community 288 - "trf"
Cohesion: 0.30
Nodes (11): Entry, EXTRA, fill(), index(), is_extra_key(), keys_unique_texts_nonempty_placeholders_consistent(), lookup_and_fill(), placeholders() (+3 more)

### Community 298 - "tools/automation.rs"
Cohesion: 0.21
Nodes (10): assess_system_health(), HealthSeverity, Critical, Info, Warning, maintenance_command(), maintenance_commands_fit_into_schtasks(), SystemHealthAssessment (+2 more)

### Community 299 - "network_diag.rs"
Cohesion: 0.20
Nodes (5): DNS_CATALOG, DnsProbeResult, NetworkDiagnostics, query_local_ip(), read_tcp_overrides()

### Community 306 - "contrast.rs"
Cohesion: 0.60
Nodes (4): endpoints_are_fixed_and_curve_is_monotonic(), lut(), MAX_GAMMA, zero_contrast_is_identity_and_more_contrast_is_darker()

### Community 308 - "TaskCache"
Cohesion: 0.22
Nodes (4): task_leaf_name(), TaskCache, test_evaluate_task_with_kind_all_cache_and_error_branches(), test_task_cache_loaded_does_not_cross_match_prefixes()

### Community 310 - "drivers.rs"
Cohesion: 0.27
Nodes (3): category_from_id(), DriversView, FILTER_CATEGORIES

### Community 313 - "GpuPowerLimits"
Cohesion: 0.39
Nodes (6): gpu_target_watts(), gpu_targets_clamped(), GpuPowerLimits, parse_gpu_power_limits(), real_gpu_power_limits(), real_gpu_power_limits_uncached()

### Community 314 - ".sign"
Cohesion: 0.18
Nodes (6): build_signing_transcript(), compute_sha256(), SignaturePolicy, AllowUnsigned, Required, VerifyIfPresent

### Community 315 - "dns_engine.rs"
Cohesion: 0.28
Nodes (5): DnsOutcome, restore(), write(), ACTION, DnsSnapshot

### Community 316 - "curated_windows_features_meta"
Cohesion: 0.31
Nodes (7): curated_windows_features_meta(), dism_error_from_output(), list_optional_features(), parse_dism_english_state(), query_dism_capabilities_locked(), query_dism_features_locked(), resolve_capability_identity_locked()

### Community 317 - "sysprep_engine.rs"
Cohesion: 0.31
Nodes (6): acquire_registry_mount_privileges(), HiveMountGuard, HiveMountGuard<'a>, propagate_hkcu_dword(), SysprepPropagationReport, test_sysprep_propagation_sandbox()

### Community 319 - "apply_lever_with"
Cohesion: 0.19
Nodes (11): current(), change_lever(), LeverValue, GpuFan, GpuWatts, Overlay, Power, Vendor (+3 more)

### Community 322 - "uninstall_onedrive_safe"
Cohesion: 0.29
Nodes (4): check_onedrive_kfm_active(), find_onedrive_setup_exe(), hold_microsoft_signed(), uninstall_onedrive_safe()

### Community 323 - "PresetKey"
Cohesion: 0.50
Nodes (4): PresetKey, Gaming, LaptopBattery, ProAudio

### Community 325 - "UpdateState"
Cohesion: 0.25
Nodes (8): UpdateState, Checking, Downloading, Failed, Idle, ReadyToRestart, UpdateAvailable, UpToDate

### Community 326 - "UpdateStatus"
Cohesion: 0.29
Nodes (7): UpdateStatus, Available, Checking, Downloading, Idle, ReadyToRestart, UpToDate

### Community 328 - "gpu_fans"
Cohesion: 0.33
Nodes (7): Adapter, gpu(), gpu_fans(), gpu_fans_are_not_listed_twice_and_stay_empty_without_a_source(), same_card(), Fan, Gpu

### Community 329 - "DriverUpdateState"
Cohesion: 0.29
Nodes (7): DriverUpdateState, Downloading, Installed, Installing, ReadyToInstall, UpdateAvailable, UpToDate

### Community 331 - "PdhParkingCollector"
Cohesion: 0.29
Nodes (3): parse_pdh_processor_instance(), PdhParkingCollector, test_nt_cpu_delta_handles_idledisable_and_multigroup()

### Community 332 - "main_window"
Cohesion: 0.40
Nodes (4): focus_window(), attach_window_icon(), EMBEDDED_ICON_BYTES, main_window()

### Community 333 - "AutoGovernor"
Cohesion: 0.33
Nodes (5): AutoGovernor, .DOWN_S, .HEAT_S, .UP_S, load_is_the_busier_of_cpu_and_gpu_and_rises_faster_than_it_falls()

### Community 339 - "OverallHealthGrade"
Cohesion: 0.33
Nodes (5): OverallHealthGrade, Good, NeedsOptimization, Optimal, Suboptimal

### Community 341 - "MemoryTrimResult"
Cohesion: 0.50
Nodes (3): available_physical_ram_kb(), MemoryTrimResult, trim_system_memory_and_cache()

## Knowledge Gaps
- **1660 isolated node(s):** `Easy`, `Advanced`, `EasyDashboard`, `AdvancedMatrix`, `GpuTuning` (+1655 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2789 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **154 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `AppState` connect `AppState` to `spawn_guarded_worker`, `FailAtMutationBackend`, `astar.rs`, `app.rs`, `in_progress_hud.rs`, `gaming.rs`, `AppState`, `WorkerEvent`, `System Architecture Changelog`, `clean_apps.rs`, `UiThemeStyle`, `registry_scanner.rs`, `game_prereqs.rs`, `parking.rs`, `monitor.rs`, `StateLedger`, `ui_render_preview.rs`, `ui_views.rs`, `CoreEvent`, `FeatureInstallState`, `TaskCache`, `net_latency.rs`, `tools/startup.rs`, `thermal.rs`, `app.rs`, `shell.rs`, `ThermalMode`, `ColorScheme`, `.set_status_spec`, `InstalledAppxPackage`, `ui_parity.rs`, `HibernationStatus`, `PdhParkingCollector`, `bugfix_regressions.rs`, `Changelog`, `views/startup.rs`, `fan_modes_background.rs`, `CleanTargetKind`, `parking.rs`, `disks.rs`, `ui_layout_collision.rs`, `dijkstra.rs`, `hardware.rs`, `deserialize`, `.setup`, `ColorScheme`, `diff.rs`, `MaintenanceTaskKind`, `componenthandle`, `windows_repair.rs`, `dns_sandbox_e2e.rs`, `WinBlast Optimizer — Developer & Architecture Guide`, `DriverUpdateItem`, `main.rs`, `Ctx`, `sensors.rs`, `restore_originals`, `dashboard.rs`, `TweakAction`, `hashset`, `.navigate`, `instant_mode.rs`, `planner.rs`, `instant`, `GameOverlaySettings`, `AutoTuneProfile`, `matrix.rs`, `WindowsInfo`, `run_parking_action`, `autounattend.rs`, `cpu.rs`, `SettingValues`, `GameProfile`, `sys_inventory.rs`, `views/latency.rs`, `LiveServiceInfo`, `RestorePoint`, `spawn_guarded_worker`, `tools/automation.rs`, `network_diag.rs`, `LiveGameTelemetry`, `drivers.rs`, `CleanTargetScan`, `PowerSchemeInfo`, `UpdateStatus`, `AutoGovernor`, `MemoryTrimResult`, `LiveServiceInfo`?**
  _High betweenness centrality (0.178) - this node is a cross-community bridge._
- **Are the 30 inferred relationships involving `AppState` (e.g. with `DnsPage` and `WinTuneState`) actually correct?**
  _`AppState` has 30 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Easy`, `Advanced`, `EasyDashboard` to the rest of the system?**
  _1660 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Core UI Internationalization & Text Catalog` be split into smaller, more focused modules?**
  _Cohesion score 0.00315955766192733 - nodes in this community are weakly interconnected._
- **Why does `TextKey` connect `Core UI Internationalization & Text Catalog` to `AutoTuneProfile`, `AppState`, `matrix.rs`, `hardware.rs`, `theme.rs`, `diff.rs`, `gaming.rs`, `views/latency.rs`, `clean_apps.rs`, `Ctx`, `sensors.rs`, `drivers.rs`, `dashboard.rs`, `app.rs`, `shell.rs`, `ColorScheme`, `tweak_explain.rs`, `ui_parity.rs`, `ui_scrollbar_test.rs`, `views/startup.rs`, `planner.rs`?**
  _High betweenness centrality (0.148) - this node is a cross-community bridge._
- **Should `action_button_guarded` be split into smaller, more focused modules?**
  _Cohesion score 0.008298755186721992 - nodes in this community are weakly interconnected._
- **Why does `ViewTextKey` connect `action_button_guarded` to `tweak_explain.rs`, `sensors.rs`, `AppState`, `hardware.rs`, `gaming.rs`, `dashboard.rs`, `componenthandle`?**
  _High betweenness centrality (0.110) - this node is a cross-community bridge._