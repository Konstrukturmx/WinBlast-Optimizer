# Graph Report - WinBlast0  (2026-12-01)

## Corpus Check
- 182 files · ~457,615 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 121 file(s) not represented in the graph (top: .slint 79, .toml 18, .ttf 7)
- WARNING: 121 of 345 files seen (35%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 6417 nodes · 13596 edges · 327 communities (176 shown, 151 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 850 edges (avg confidence: 0.78)
- Token cost: 13,424 input · 14,275 output

## Graph Freshness
- Built from commit: `c087feeb`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Core UI Internationalization & Text Catalog
- action_button_guarded
- spawn_guarded_worker
- AppState
- .Toggle .Set .Apply
- Disk Cleaning & Temporary File Purger
- FailAtMutationBackend
- Integration Suite: Tweak Sandbox E2E
- executor/engine.rs
- astar.rs
- theme.rs
- app.rs
- astar.rs
- power.rs
- in_progress_hud.rs
- full_telemetry_audit_with
- FemtoVGWGPURenderer
- topological_scheduler.rs
- AppState
- spawn_guarded_worker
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
- view_i18n.rs
- WorkerEvent
- registry_scanner.rs
- wintune_catalog.rs
- game_prereqs.rs
- parking.rs
- risk.rs
- monitor.rs
- FailAtMutationBackend
- features_apps.rs
- svc_mutator.rs
- WGPUBackend
- test_wave1_ledger_rollback_and_concurrency_regressions
- vm_wintune.rs
- componenthandle
- ledger
- ui_render_preview.rs
- GLItemRenderer<'a, R>
- ui_views.rs
- LazyPayload
- CoreEvent
- State Ledger & Restore Point Engine
- task_scanner.rs
- driver_update.rs
- real_windows_env.rs
- WinBlast Optimizer
- FilterStrictSelection
- FeatureInstallState
- .take_injected_error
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
- OpenGLBackend
- .setup
- app.rs
- backend.rs
- core/theme.rs
- test_wave1_compound_actions_deep_edge_cases
- shell.rs
- ThermalMode
- diff_sync.rs
- Runtime
- wintune_sandbox_e2e.rs
- SettingState
- apply_lever
- PlatformSecurityInfo
- edge_cases_unorthodox.rs
- FailAtMutationBackend
- tbw.rs
- dns_config.rs
- restore_point.rs
- tweak_explain.rs
- SettingValues
- InstalledAppxPackage
- Project History & Release Version Ledger
- SettingError
- ui_parity.rs
- SegmentPen
- reg_helpers.rs
- window_icon.rs
- HibernationStatus
- PdhParkingCollector
- drivers.rs
- Changelog
- apply_tweak_with
- GameOverlaySettings
- ui_scrollbar_test.rs
- storage.rs
- raster.rs
- tools/game_overlay.rs
- views/startup.rs
- lazy_loader.rs
- GameOverlaySettings
- gaming.rs
- Lever
- reg_helpers.rs
- images.rs
- MonotonicCubicProgress
- adaptive_tuning.rs
- SandboxState
- Ctx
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
- FaultDiagnosticsReport
- .navigate
- ColorScheme
- AutoTuneProfile
- diff.rs
- dns_sandbox_e2e.rs
- tools/automation.rs
- test_disks.ps1
- image_source.rs
- BitSet256
- PresetPackage
- winblast_glyphs.rs
- VendorKind
- super
- app_dns.rs
- src/engine.rs
- WinBlast Optimizer — Developer & Architecture Guide
- MaintenanceTaskKind
- apply_setting
- .brush_to_paint
- sync_vec
- sensors.rs
- process.rs
- network_diag.rs
- TimedCommand
- rollback_entry_unchecked
- BitSet256
- selection_automation_e2e.rs
- Spring
- text_render.rs
- dashboard.rs
- TweakAction
- hashset
- DriverUpdateItem
- normalize_appx_family_name
- planner.rs
- instant
- TextureImporter
- ShelfPacker
- matrix.rs
- trf
- refcell
- run_parking_action
- SandboxEnv
- autounattend.rs
- CachedScanBackend<'a>
- views/latency.rs
- GpuPowerLimits
- StartupEntry
- GameProfile
- LeverValue
- service_scanner.rs
- test_status_i18n_all_languages_and_core_specs
- LiveServiceInfo
- RestorePoint
- StackFmt<N>
- .set_status_spec
- app_wintune.rs
- ActiveDropdown
- UpdateStatus
- serialize
- contrast.rs
- enum_scm_services_by_type
- UpdateState
- PresetKey
- WindowsOptionalFeature
- DriverUpdateState
- StartupSource
- BackendTweakStatus
- MaintenanceTaskStatus
- BitSetIter
- ui_slint/theme.rs
- NodeCost

## God Nodes (most connected - your core abstractions)
1. `TextKey` - 658 edges
2. `AppState` - 370 edges
3. `ViewTextKey` - 249 edges
4. `SystemBackend` - 223 edges
5. `SandboxEnv` - 186 edges
6. `WorkerEvent` - 126 edges
7. `RealBackend` - 115 edges
8. `StatusMessageSpec` - 108 edges
9. `StateLedger` - 86 edges
10. `SlowScanBackend` - 85 edges

## Surprising Connections (you probably didn't know these)
- `WinBlast Optimizer — Developer & Architecture Guide` --references--> `SandboxEnv`  [EXTRACTED]
  DEVELOPMENT.md → src/core/backend.rs
- `Changelog` --references--> `AppState`  [EXTRACTED]
  CHANGELOG.md → src/app.rs
- `WinBlast Optimizer — Developer & Architecture Guide` --references--> `AppState`  [EXTRACTED]
  DEVELOPMENT.md → src/app.rs
- `Changelog` --references--> `SystemBackend`  [EXTRACTED]
  CHANGELOG.md → src/core/backend.rs
- `WinBlast Optimizer — Developer & Architecture Guide` --references--> `SystemBackend`  [EXTRACTED]
  DEVELOPMENT.md → src/core/backend.rs

## Import Cycles
- 1-file cycle: `src/ui_sync/diff_sync.rs -> src/ui_sync/diff_sync.rs`
- 2-file cycle: `src/core/backend.rs -> src/hardware/parking.rs -> src/core/backend.rs`
- 2-file cycle: `src/ui_slint/palette.rs -> src/ui_slint/shell.rs -> src/ui_slint/palette.rs`
- 2-file cycle: `vendor/i-slint-renderer-femtovg/itemrenderer.rs -> vendor/i-slint-renderer-femtovg/lib.rs -> vendor/i-slint-renderer-femtovg/itemrenderer.rs`
- 2-file cycle: `vendor/i-slint-renderer-femtovg/images.rs -> vendor/i-slint-renderer-femtovg/itemrenderer.rs -> vendor/i-slint-renderer-femtovg/images.rs`
- 2-file cycle: `vendor/i-slint-renderer-femtovg/lib.rs -> vendor/i-slint-renderer-femtovg/wgpu.rs -> vendor/i-slint-renderer-femtovg/lib.rs`
- 2-file cycle: `src/backup/restore_point.rs -> src/core/backend.rs -> src/backup/restore_point.rs`
- 3-file cycle: `vendor/i-slint-renderer-femtovg/images.rs -> vendor/i-slint-renderer-femtovg/itemrenderer.rs -> vendor/i-slint-renderer-femtovg/lib.rs -> vendor/i-slint-renderer-femtovg/images.rs`

## Communities (327 total, 151 thin omitted)

### Community 0 - "Core UI Internationalization & Text Catalog"
Cohesion: 0.00
Nodes (633): TextKey, AboutBuiltWith, AboutNew1, AboutNew2, AboutNew3, AboutNew4, AboutNew5, AboutNew6 (+625 more)

### Community 1 - "action_button_guarded"
Cohesion: 0.01
Nodes (241): ViewTextKey, AboutActiveBadge, AboutBullet1, AboutBullet2, AboutBullet3, AboutBullet4, AboutBullet5, AboutBullet6 (+233 more)

### Community 2 - "spawn_guarded_worker"
Cohesion: 0.02
Nodes (93): StatusMessageSpec, ActionMessage, AppxFeatureScanFailed, AppxFeatureScanned, AppxFeatureScanning, AppxUninstalled, AppxUninstallFailed, BaselineResetCompleted (+85 more)

### Community 3 - "AppState"
Cohesion: 0.07
Nodes (22): aot_prewarm_and_zero_alloc_borrowed_reads(), atomic_epoch_invalidation_fences_all_entries_in_o1(), CacheMetrics, CacheMetricsSnapshot, CachePadded, CacheSet, CacheSet<K, V>, CacheSlot (+14 more)

### Community 4 - ".Toggle .Set .Apply"
Cohesion: 0.07
Nodes (42): BLOCKING_FILE_CALLS, BLOCKING_REGISTRY_CALLS, BOUNDS_CHECK_MARKERS, BugRule, IntegerTruncationCast, OutOfBoundsIndexing, UnbufferedBlockingLoop, UncheckedUnwrapOrExpect (+34 more)

### Community 5 - "Disk Cleaning & Temporary File Purger"
Cohesion: 0.04
Nodes (4): AppState, DiskReportLoaded, MemoryTrimmed, PerfBenchmarkCompleted

### Community 8 - "Integration Suite: Tweak Sandbox E2E"
Cohesion: 0.04
Nodes (3): PanickingBackend, SlowScanBackend, test_epoch_and_stale_scan_fencing_preserves_instant_mutation()

### Community 10 - "executor/engine.rs"
Cohesion: 0.10
Nodes (42): is_unsupported_power_guid_error(), escape_pipe(), format_pipe_reg_target(), already_at_target(), apply_action_slice_with(), apply_registry_value(), apply_tweaks_by_id(), apply_tweaks_by_id_with() (+34 more)

### Community 11 - "astar.rs"
Cohesion: 0.15
Nodes (8): AStarNode, AStarPlanner, BitSet256, OptimizationGoal, OptimizationPlan, test_astar_finds_optimal_gaming_path(), test_astar_respects_reboot_constraint(), TweakCandidate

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
Nodes (29): create_and_activate_performance_plan(), fallback_scheme_name(), format_guid(), get_active_power_scheme(), is_on_ac_power(), list_power_schemes(), LocalGuidPtr, map_win32_err() (+21 more)

### Community 16 - "in_progress_hud.rs"
Cohesion: 0.07
Nodes (33): load_embedded_rules(), a1_write_ahead_rows_are_committed(), a2_foreign_prior_types_round_trip_byte_exact(), a2_rollback_removes_created_keys(), a4_reset_to_default_leaves_absent_values_absent(), a4_undo_restores_user_value_not_default(), a5_reapply_records_nothing(), a7_ledger_migration_and_foreign_schema() (+25 more)

### Community 17 - "full_telemetry_audit_with"
Cohesion: 0.05
Nodes (43): UiCommand, ApplyStagedTweaks, AssessSystemHealth, BatchToggleSelectedStartup, BatchToggleSelectedTasks, CreateSystemRestorePoint, DeselectAllCleanTargets, DeselectFilteredTweaks (+35 more)

### Community 18 - "FemtoVGWGPURenderer"
Cohesion: 0.09
Nodes (3): FemtoVGWGPURenderer, FemtoVGWGPURendererExt, wgpu_take_snapshot_pixels()

### Community 19 - "topological_scheduler.rs"
Cohesion: 0.22
Nodes (14): assert_valid_permutation(), position_of(), schedule_optimizations_topological(), test_blocking_reboot_precedes_pure_tail_reboot(), test_cyclic_dependency_lowest_weight_break(), test_diamond_dependency_graph(), test_linear_dependency_sequence(), test_max_capacity_256_nodes() (+6 more)

### Community 20 - "AppState"
Cohesion: 0.15
Nodes (7): AppState, satisfies(), WinTuneOutcome, Bulk, Crashed, Set, Undone

### Community 21 - "spawn_guarded_worker"
Cohesion: 0.09
Nodes (7): spawn_guarded_worker(), DiskTrimCompleted, ExplorerRestarted, FaultActionDone, OneDriveEdgeResult, ScheduledTaskRunResult, record_then_change()

### Community 22 - "load_embedded_rules"
Cohesion: 0.17
Nodes (24): diff(), guard(), hive(), key_values(), Maker, PARKING_SETTINGS, powercfg_q(), probe() (+16 more)

### Community 23 - "updater.rs"
Cohesion: 0.13
Nodes (24): apply_and_restart(), check_latest_release(), clean_exe_path(), CURL_HTTPS_ONLY, download_release_asset(), DOWNLOAD_URL_PREFIX, fetch_url_json(), GhAsset (+16 more)

### Community 24 - "System Architecture Changelog"
Cohesion: 0.06
Nodes (31): ActiveView, AdvancedMatrix, .ALL_VIEWS, AutomationCenter, BackupCenter, CleanAndApps, CoreParking, DiskHealth (+23 more)

### Community 25 - "clean_apps.rs"
Cohesion: 0.17
Nodes (9): CleanAppsSubTab, AppxFeatures, DiskCleaner, WinGetInstaller, CleanAppsView, folded(), format_mb(), target_id() (+1 more)

### Community 26 - "Appx Package() Prefixes"
Cohesion: 0.05
Nodes (4): broadcast_shell_settings_changed(), EnvBlockGuard, HandleCloser, restart_explorer_safely()

### Community 27 - "UiThemeStyle"
Cohesion: 0.06
Nodes (21): ColorScheme, .ALL, CrimsonSunset, CyberIndigo, EmeraldMint, MidnightStealth, style_previews_follow_mode_and_scheme(), SurfaceSpec (+13 more)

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
Cohesion: 0.07
Nodes (27): BinaryReader, DIGEST_LEN, FORMAT_REVISION_V1, HEADER_LEN, MAX_AUTHOR_LEN, MAX_DESCRIPTION_LEN, MAX_OVERRIDE_COUNT, MAX_PACKAGE_BYTES (+19 more)

### Community 32 - "RealBackend"
Cohesion: 0.03
Nodes (3): RealBackend, PowerCapabilities, query_power_capabilities()

### Community 33 - "cleaner.rs"
Cohesion: 0.07
Nodes (31): CleanExecutionReport, CleanTargetKind, .ALL, DeliveryOptimizationCache, Prefetch, RecycleBin, ThumbnailCache, UserTemp (+23 more)

### Community 34 - "view_i18n.rs"
Cohesion: 0.67
Nodes (3): test_view_translations_all_8_languages_complete(), tr_view(), VIEW_TRANSLATIONS

### Community 35 - "WorkerEvent"
Cohesion: 0.04
Nodes (46): Failed, WorkerEvent, AppxAndFeaturesLoaded, AppxBatchRemoved, AppxScanFailed, CleanExecuted, CleanScanFailed, CleanTargetsScanned (+38 more)

### Community 36 - "registry_scanner.rs"
Cohesion: 0.15
Nodes (30): CachedScanBackend, RiskValuation, TweakDefinition, ActionEval, Evaluated, FeatureAuthRequired, SkippedPower, evaluate_single_action() (+22 more)

### Community 37 - "wintune_catalog.rs"
Cohesion: 0.07
Nodes (40): simulate_preset_dry_run(), BuildRange, EMBEDDED, find(), Kind, Choice, Power, LEDGER_PREFIX (+32 more)

### Community 39 - "game_prereqs.rs"
Cohesion: 0.11
Nodes (28): catalog_undetected(), detect_directx_legacy(), detect_dotnet_desktop_8(), detect_dotnet_desktop_9(), detect_dotnet_framework_481(), detect_openal(), detect_vcredist_2015_2022_x64(), detect_vcredist_2015_2022_x86() (+20 more)

### Community 40 - "parking.rs"
Cohesion: 0.10
Nodes (22): RollbackRefreshData, test_gpu_vendor_compatibility(), detect_dxgi_vram_table(), detect_gpus(), detect_vendor(), DetectedGpu, DevInfoGuard, DISPLAY_CLASS_PREFIX (+14 more)

### Community 41 - "risk.rs"
Cohesion: 0.07
Nodes (24): EMBEDDED_CATALOG_AI_PRIVACY_EXT, EMBEDDED_CATALOG_APPX, EMBEDDED_CATALOG_GAMING_LATENCY_ULTRA, EMBEDDED_CATALOG_HARDWARE, EMBEDDED_CATALOG_OS_SETTINGS, EMBEDDED_CATALOG_PERF_POWER_EXT, EMBEDDED_CATALOG_PRIVACY, EMBEDDED_CATALOG_REGISTRY_LAG (+16 more)

### Community 42 - "monitor.rs"
Cohesion: 0.05
Nodes (34): classify_efficiency_records(), query_win32_core_topology(), test_classify_efficiency_records_hybrid_and_non_ht_and_uniform(), test_cpu_detect_host_safe(), Win32CoreTopology, active_logical_core_count(), compute_nt_cpu_deltas(), compute_nt_cpu_deltas_into() (+26 more)

### Community 43 - "FailAtMutationBackend"
Cohesion: 0.09
Nodes (9): is_reversible_action(), LedgerEntry, LedgerEntryView<'a>, StateLedger, .SCHEMA_VERSION, SystemBaseline, test_ledger_crud(), apply_tweak() (+1 more)

### Community 45 - "features_apps.rs"
Cohesion: 0.14
Nodes (19): AI_BLOAT_PREFIXES, check_onedrive_kfm_active(), CURATED_WINGET_APPS, DISM_LOCK, extract_winget_error_detail(), find_onedrive_setup_exe(), is_progress_noise_char(), PROTECTED_CORE_PREFIXES (+11 more)

### Community 46 - "svc_mutator.rs"
Cohesion: 0.10
Nodes (24): test_error_formatting(), test_error_helpers(), WinBlastError, AppX, Backup, Com, Database, DatabaseConversion (+16 more)

### Community 47 - "WGPUBackend"
Cohesion: 0.05
Nodes (16): BeginRendering, Acquired, Skipped, GraphicsBackend, .NAME, WindowSurface, composite_alpha_mode(), FemtoVGRenderer<WGPUBackend> (+8 more)

### Community 49 - "vm_wintune.rs"
Cohesion: 0.13
Nodes (17): guard(), key_dump(), offered(), op_key(), powercfg_value(), reg_query(), run(), sc_start() (+9 more)

### Community 50 - "componenthandle"
Cohesion: 0.11
Nodes (6): AboutView, REPO_NAME, REPO_URL, DiagnosticsView, ISSUES_URL, open_external()

### Community 51 - "ledger"
Cohesion: 0.27
Nodes (27): a_failure_halfway_restores_everything(), a_refused_write_leaves_no_undo_row(), a_value_windows_ignores_is_reported_and_undone(), all_kinds(), all_operation_kinds_round_trip_byte_exact(), build_battery_and_lid_gates(), conditional_keys_are_never_created(), different_entries_bits_and_values_do_not_block_each_other() (+19 more)

### Community 52 - "ui_render_preview.rs"
Cohesion: 0.06
Nodes (12): EngineMode, Instant, Normal, test_unorthodox_concurrent_worker_event_stress(), test_unorthodox_micro_and_ultrawide_viewports(), H, Headless, render_all_views() (+4 more)

### Community 53 - "GLItemRenderer<'a, R>"
Cohesion: 0.05
Nodes (16): append_rect_with_radius_to_path(), blur_and_colorize(), GLItemRenderer<'a, R>, is_drawn_by_wrapping_opacity(), ItemGraphicsCacheEntry, ColorizedImage, ItemGraphicsCacheEntry<R>, Texture (+8 more)

### Community 55 - "ui_views.rs"
Cohesion: 0.10
Nodes (63): about_shows_real_version_and_style_studio_switches_style(), automation_profiles_autotune_trim_health_and_maintenance(), backup_ledger_undo_reverts_an_applied_tweak(), backup_restore_point_profile_and_unattend_roundtrip_in_sandbox(), clean_apps_appx_filter_protected_core_and_selection(), clean_apps_disk_cleaner_scan_toggle_and_clean_in_sandbox(), clean_apps_sub_tabs_drive_state(), clean_apps_winget_catalog_filter_and_selection() (+55 more)

### Community 56 - "LazyPayload"
Cohesion: 0.09
Nodes (12): scan_online_drivers(), background_panic_is_contained_and_clears_in_flight_flag(), background_probe_delivers_payload_without_blocking(), extract_panic_message(), InFlightGuard, LazyLoader, LazyPayload, Bios (+4 more)

### Community 57 - "CoreEvent"
Cohesion: 0.06
Nodes (32): CoreEvent, AutoTuneCompleted, BiosInfoLoaded, CleanerCleanCompleted, CleanerScanCompleted, DiskReportLoaded, DriverScanCompleted, HealthScoreUpdated (+24 more)

### Community 58 - "State Ledger & Restore Point Engine"
Cohesion: 0.16
Nodes (9): appx_package_matches_family(), AppxCache, check_package_removed(), check_package_removed_ps(), split_appx_name_and_publisher(), test_appx_cache_loaded_empty_no_fallback(), test_appx_publisher_suffix_matching(), test_evaluate_package_with_kind_all_cache_branches() (+1 more)

### Community 59 - "task_scanner.rs"
Cohesion: 0.11
Nodes (19): SandboxOp, AppxRemove, BlockHosts, CleanExecuted, ExplorerRestarted, FeatureSet, GpuMsi, PowerCfgSet (+11 more)

### Community 61 - "driver_update.rs"
Cohesion: 0.15
Nodes (21): backup_root(), cim_and_store_json_parse(), compare_versions(), enumerate_pnputil_devices(), enumerate_pnputil_driver_store(), evaluate_version_from_store(), json_items(), json_str() (+13 more)

### Community 62 - "real_windows_env.rs"
Cohesion: 0.08
Nodes (8): is_known_numeric_reg_sz(), test_known_numeric_reg_sz(), FILE_ATTRIBUTE_REPARSE_POINT, HkcuTestEnvGuard, TempTestEnvGuard, test_ntfs_junction_and_readonly_cleanup_sandbox(), test_real_backend_readonly_live_host_audit(), test_real_win32_registry_types_numeric_sz_binary_and_tree_roundtrip()

### Community 63 - "WinBlast Optimizer"
Cohesion: 0.10
Nodes (20): 1. 🦀 Pure-Rust Rune Engine & Zero-Lag GUI, 2. 🛡️ Dual-Layer Transactional Rollback & Safety, 3. ⏱️ NT Kernel Telemetry & Microsecond Latency Suite, 4. 🧠 Intelligent Hardware & CPU Core Parking Engine, Advanced Optimization Matrix (168 Curated Tweaks), Build Commands, Building & Verification, Comprehensive Quality Assurance & Test Matrix (+12 more)

### Community 64 - "FilterStrictSelection"
Cohesion: 0.14
Nodes (7): ConfirmationRequirement, Confirmed, NotRequired, Required, FilterableEntry, FilterStrictSelection, SelectionMetrics

### Community 65 - "FeatureInstallState"
Cohesion: 0.15
Nodes (17): FeatureInstallState, Disabled, DisablePending, Enabled, EnablePending, Removed, OptionalFeatureKind, Capability (+9 more)

### Community 66 - ".take_injected_error"
Cohesion: 0.09
Nodes (3): optional_feature_matches(), SetHags, SetMpo

### Community 67 - "thermal_modes.rs"
Cohesion: 0.08
Nodes (24): ACTION_KIND, ASUS_THROTTLE_POLICY, decide_respects_ceiling_and_heat(), GetOverlayFn, GPU_PL_STATUS, LEDGER_ID, nvidia_smi(), OVERLAY_BALANCED (+16 more)

### Community 68 - "wintune_scanner.rs"
Cohesion: 0.11
Nodes (23): decode_hex(), RegRawSnapshot, split_key(), RegValuePrior, Blocked, CoolingMode, blocked(), ManagedByPolicy (+15 more)

### Community 69 - "autounattend.rs"
Cohesion: 0.08
Nodes (18): OsRequirement, Reversibility, Instant, RequiresLogoff, RequiresPackageReinstall, RequiresReboot, RiskLevel, Extreme (+10 more)

### Community 70 - "TaskCache"
Cohesion: 0.12
Nodes (14): DriverCategory, Audio, Biometric, Bluetooth, Camera, Chipset, Display, Input (+6 more)

### Community 71 - "i-slint-renderer-femtovg/lib.rs"
Cohesion: 0.06
Nodes (8): FemtoVGOpenGLRenderer, FemtoVGOpenGLRendererExt, FemtoVGRenderer<B>, FemtoVGRenderer<opengl::OpenGLBackend>, FemtoVGRendererExt, PhysicalSize, select_render_target(), reset()

### Community 72 - "net_latency.rs"
Cohesion: 0.19
Nodes (10): DpcJitterResult, LatencyBenchmarkSnapshot, measure_dpc_jitter(), PING_TARGETS, PingTarget, probe_network_target(), run_full_latency_benchmark(), TargetPingResult (+2 more)

### Community 73 - "reg_mutator.rs"
Cohesion: 0.21
Nodes (22): normalize_reg_value_name(), delete_key_if_empty(), delete_tree(), delete_value(), delete_value_for_vendor(), delete_value_literal(), REG_DELETE_RIGHT, restore_tree() (+14 more)

### Community 74 - "tools/startup.rs"
Cohesion: 0.18
Nodes (16): CRITICAL_CORE_SERVICES, encode_startup_approved_bytes(), expand_system_root_vars(), expand_system_root_vars_handles_multibyte_paths(), is_microsoft_run_command(), is_microsoft_service_binary(), is_protected_core_service(), list_live_services() (+8 more)

### Community 75 - "ps_runner.rs"
Cohesion: 0.17
Nodes (16): block_telemetry_hosts(), block_telemetry_hosts_in_content(), find_exact_marker_line(), HOSTS_BLOCK_FOOTER, HOSTS_BLOCK_HEADER, hosts_file_path(), hosts_not_yet_blocked(), hosts_not_yet_blocked_lists_only_new_hosts() (+8 more)

### Community 77 - "OpenGLBackend"
Cohesion: 0.06
Nodes (11): FemtoVGRenderer<OpenGLBackend>, GLWindowSurface, Screen, Snapshot, OpenGLBackend, .NAME, OpenGLInterface, SnapshotTargetGuard (+3 more)

### Community 78 - ".setup"
Cohesion: 0.14
Nodes (14): cached_disk_report(), ComponentThermal, NVIDIA_SMI_STATUS, probe_acpi_wmi_and_perf(), probe_gpu_thermals(), read_cpu_temp(), SystemThermalSnapshot, test_thermal_snapshot_read_no_panic() (+6 more)

### Community 79 - "app.rs"
Cohesion: 0.04
Nodes (53): AppMode, Advanced, Easy, BeforeAfterImpact, CleanSortMode, NameAsc, SizeAsc, SizeDesc (+45 more)

### Community 80 - "backend.rs"
Cohesion: 0.05
Nodes (15): MetricsSampler, resolve_persistent_app_dir(), SandboxMetricsSampler, SandboxTempDir, SystemMonitor, temp_ledger(), test_parking_action_fails_closed_when_unreadable(), test_parking_undo_is_pinned_to_original_plan() (+7 more)

### Community 81 - "core/theme.rs"
Cohesion: 0.09
Nodes (40): ACCENT, ACCENT_HOVER, ACCENT_PRESS, accent_stays_distinct_from_danger_and_success(), BADGE_ALPHA, BG_CARD, BG_CARD_HOVER, BG_PRIMARY (+32 more)

### Community 82 - "test_wave1_compound_actions_deep_edge_cases"
Cohesion: 0.11
Nodes (3): RegStringValue, test_wave1_compound_actions_deep_edge_cases(), windowed_games_tweak_keeps_other_directx_settings()

### Community 83 - "shell.rs"
Cohesion: 0.10
Nodes (22): ACTIONS, clean_label(), empty_query_lists_actions_first_without_tweak_row(), every_view_is_listed_once_and_resolves(), item(), MAX_RESULTS, query_matches_are_ranked_and_end_with_tweak_search(), rank() (+14 more)

### Community 84 - "ThermalMode"
Cohesion: 0.10
Nodes (16): AutoGovernor, .CONFIRMATIONS, .MIN_DWELL_S, AutoInput, Load, Temperature, decide(), heat_tweak_order() (+8 more)

### Community 86 - "diff_sync.rs"
Cohesion: 0.16
Nodes (7): MAX_TELEMETRY_CHANNELS, PreInternedStrings, TelemetryChannelSpec, TelemetryDiffSync, TelemetryShadow, TweakDiffSync, TweakStaticDescriptor

### Community 87 - "Runtime"
Cohesion: 0.21
Nodes (14): backup_driver(), download_and_install_driver(), download_and_install_driver_with_progress(), DriverError, BackupFailed, DownloadFailed, InstallFailed, Other (+6 more)

### Community 88 - "wintune_sandbox_e2e.rs"
Cohesion: 0.08
Nodes (41): catalog(), scan_setting(), a_pause_chosen_in_windows_or_expired_is_not_taken_for_ours(), a_script_policy_from_group_policy_is_shown_as_managed(), a_value_that_was_never_set_is_not_guessed(), account_control_is_not_offered_where_windows_ignores_it(), BALANCED, choosing_an_update_pause_again_does_not_restart_it() (+33 more)

### Community 89 - "SettingState"
Cohesion: 0.10
Nodes (21): is_edition_allowed(), matches_edition(), not_applicable(), NotApplicable, Build, Edition, Gpu, Missing (+13 more)

### Community 90 - "apply_lever"
Cohesion: 0.19
Nodes (22): apply_lever(), apply_levers(), automatic_cycling_never_grows_the_ledger(), change_lever(), class1_variants_recorded_when_present(), failed_write_is_reported_and_not_recorded(), lever_of(), open_entries() (+14 more)

### Community 92 - "edge_cases_unorthodox.rs"
Cohesion: 0.19
Nodes (13): apply_legacy_f8_boot_menu(), BitLockerProtectionState, Indeterminate, ProtectedOn, ProtectionOff, BootMenuPolicyResult, AppliedLegacy, RestoredStandard (+5 more)

### Community 94 - "tbw.rs"
Cohesion: 0.12
Nodes (23): controller_variants_without_phison_firmware_are_not_guessed(), crucial_bx100_bx200_are_not_matched(), F1, F6, is_phison_firmware(), is_virtual_disk_model(), known_families_resolve(), lookup_sata_write_counter() (+15 more)

### Community 95 - "dns_config.rs"
Cohesion: 0.11
Nodes (17): DnsSnapshot, DnsState, DohServer, find_adapter(), FIND_DEFAULT, guid_ok(), LEDGER_ID, lookup_works() (+9 more)

### Community 96 - "restore_point.rs"
Cohesion: 0.14
Nodes (10): create_restore_point(), ensure_preflight_restore_point(), ensure_preflight_restore_point_with(), is_recent_restore_point_present_with(), parse_restore_point_time(), protection_enabled(), set_protection(), test_ensure_preflight_restore_point_sandbox() (+2 more)

### Community 97 - "tweak_explain.rs"
Cohesion: 0.13
Nodes (19): accented_languages_are_not_transliterated(), DATA, every_catalog_tweak_has_explanation_and_impact(), every_ledger_action_id_has_explanation(), Explain, get(), Impact, impact() (+11 more)

### Community 98 - "SettingValues"
Cohesion: 0.20
Nodes (12): export_profile(), export_profile_with_settings(), import_profile(), import_profile_with_settings(), test_profile_export_import(), TweakProfile, SettingValues, unattend_tweaks() (+4 more)

### Community 99 - "InstalledAppxPackage"
Cohesion: 0.18
Nodes (7): AppxSafetyTier, AiBloat, Caution, ProtectedCore, SafeBloat, InstalledAppxPackage, list_installed_appx_from_cache()

### Community 100 - "Project History & Release Version Ledger"
Cohesion: 0.27
Nodes (11): apply_chassis_governor(), ChassisProfile, evaluate_chassis_profile(), FormFactor, Desktop, Laptop, Unknown, probe_system_form_factor() (+3 more)

### Community 101 - "SettingError"
Cohesion: 0.12
Nodes (17): SettingError, AboveOther, BelowOther, ChangedLater, ForeignType, ManagedByPolicy, NotAllowed, NotAvailable (+9 more)

### Community 102 - "ui_parity.rs"
Cohesion: 0.15
Nodes (14): changelog_toggle_and_rollback_id_validation(), diff_modal_shows_inspected_tweak_and_closes(), easy_advanced_and_engine_mode_switches(), every_slint_translation_key_exists_in_the_catalogs(), every_theme_combination_reaches_slint(), harness(), hud_follows_background_work_and_can_be_dismissed(), language_switch_relocalizes_live_without_restart() (+6 more)

### Community 104 - "reg_helpers.rs"
Cohesion: 0.29
Nodes (13): decode_hex_rejects_non_ascii_without_panicking(), encode_hex(), is_list_of(), list_items(), list_items_are_edited_without_touching_the_rest(), merge_composite_pair(), merge_list_item(), parse_composite_pairs() (+5 more)

### Community 108 - "drivers.rs"
Cohesion: 0.27
Nodes (3): category_from_id(), DriversView, FILTER_CATEGORIES

### Community 109 - "Changelog"
Cohesion: 0.12
Nodes (16): Added, Changed, Changelog, Fixed, Fixed & Improved, Highlights, v0.1.0] - 2026-10-28, v0.2.0] - 2026-11-03 (+8 more)

### Community 110 - "apply_tweak_with"
Cohesion: 0.22
Nodes (21): apply_tweak_with(), undo_tweak_with(), undo_setting(), a_refused_undo_changes_nothing_at_all(), ac_dc(), battery_levels_keep_their_order(), conditional_tweak_action_is_skipped_without_its_key(), consent_mirrors_follow_their_tweaks_only_where_windows_has_them() (+13 more)

### Community 112 - "ui_scrollbar_test.rs"
Cohesion: 0.25
Nodes (5): I18n, test_all_languages_and_all_keys_exhaustive(), test_i18n_all_languages_populated(), test_left_menu_translations_all_8_languages(), TRANSLATIONS

### Community 113 - "storage.rs"
Cohesion: 0.16
Nodes (18): AdaptiveTuningConfig, apply_adaptive_tuning(), evaluate_adaptive_tuning(), MemoryStats, query_physical_ram(), test_apply_adaptive_tuning_sandbox(), test_evaluate_adaptive_tuning_high_spec_nvme(), test_evaluate_adaptive_tuning_low_spec_hdd() (+10 more)

### Community 114 - "raster.rs"
Cohesion: 0.21
Nodes (13): coverage_equals_exact_area_for_fractional_square(), flattened_circle_area_matches_pi_r_squared(), Flattener, hole_with_opposite_winding_is_empty_and_overlap_is_clamped(), pixel_aligned_square_is_fully_covered_inside_and_empty_outside(), Point, points_outside_the_bitmap_are_clamped_without_panicking(), polygon() (+5 more)

### Community 115 - "tools/game_overlay.rs"
Cohesion: 0.42
Nodes (9): format_sc_output(), output_has_sc_code(), sc_start_mode(), set_service_start_type(), start_service(), stop_service(), validate_service_name(), decode_oem_bytes() (+1 more)

### Community 116 - "views/startup.rs"
Cohesion: 0.10
Nodes (22): StartupSortMode, NameAsc, NameDesc, Source, StatusActiveFirst, StatusInactiveFirst, StartupStatusFilter, ActiveOnly (+14 more)

### Community 117 - "lazy_loader.rs"
Cohesion: 0.20
Nodes (10): DriverProgress, BackingUp, Comparing, Complete, Downloading, Failed, Idle, Installing (+2 more)

### Community 118 - "GameOverlaySettings"
Cohesion: 0.17
Nodes (7): GameOverlaySettings, OverlaySetting, DvrDisabled, GameBarDisabled, GameModeEnabled, read_u32(), write_u32()

### Community 120 - "gaming.rs"
Cohesion: 0.09
Nodes (15): GamingSubTab, FpsBenchmark, GameOverlay, GameProfiles, GameSuitability, LiveMonitor, GameSuitabilityReport, SuitabilityCheck (+7 more)

### Community 121 - "Lever"
Cohesion: 0.12
Nodes (13): Lever, .ALL, Boost, CoolingPolicy, Epp, GpuPower, MaxState, Parking (+5 more)

### Community 122 - "reg_helpers.rs"
Cohesion: 0.22
Nodes (7): PresetCategory, Custom, Gaming, Latency, PowerEfficiency, Privacy, Workstation

### Community 123 - "images.rs"
Cohesion: 0.09
Nodes (13): base_image_flags(), image_buffer_to_image_source(), Texture, Texture<R>, TextureCache, TextureCache<R>, TextureCacheKey, CanvasRc (+5 more)

### Community 124 - "MonotonicCubicProgress"
Cohesion: 0.25
Nodes (4): BatchDescriptor, HudFrame, MAX_BATCHES, MonotonicCubicProgress

### Community 127 - "Ctx"
Cohesion: 0.18
Nodes (3): Ctx, Views, PrivacyView

### Community 129 - "wintune_i18n.rs"
Cohesion: 0.26
Nodes (18): DATA, error_text(), errors_are_localized_with_their_details(), every_text_exists_in_all_languages_and_english_matches(), group(), ledger_title(), option(), owner_title() (+10 more)

### Community 130 - "elevation.rs"
Cohesion: 0.19
Nodes (5): check_elevation(), is_elevated(), is_session_user(), OwnedHandle, token_user_sid()

### Community 131 - "parking.rs"
Cohesion: 0.10
Nodes (22): apply_parking_snapshot(), BALANCED_SCHEME, capture_parking_snapshot(), capture_parking_snapshot_with(), compute_is_fully_unparked(), CoreParkingState, CoreStatus, CPMAXCORES (+14 more)

### Community 132 - "disks.rs"
Cohesion: 0.04
Nodes (49): ata_fixture_goodram_cx400_g2_unknown_unit_is_not_available(), ata_receive_drive_data(), DiskPerformanceSnapshot, DriveSmartData, extract_null_terminated_str(), HandleGuard, hex_fixture(), NOT_REPORTED (+41 more)

### Community 133 - "ui_layout_collision.rs"
Cohesion: 0.20
Nodes (15): check_view(), Harness, harness(), HEIGHT, is_text(), key(), no_text_collisions_or_overflow_at_any_width(), overlap_y() (+7 more)

### Community 134 - "RenderMode"
Cohesion: 0.10
Nodes (21): config(), CONTRAST, DEFAULT_CONTRAST, GENERATION, generation(), MODE, RenderMode, .ALL (+13 more)

### Community 135 - "BackendTweakValue"
Cohesion: 0.17
Nodes (10): StackFmt, BackendTweakValue, Bool, Int, Megabytes, MillisTenths, None, PercentTenths (+2 more)

### Community 136 - "dijkstra.rs"
Cohesion: 0.27
Nodes (8): DijkstraScheduler, ExecutionOrder, ExecutionStep, test_dijkstra_cycle_resolution(), test_dijkstra_dependency_order(), test_dijkstra_empty_schedule(), test_dijkstra_reboot_cost_prioritizes_instant_tweaks(), MAX_NODES

### Community 137 - "task_scanner.rs"
Cohesion: 0.08
Nodes (27): canonical_task_path(), ComGuard, get_task_enabled(), is_disabled_status(), parse_csv_line(), parse_task_state_lines(), query_single_task_detailed(), query_task_via_com() (+19 more)

### Community 138 - "hardware.rs"
Cohesion: 0.23
Nodes (4): cpu_title(), HardwareView, kv(), power_plan_name()

### Community 139 - "FaultDiagnosticsReport"
Cohesion: 0.09
Nodes (17): WorkerDropGuard<P>, acquire_single_instance(), detect_screen_workarea(), main(), run_slint(), show_already_running(), FaultAction, ClearCbsRebootFlags (+9 more)

### Community 141 - ".navigate"
Cohesion: 0.06
Nodes (15): panic_payload_to_string(), BiosInfoLoaded, CpuDetected, DriverScanCompleted, FaultReportLoaded, GameTelemetryProbed, LatencyUpdated, MetricsSnapshot (+7 more)

### Community 143 - "ColorScheme"
Cohesion: 0.12
Nodes (9): MAX_ZOOM, MIN_ZOOM, out_of_range_values_are_clamped(), partial_json_keeps_other_defaults(), roundtrip_via_env_override(), UserSettings, apply_settings(), SlintBridge (+1 more)

### Community 144 - "AutoTuneProfile"
Cohesion: 0.16
Nodes (9): AutoTunePlan, AutoTuneProfile, GamingLowLatency, LaptopBatterySaving, ProAudioDpc, WorkstationStability, create_auto_tune_plan(), test_iso_29119_auto_tune_plan_generation_all_profiles() (+1 more)

### Community 145 - "diff.rs"
Cohesion: 0.28
Nodes (13): diff_pair_card(), diff_single_card(), diff_view(), DiffRow, directed_pair(), header_with_dir(), rows_for(), Tone (+5 more)

### Community 146 - "dns_sandbox_e2e.rs"
Cohesion: 0.15
Nodes (22): apply(), DnsError, Failed, Problem, DnsOutcome, restore(), undo(), write() (+14 more)

### Community 147 - "tools/automation.rs"
Cohesion: 0.12
Nodes (15): assess_system_health(), HealthSeverity, Critical, Info, Warning, MemoryTrimResult, OverallHealthGrade, Good (+7 more)

### Community 148 - "test_disks.ps1"
Cohesion: 0.29
Nodes (5): GpuVendor, Amd, Intel, Nvidia, PresetGuards

### Community 149 - "image_source.rs"
Cohesion: 0.10
Nodes (10): image_tracks_source(), init_offscreen_platform(), OffscreenPlatform, OffscreenWindow, poll_once(), solid_image(), femtovg::renderer::WGPURenderOutput, WGPURenderSource (+2 more)

### Community 150 - "BitSet256"
Cohesion: 0.24
Nodes (6): BitSet256, find_min_weight_cycle_edge(), kahn_schedule(), resolve_cycles(), SccResult, tarjan_scc()

### Community 151 - "PresetPackage"
Cohesion: 0.13
Nodes (19): build_signing_transcript(), compute_sha256(), OverrideKey, ParamValue, Bool, Bytes, I64, Str (+11 more)

### Community 152 - "winblast_glyphs.rs"
Cohesion: 0.11
Nodes (5): GlyphKey, Atlas, ATLAS_SIZE, Slot, try_draw()

### Community 153 - "VendorKind"
Cohesion: 0.18
Nodes (10): powershell(), read_asus(), read_lenovo(), real_set_vendor_fan_mode(), real_vendor_fan_control(), vendor_target(), VendorFan, VendorKind (+2 more)

### Community 154 - "super"
Cohesion: 0.08
Nodes (17): LedgerEntryView, test_windows_info_detect_host(), acquire_registry_mount_privileges(), HiveMountGuard, HiveMountGuard<'a>, propagate_hkcu_dword(), SysprepPropagationReport, test_sysprep_propagation_sandbox() (+9 more)

### Community 155 - "app_dns.rs"
Cohesion: 0.09
Nodes (24): AppState, DnsForm, DnsPage, DnsReport, problem_text(), Work, Apply, Read (+16 more)

### Community 156 - "src/engine.rs"
Cohesion: 0.10
Nodes (23): chinese_font_and_grafted_symbols_rasterize(), contrast_darkens_thin_strokes(), coords_key(), crisp_mode_puts_vertical_stems_on_full_pixels(), darkest_row(), draw(), every_bundled_font_draws_turkish_text_in_every_mode(), flat_bottomed_letters_sit_on_the_baseline_row() (+15 more)

### Community 157 - "WinBlast Optimizer — Developer & Architecture Guide"
Cohesion: 0.18
Nodes (11): Adding a New Declarative Tweak, Checklist for Adding Tweaks:, Coding & Safety Guidelines, WinBlast Optimizer — Developer & Architecture Guide, Key Subsystems:, Running Tests:, System Architecture, Testing with `SystemBackend` & `SandboxEnv` (+3 more)

### Community 158 - "MaintenanceTaskKind"
Cohesion: 0.19
Nodes (9): install_maintenance_task(), is_maintenance_task_installed(), MaintenanceTaskKind, DailyMemoryPurge, TelemetryGuard, WeeklyTempCleaner, query_all_maintenance_tasks(), remove_maintenance_task() (+1 more)

### Community 159 - "apply_setting"
Cohesion: 0.22
Nodes (15): PowerRef, ABSENT_SENTINEL, action_of(), also_kept(), apply_imported(), apply_setting(), blocked_error(), check_order() (+7 more)

### Community 160 - ".brush_to_paint"
Cohesion: 0.14
Nodes (6): GlyphBrush, Fill, Stroke, to_femtovg_color(), to_femtovg_stops(), PhysicalLength

### Community 161 - "sync_vec"
Cohesion: 0.14
Nodes (5): new_model(), sync_vec(), sync_vec_grows_shrinks_and_updates(), AutomationView, BackupView

### Community 163 - "sensors.rs"
Cohesion: 0.18
Nodes (3): DASH, SensorsView, temp_tone()

### Community 165 - "process.rs"
Cohesion: 0.19
Nodes (12): default_timeout(), hand_to_explorer(), known_folder(), known_program_data_dir(), open_url_unelevated(), open_windows_page(), paths_and_unknown_names_are_unchanged(), resolve_program() (+4 more)

### Community 166 - "network_diag.rs"
Cohesion: 0.18
Nodes (6): SilentCommand, DNS_CATALOG, DnsProbeResult, NetworkDiagnostics, query_local_ip(), read_tcp_overrides()

### Community 168 - "TimedCommand"
Cohesion: 0.27
Nodes (4): hung_command_is_stopped_after_its_timeout(), kill_process_tree(), output_is_captured(), TimedCommand

### Community 170 - "rollback_entry_unchecked"
Cohesion: 0.24
Nodes (8): parse_pipe_reg_target(), test_pipe_escape_handles_default_and_backslashes(), unescape_pipe(), delete_created_keys(), LedgerTarget, parse_feature_kind(), parse_power_indices(), rollback_entry_unchecked()

### Community 171 - "BitSet256"
Cohesion: 0.08
Nodes (7): BitSet256, .EMPTY, BitSetIter, CellBitSet256, contains_ascii_icase(), MAX_TWEAKS, WORDS

### Community 182 - "Spring"
Cohesion: 0.16
Nodes (10): EASING_CLASSIC, EASING_COMPACT, EASING_GLASSY, EASING_MATERIALISTIC, EASING_MINIMALISTIC, Spring, .BOUNCY, .NONE (+2 more)

### Community 183 - "text_render.rs"
Cohesion: 0.20
Nodes (13): CJK_SC_FAMILY, DEFAULT_TEXT_CONTRAST, DEFAULT_TEXT_RENDERING, DEFAULT_UI_FONT, effective_family(), font_index(), font_override(), fonts_and_modes_resolve_with_safe_fallbacks() (+5 more)

### Community 184 - "dashboard.rs"
Cohesion: 0.26
Nodes (6): category_buckets(), DashboardView, health_caption(), health_counts(), health_score(), health_tone()

### Community 185 - "TweakAction"
Cohesion: 0.08
Nodes (23): DynamicDwordFormula, LogicalCoreCount, TotalRamInKb, TotalRamInKbPlusMargin, PowerTargetScope, AcAndDc, AcOnly, DcOnly (+15 more)

### Community 186 - "hashset"
Cohesion: 0.32
Nodes (5): ConflictResolution, RavenEngine, test_raven_pareto_dominance(), test_raven_weighted_conflict_resolution(), TweakCriteria

### Community 187 - "DriverUpdateItem"
Cohesion: 0.18
Nodes (6): create_sandbox_test_item(), DriverUpdateItem, scan_online_drivers_with_progress(), test_create_sandbox_item_metadata(), test_driver_sandbox_lifecycle(), test_driver_sandbox_lifecycle_execution()

### Community 188 - "normalize_appx_family_name"
Cohesion: 0.29
Nodes (10): classify_appx_package(), extract_appx_short_name(), is_appx_arch(), is_appx_version(), is_crockford_pub_id(), is_microsoft_appx_publisher(), list_installed_appx_from_cache_with_provisioned(), normalize_appx_family_name() (+2 more)

### Community 256 - "instant"
Cohesion: 0.24
Nodes (6): BenchmarkRunner, BenchmarkScore, disk_read_is_measured(), measure_disk_read_mb_s(), measure_ram_latency_ns(), ram_latency_is_measured_not_fixed()

### Community 257 - "TextureImporter"
Cohesion: 0.31
Nodes (3): femtovg::renderer::OpenGl, femtovg::renderer::WGPURenderer, TextureImporter

### Community 260 - "ShelfPacker"
Cohesion: 0.31
Nodes (5): allocations_never_overlap_and_stay_inside(), PADDING, Shelf, ShelfPacker, too_big_fails_and_reset_frees_space()

### Community 261 - "matrix.rs"
Cohesion: 0.10
Nodes (20): MatrixQuery, MatrixSortMode, Category, Default, NameAsc, NameDesc, Risk, Status (+12 more)

### Community 262 - "trf"
Cohesion: 0.35
Nodes (10): Entry, EXTRA, fill(), index(), is_extra_key(), keys_unique_texts_nonempty_placeholders_consistent(), lookup_and_fill(), placeholders() (+2 more)

### Community 264 - "run_parking_action"
Cohesion: 0.23
Nodes (4): ParkingAction, RestoreStock, UnparkAll, run_parking_action()

### Community 266 - "autounattend.rs"
Cohesion: 0.22
Nodes (14): display_reg_value_name(), escape_win32_quoted_arg(), escape_xml(), format_reg_add_cmd(), format_reg_delete_cmd(), generate_autounattend_xml(), map_hive(), sanitize_computer_name() (+6 more)

### Community 268 - "views/latency.rs"
Cohesion: 0.29
Nodes (5): better(), comparison(), jitter_text(), LatencyView, ping_text()

### Community 270 - "GpuPowerLimits"
Cohesion: 0.31
Nodes (6): gpu_target_watts(), gpu_targets_clamped(), GpuPowerLimits, parse_gpu_power_limits(), real_gpu_power_limits(), real_gpu_power_limits_uncached()

### Community 271 - "StartupEntry"
Cohesion: 0.29
Nodes (6): list_startup_entries(), read_startup_approved_enabled(), scan_run_key(), scan_startup_folder(), scan_uwp_startup_tasks(), StartupEntry

### Community 273 - "LeverValue"
Cohesion: 0.25
Nodes (7): LeverValue, GpuWatts, Overlay, Power, Vendor, restore_from_ledger(), write_lever()

### Community 274 - "service_scanner.rs"
Cohesion: 0.31
Nodes (9): check_service_start_type(), dependents(), evaluate_service(), evaluate_service_value(), evaluate_service_value_with_kind(), get_service_start_type(), start_type_name(), test_evaluate_absent_optional_service() (+1 more)

### Community 275 - "test_status_i18n_all_languages_and_core_specs"
Cohesion: 0.25
Nodes (8): BatchCompleted, HagsUpdated, LanguageChanged, MpoUpdated, ScanCompleted, ScanFailed, test_status_i18n_all_languages_and_core_specs(), test_turkish_language_changed_status_message()

### Community 287 - ".set_status_spec"
Cohesion: 0.07
Nodes (10): PresetKind, Gaming, LaptopBattery, ProAudio, ApplyCompleted, AutoTuneCompleted, BaselineReset, LatencyBenchmarkCompleted (+2 more)

### Community 288 - "app_wintune.rs"
Cohesion: 0.06
Nodes (33): changed_ids(), is_list(), PAGES, power_label(), read_data(), SettingLive, TIME_CHOICES, time_label() (+25 more)

### Community 290 - "ActiveDropdown"
Cohesion: 0.33
Nodes (6): ActiveDropdown, ColorScheme, Language, None, ThemeMode, ThemeStyle

### Community 295 - "UpdateStatus"
Cohesion: 0.29
Nodes (7): UpdateStatus, Available, Checking, Downloading, Idle, ReadyToRestart, UpToDate

### Community 306 - "contrast.rs"
Cohesion: 0.60
Nodes (4): endpoints_are_fixed_and_curve_is_monotonic(), lut(), MAX_GAMMA, zero_contrast_is_identity_and_more_contrast_is_darker()

### Community 307 - "enum_scm_services_by_type"
Cohesion: 0.70
Nodes (3): enum_scm_services_by_type(), query_scm_win32_services(), ScmServiceRecord

### Community 313 - "UpdateState"
Cohesion: 0.25
Nodes (8): UpdateState, Checking, Downloading, Failed, Idle, ReadyToRestart, UpdateAvailable, UpToDate

### Community 314 - "PresetKey"
Cohesion: 0.50
Nodes (4): PresetKey, Gaming, LaptopBattery, ProAudio

### Community 316 - "DriverUpdateState"
Cohesion: 0.29
Nodes (7): DriverUpdateState, Downloading, Installed, Installing, ReadyToInstall, UpdateAvailable, UpToDate

### Community 317 - "StartupSource"
Cohesion: 0.25
Nodes (7): StartupSource, RegistryHkcuRun, RegistryHklmRun, ScheduledTaskLogon, StartupFolderAllUsers, StartupFolderCurrentUser, UwpStartupTask

### Community 318 - "BackendTweakStatus"
Cohesion: 0.22
Nodes (9): BackendTweakStatus, Applied, Failed, Pending, Queued, Running, Skipped, TweakShadow (+1 more)

## Knowledge Gaps
- **1635 isolated node(s):** `CacheSet<K, V>`, `CacheSlot<K, V>`, `AboutBuiltWith`, `AboutNew1`, `AboutNew2` (+1630 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2682 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **151 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `TextKey` connect `Core UI Internationalization & Text Catalog` to `planner.rs`, `Disk Cleaning & Temporary File Purger`, `matrix.rs`, `hardware.rs`, `theme.rs`, `views/latency.rs`, `AutoTuneProfile`, `diff.rs`, `clean_apps.rs`, `UiThemeStyle`, `sync_vec`, `sensors.rs`, `dashboard.rs`, `app.rs`, `shell.rs`, `tweak_explain.rs`, `ui_parity.rs`, `drivers.rs`, `ui_scrollbar_test.rs`, `views/startup.rs`, `gaming.rs`, `Ctx`?**
  _High betweenness centrality (0.215) - this node is a cross-community bridge._
- **Are the 30 inferred relationships involving `AppState` (e.g. with `DnsPage` and `WinTuneState`) actually correct?**
  _`AppState` has 30 INFERRED edges - model-reasoned connections that need verification._
- **What connects `CacheSet<K, V>`, `CacheSlot<K, V>`, `AboutBuiltWith` to the rest of the system?**
  _1635 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Core UI Internationalization & Text Catalog` be split into smaller, more focused modules?**
  _Cohesion score 0.00315955766192733 - nodes in this community are weakly interconnected._
- **Why does `AppState` connect `Disk Cleaning & Temporary File Purger` to `spawn_guarded_worker`, `FailAtMutationBackend`, `astar.rs`, `app.rs`, `in_progress_hud.rs`, `spawn_guarded_worker`, `System Architecture Changelog`, `clean_apps.rs`, `UiThemeStyle`, `cleaner.rs`, `WorkerEvent`, `registry_scanner.rs`, `game_prereqs.rs`, `parking.rs`, `monitor.rs`, `FailAtMutationBackend`, `componenthandle`, `ui_render_preview.rs`, `ui_views.rs`, `LazyPayload`, `CoreEvent`, `TaskCache`, `net_latency.rs`, `.setup`, `app.rs`, `backend.rs`, `shell.rs`, `ThermalMode`, `apply_lever`, `PlatformSecurityInfo`, `tweak_explain.rs`, `SettingValues`, `InstalledAppxPackage`, `ui_parity.rs`, `HibernationStatus`, `PdhParkingCollector`, `drivers.rs`, `Changelog`, `views/startup.rs`, `GameOverlaySettings`, `gaming.rs`, `Ctx`, `parking.rs`, `disks.rs`, `ui_layout_collision.rs`, `dijkstra.rs`, `hardware.rs`, `FaultDiagnosticsReport`, `.navigate`, `ColorScheme`, `AutoTuneProfile`, `diff.rs`, `tools/automation.rs`, `super`, `app_dns.rs`, `WinBlast Optimizer — Developer & Architecture Guide`, `MaintenanceTaskKind`, `sync_vec`, `sensors.rs`, `network_diag.rs`, `dashboard.rs`, `TweakAction`, `hashset`, `DriverUpdateItem`, `planner.rs`, `instant`, `matrix.rs`, `run_parking_action`, `autounattend.rs`, `views/latency.rs`, `StartupEntry`, `GameProfile`, `LiveServiceInfo`, `RestorePoint`, `.set_status_spec`, `app_wintune.rs`, `ActiveDropdown`, `UpdateStatus`, `serialize`, `WindowsOptionalFeature`, `MaintenanceTaskStatus`?**
  _High betweenness centrality (0.180) - this node is a cross-community bridge._
- **Should `action_button_guarded` be split into smaller, more focused modules?**
  _Cohesion score 0.008298755186721992 - nodes in this community are weakly interconnected._
- **Why does `SandboxEnv` connect `SandboxEnv` to `instant`, `ui_layout_collision.rs`, `FailAtMutationBackend`, `Integration Suite: Tweak Sandbox E2E`, `executor/engine.rs`, `FaultDiagnosticsReport`, `GpuPowerLimits`, `in_progress_hud.rs`, `dns_sandbox_e2e.rs`, `tools/automation.rs`, `VendorKind`, `super`, `WinBlast Optimizer — Developer & Architecture Guide`, `MaintenanceTaskKind`, `Win32 Registry Scanner & Mutator`, `app_wintune.rs`, `registry_scanner.rs`, `wintune_catalog.rs`, `network_diag.rs`, `game_prereqs.rs`, `selection_automation_e2e.rs`, `serialize`, `ledger`, `ui_render_preview.rs`, `ui_views.rs`, `CoreEvent`, `DriverUpdateItem`, `MaintenanceTaskStatus`, `.take_injected_error`, `autounattend.rs`, `net_latency.rs`, `.setup`, `backend.rs`, `wintune_sandbox_e2e.rs`, `apply_lever`, `PlatformSecurityInfo`, `edge_cases_unorthodox.rs`, `FailAtMutationBackend`, `dns_config.rs`, `restore_point.rs`, `Project History & Release Version Ledger`, `ui_parity.rs`, `HibernationStatus`, `apply_tweak_with`, `storage.rs`, `SandboxState`?**
  _High betweenness centrality (0.077) - this node is a cross-community bridge._