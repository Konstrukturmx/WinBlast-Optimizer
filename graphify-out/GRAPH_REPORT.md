# Graph Report - WinBlast0  (2026-11-30)

## Corpus Check
- 171 files · ~411,819 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 112 file(s) not represented in the graph (top: .slint 74, .toml 14, .ttf 7)
- WARNING: 112 of 325 files seen (34%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 6052 nodes · 12444 edges · 313 communities (177 shown, 136 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 640 edges (avg confidence: 0.75)
- Token cost: 13,424 input · 14,275 output

## Graph Freshness
- Built from commit: `252b7a4d`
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
- Scandetailkind Appxinstalled Appxinstalledps
- astar.rs
- theme.rs
- app.rs
- astar.rs
- power.rs
- in_progress_hud.rs
- full_telemetry_audit_with
- SandboxEnv
- topological_scheduler.rs
- super
- matrix.rs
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
- componenthandle
- WorkerEvent
- registry_scanner.rs
- wintune_catalog.rs
- game_prereqs.rs
- parking.rs
- risk.rs
- ps_runner.rs
- FailAtMutationBackend
- features_apps.rs
- svc_mutator.rs
- WGPUBackend
- test_wave1_ledger_rollback_and_concurrency_regressions
- TweakAction
- updater.rs
- .take_injected_error
- ui_render_preview.rs
- GLItemRenderer<'a, R>
- ui_views.rs
- driver_update.rs
- probe_physical_drive
- State Ledger & Restore Point Engine
- task_scanner.rs
- spawn_guarded_worker
- driver_update.rs
- real_windows_env.rs
- WinBlast Optimizer
- FilterStrictSelection
- FeatureInstallState
- ColorScheme
- thermal_modes.rs
- wintune_scanner.rs
- dijkstra.rs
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
- shell.rs
- ThermalMode
- diff_sync.rs
- Runtime
- apply_setting
- wgpu.rs
- FailAtMutationBackend
- wintune_sandbox_e2e.rs
- edge_cases_unorthodox.rs
- FeatureInstallState
- tbw.rs
- RestorePoint
- decode_oem_bytes
- TimedCommand
- DriveMediaKind
- InstalledAppxPackage
- Project History & Release Version Ledger
- StartupEntry
- ui_parity.rs
- draw
- Texture
- window_icon.rs
- HibernationStatus
- PdhParkingCollector
- UpdateStatus
- Changelog
- AutoTuneProfile
- GameOverlaySettings
- ui_scrollbar_test.rs
- storage.rs
- raster.rs
- tools/game_overlay.rs
- views/startup.rs
- lazy_loader.rs
- TaskCache
- gaming.rs
- sync_vec
- reg_helpers.rs
- images.rs
- MonotonicCubicProgress
- adaptive_tuning.rs
- BitSet256
- ui_slint/i18n.rs
- SystemMetrics
- elevation.rs
- parking.rs
- DiskSubsystemReport
- ui_layout_collision.rs
- RenderMode
- BackendTweakValue
- dijkstra.rs
- task_scanner.rs
- hardware.rs
- FaultDiagnosticsReport
- RegRawSnapshot
- ColorScheme
- hashmap
- diff.rs
- views/latency.rs
- tools/automation.rs
- test_disks.ps1
- image_source.rs
- apply_lever
- DriverUpdateItem
- winblast_glyphs.rs
- disks.rs
- windows_repair.rs
- BackendTweakStatus
- src/engine.rs
- WinBlast Optimizer — Developer & Architecture Guide
- .sample
- views/network_diag.rs
- .brush_to_paint
- font_coverage.rs
- sync_vec
- process.rs
- network_diag.rs
- SystemHealthAssessment
- UserSettings
- BitSet256
- drivers.rs
- Lever
- text_render.rs
- .sample
- Spring
- VendorKind
- normalize_appx_family_name
- .navigate
- instant
- TextureImporter
- ShelfPacker
- views/gpu.rs
- hashmap
- extra_i18n.rs
- run_parking_action
- .state_read
- DriverUpdateState
- TaskCache
- enum_scm_services_by_type
- GpuPowerLimits
- contrast.rs
- PlatformSecurityInfo
- BitSetIter
- bitops.rs
- service_scanner.rs
- LeverValue
- PowerSchemeInfo
- sysprep_engine.rs
- LiveScheduledTaskInfo
- PdhParkingCollector
- UpdateState
- wintune_engine.rs
- Page
- SignaturePolicy
- TextEngine
- PowerCapabilities
- LiveGameTelemetry
- NodeCost
- OptionalFeatureKind
- PresetKey
- ui_slint/theme.rs

## God Nodes (most connected - your core abstractions)
1. `TextKey` - 658 edges
2. `AppState` - 362 edges
3. `ViewTextKey` - 249 edges
4. `SystemBackend` - 202 edges
5. `SandboxEnv` - 173 edges
6. `WorkerEvent` - 119 edges
7. `StatusMessageSpec` - 108 edges
8. `RealBackend` - 106 edges
9. `SlowScanBackend` - 85 edges
10. `PanickingBackend` - 81 edges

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

## Communities (313 total, 136 thin omitted)

### Community 0 - "Core UI Internationalization & Text Catalog"
Cohesion: 0.00
Nodes (633): TextKey, AboutBuiltWith, AboutNew1, AboutNew2, AboutNew3, AboutNew4, AboutNew5, AboutNew6 (+625 more)

### Community 1 - "action_button_guarded"
Cohesion: 0.01
Nodes (241): ViewTextKey, AboutActiveBadge, AboutBullet1, AboutBullet2, AboutBullet3, AboutBullet4, AboutBullet5, AboutBullet6 (+233 more)

### Community 2 - "spawn_guarded_worker"
Cohesion: 0.02
Nodes (99): StatusMessageSpec, ActionMessage, AppxFeatureScanFailed, AppxFeatureScanned, AppxFeatureScanning, AppxUninstalled, AppxUninstallFailed, BaselineResetCompleted (+91 more)

### Community 3 - "AppState"
Cohesion: 0.07
Nodes (22): aot_prewarm_and_zero_alloc_borrowed_reads(), atomic_epoch_invalidation_fences_all_entries_in_o1(), CacheMetrics, CacheMetricsSnapshot, CachePadded, CacheSet, CacheSet<K, V>, CacheSlot (+14 more)

### Community 4 - ".Toggle .Set .Apply"
Cohesion: 0.07
Nodes (42): BLOCKING_FILE_CALLS, BLOCKING_REGISTRY_CALLS, BOUNDS_CHECK_MARKERS, BugRule, IntegerTruncationCast, OutOfBoundsIndexing, UnbufferedBlockingLoop, UncheckedUnwrapOrExpect (+34 more)

### Community 5 - "Disk Cleaning & Temporary File Purger"
Cohesion: 0.03
Nodes (8): AppState, StartupStatusFilter, ActiveOnly, All, InactiveOnly, AutoTuneCompleted, DiskReportLoaded, MemoryTrimmed

### Community 6 - "FailAtMutationBackend"
Cohesion: 0.03
Nodes (3): run_thermal_mode(), SystemBackend, GameProfile

### Community 8 - "Integration Suite: Tweak Sandbox E2E"
Cohesion: 0.06
Nodes (3): PanickingBackend, SlowScanBackend, test_epoch_and_stale_scan_fencing_preserves_instant_mutation()

### Community 10 - "Scandetailkind Appxinstalled Appxinstalledps"
Cohesion: 0.07
Nodes (52): escape_pipe(), format_pipe_reg_target(), parse_pipe_reg_target(), test_pipe_escape_handles_default_and_backslashes(), unescape_pipe(), PowerTargetScope, AcAndDc, AcOnly (+44 more)

### Community 11 - "astar.rs"
Cohesion: 0.15
Nodes (8): AStarNode, AStarPlanner, BitSet256, OptimizationGoal, OptimizationPlan, test_astar_finds_optimal_gaming_path(), test_astar_respects_reboot_constraint(), TweakCandidate

### Community 12 - "theme.rs"
Cohesion: 0.06
Nodes (46): ADMIN_RUN_MSG, ERROR_PREFIX_TABLE, fmt1(), fmt2(), fmt3(), KFM_REDIRECT_MSG, localize_error_text(), localize_feature_install_state() (+38 more)

### Community 13 - "app.rs"
Cohesion: 0.07
Nodes (46): Language, .ALL, Chinese, English, French, German, Japanese, Russian (+38 more)

### Community 14 - "astar.rs"
Cohesion: 0.04
Nodes (49): ScanDetailKind, AppxInstalled, AppxInstalledPs, AppxNoPackage, AppxRemovedOptimized, AppxRemovedPs, BinaryMatch, BinaryNotConfigured (+41 more)

### Community 15 - "power.rs"
Cohesion: 0.08
Nodes (26): create_and_activate_performance_plan(), fallback_scheme_name(), format_guid(), get_active_power_scheme(), is_on_ac_power(), list_power_schemes(), LocalGuidPtr, map_win32_err() (+18 more)

### Community 16 - "in_progress_hud.rs"
Cohesion: 0.06
Nodes (39): simulate_preset_dry_run(), test_simulate_preset_dry_run_with_catalog(), RegStringValue, load_embedded_rules(), apply_tweak_with(), test_apply_tweak_fallback_execution(), a1_write_ahead_rows_are_committed(), a2_foreign_prior_types_round_trip_byte_exact() (+31 more)

### Community 17 - "full_telemetry_audit_with"
Cohesion: 0.05
Nodes (43): UiCommand, ApplyStagedTweaks, AssessSystemHealth, BatchToggleSelectedStartup, BatchToggleSelectedTasks, CreateSystemRestorePoint, DeselectAllCleanTargets, DeselectFilteredTweaks (+35 more)

### Community 19 - "topological_scheduler.rs"
Cohesion: 0.22
Nodes (14): assert_valid_permutation(), position_of(), schedule_optimizations_topological(), test_blocking_reboot_precedes_pure_tail_reboot(), test_cyclic_dependency_lowest_weight_break(), test_diamond_dependency_graph(), test_linear_dependency_sequence(), test_max_capacity_256_nodes() (+6 more)

### Community 20 - "super"
Cohesion: 0.07
Nodes (11): PresetKind, Gaming, LaptopBattery, ProAudio, ApplyCompleted, BaselineReset, LatencyBenchmarkCompleted, PerfBenchmarkCompleted (+3 more)

### Community 21 - "matrix.rs"
Cohesion: 0.11
Nodes (19): MatrixQuery, MatrixSortMode, Category, Default, NameAsc, NameDesc, Risk, Status (+11 more)

### Community 22 - "load_embedded_rules"
Cohesion: 0.14
Nodes (23): diff(), guard(), hive(), key_values(), Maker, PARKING_SETTINGS, powercfg_q(), probe() (+15 more)

### Community 23 - "updater.rs"
Cohesion: 0.13
Nodes (24): apply_and_restart(), check_latest_release(), clean_exe_path(), CURL_HTTPS_ONLY, download_release_asset(), DOWNLOAD_URL_PREFIX, fetch_url_json(), GhAsset (+16 more)

### Community 24 - "System Architecture Changelog"
Cohesion: 0.06
Nodes (30): ActiveView, AdvancedMatrix, .ALL_VIEWS, AutomationCenter, BackupCenter, CleanAndApps, CoreParking, DiskHealth (+22 more)

### Community 25 - "clean_apps.rs"
Cohesion: 0.17
Nodes (9): CleanAppsSubTab, AppxFeatures, DiskCleaner, WinGetInstaller, CleanAppsView, folded(), format_mb(), target_id() (+1 more)

### Community 26 - "Appx Package() Prefixes"
Cohesion: 0.05
Nodes (4): broadcast_shell_settings_changed(), EnvBlockGuard, HandleCloser, restart_explorer_safely()

### Community 27 - "UiThemeStyle"
Cohesion: 0.10
Nodes (11): style_previews_follow_mode_and_scheme(), SurfaceSpec, ThemePalette, UiThemeStyle, .ALL, Classic, Compact, Glassy (+3 more)

### Community 28 - "GPU Silicon & Hardware Tuning Policies"
Cohesion: 0.12
Nodes (24): lookup(), tweak_description(), tweak_title(), lookup(), tweak_description(), tweak_title(), lookup(), tweak_description() (+16 more)

### Community 29 - "Hardware Diagnostics & GPU Silicon Tuning"
Cohesion: 0.07
Nodes (31): PresetError, CollectionTooLarge, ConflictingTweaks, DependencyUnsatisfied, DigestMismatch, DuplicateTweakId, EmptyField, ExecutionFailed (+23 more)

### Community 30 - "registry_scanner.rs"
Cohesion: 0.09
Nodes (31): Result, check_dword(), connected_monitor_ids(), DISPLAY_CLASS_LOWER, evaluate_dword(), evaluate_dword_value(), evaluate_dword_value_with_kind(), get_binary() (+23 more)

### Community 31 - "Win32 Registry Scanner & Mutator"
Cohesion: 0.08
Nodes (23): BinaryReader, DIGEST_LEN, FORMAT_REVISION_V1, HEADER_LEN, MAX_AUTHOR_LEN, MAX_DESCRIPTION_LEN, MAX_OVERRIDE_COUNT, MAX_PACKAGE_BYTES (+15 more)

### Community 33 - "cleaner.rs"
Cohesion: 0.07
Nodes (31): CleanExecutionReport, CleanTargetKind, .ALL, DeliveryOptimizationCache, Prefetch, RecycleBin, ThumbnailCache, UserTemp (+23 more)

### Community 34 - "componenthandle"
Cohesion: 0.11
Nodes (6): AboutView, REPO_NAME, REPO_URL, DiagnosticsView, ISSUES_URL, open_external()

### Community 35 - "WorkerEvent"
Cohesion: 0.04
Nodes (45): Failed, WorkerEvent, AppxAndFeaturesLoaded, AppxBatchRemoved, AppxScanFailed, CleanExecuted, CleanScanFailed, CleanTargetsScanned (+37 more)

### Community 36 - "registry_scanner.rs"
Cohesion: 0.07
Nodes (49): CachedScanBackend, is_unsupported_power_guid_error(), DynamicDwordFormula, LogicalCoreCount, TotalRamInKb, TotalRamInKbPlusMargin, ActionEval, Evaluated (+41 more)

### Community 37 - "wintune_catalog.rs"
Cohesion: 0.07
Nodes (38): BuildRange, catalog(), EMBEDDED, find(), Kind, Choice, Power, LEDGER_PREFIX (+30 more)

### Community 39 - "game_prereqs.rs"
Cohesion: 0.11
Nodes (28): catalog_undetected(), detect_directx_legacy(), detect_dotnet_desktop_8(), detect_dotnet_desktop_9(), detect_dotnet_framework_481(), detect_openal(), detect_vcredist_2015_2022_x64(), detect_vcredist_2015_2022_x86() (+20 more)

### Community 40 - "parking.rs"
Cohesion: 0.09
Nodes (22): RollbackRefreshData, test_gpu_vendor_compatibility(), detect_dxgi_vram_table(), detect_gpus(), detect_vendor(), DetectedGpu, DevInfoGuard, DISPLAY_CLASS_PREFIX (+14 more)

### Community 41 - "risk.rs"
Cohesion: 0.05
Nodes (32): EMBEDDED_CATALOG_AI_PRIVACY_EXT, EMBEDDED_CATALOG_APPX, EMBEDDED_CATALOG_GAMING_LATENCY_ULTRA, EMBEDDED_CATALOG_HARDWARE, EMBEDDED_CATALOG_OS_SETTINGS, EMBEDDED_CATALOG_PERF_POWER_EXT, EMBEDDED_CATALOG_PRIVACY, EMBEDDED_CATALOG_REGISTRY_LAG (+24 more)

### Community 42 - "ps_runner.rs"
Cohesion: 0.09
Nodes (12): CPU_SAMPLE_MIN_INTERVAL, GetPerformanceInfo(), NtQueryTimerResolution(), PerformanceInformation, query_nt_timer_resolution(), query_system_perf_info(), query_system_process_and_thread_counts(), query_system_thread_count() (+4 more)

### Community 43 - "FailAtMutationBackend"
Cohesion: 0.09
Nodes (10): is_reversible_action(), LedgerEntry, LedgerEntryView<'a>, StateLedger, .SCHEMA_VERSION, SystemBaseline, test_ledger_crud(), apply_tweak() (+2 more)

### Community 45 - "features_apps.rs"
Cohesion: 0.15
Nodes (18): AI_BLOAT_PREFIXES, check_onedrive_kfm_active(), CURATED_WINGET_APPS, DISM_LOCK, extract_winget_error_detail(), find_onedrive_setup_exe(), is_progress_noise_char(), PROTECTED_CORE_PREFIXES (+10 more)

### Community 46 - "svc_mutator.rs"
Cohesion: 0.11
Nodes (23): test_error_formatting(), test_error_helpers(), WinBlastError, AppX, Backup, Com, Database, DatabaseConversion (+15 more)

### Community 47 - "WGPUBackend"
Cohesion: 0.05
Nodes (20): BeginRendering, Acquired, Skipped, GraphicsBackend, .NAME, WindowSurface, composite_alpha_mode(), femtovg::renderer::WGPURenderOutput (+12 more)

### Community 49 - "TweakAction"
Cohesion: 0.14
Nodes (14): TweakAction, AppXPackage, CompositeStringKey, PowerCfgSetting, RegistryBinaryBit, RegistryDelete, RegistryDeleteTree, RegistryDword (+6 more)

### Community 50 - "updater.rs"
Cohesion: 0.17
Nodes (13): build_signing_transcript(), compute_sha256(), OverrideKey, U64, PresetGuards, PresetMetadata, PresetPackage, sample_metadata() (+5 more)

### Community 52 - "ui_render_preview.rs"
Cohesion: 0.06
Nodes (10): EngineMode, Instant, Normal, test_unorthodox_micro_and_ultrawide_viewports(), H, Headless, render_all_views(), render_preview_frames() (+2 more)

### Community 53 - "GLItemRenderer<'a, R>"
Cohesion: 0.05
Nodes (9): append_rect_with_radius_to_path(), GLItemRenderer<'a, R>, is_drawn_by_wrapping_opacity(), passes_to_wrapped_backdrop_blur(), rect_to_path(), rect_with_radius_to_path(), PhysicalBorderRadius, PhysicalPoint (+1 more)

### Community 55 - "ui_views.rs"
Cohesion: 0.13
Nodes (46): about_shows_real_version_and_style_studio_switches_style(), automation_profiles_autotune_trim_health_and_maintenance(), backup_ledger_undo_reverts_an_applied_tweak(), backup_restore_point_profile_and_unattend_roundtrip_in_sandbox(), clean_apps_appx_filter_protected_core_and_selection(), clean_apps_disk_cleaner_scan_toggle_and_clean_in_sandbox(), clean_apps_sub_tabs_drive_state(), clean_apps_winget_catalog_filter_and_selection() (+38 more)

### Community 56 - "driver_update.rs"
Cohesion: 0.10
Nodes (11): background_panic_is_contained_and_clears_in_flight_flag(), background_probe_delivers_payload_without_blocking(), extract_panic_message(), InFlightGuard, LazyLoader, LazyPayload, Bios, Disks (+3 more)

### Community 57 - "probe_physical_drive"
Cohesion: 0.08
Nodes (25): CoreEvent, AutoTuneCompleted, BiosInfoLoaded, CleanerCleanCompleted, CleanerScanCompleted, DiskReportLoaded, DriverScanCompleted, HealthScoreUpdated (+17 more)

### Community 58 - "State Ledger & Restore Point Engine"
Cohesion: 0.16
Nodes (9): appx_package_matches_family(), AppxCache, check_package_removed(), check_package_removed_ps(), split_appx_name_and_publisher(), test_appx_cache_loaded_empty_no_fallback(), test_appx_publisher_suffix_matching(), test_evaluate_package_with_kind_all_cache_branches() (+1 more)

### Community 59 - "task_scanner.rs"
Cohesion: 0.09
Nodes (22): SandboxOp, AppxRemove, BlockHosts, CleanExecuted, CreateRestorePoint, ExplorerRestarted, FeatureSet, GpuMsi (+14 more)

### Community 60 - "spawn_guarded_worker"
Cohesion: 0.09
Nodes (6): spawn_guarded_worker(), FaultActionDone, NetworkActionDone, OneDriveEdgeResult, ScheduledTaskRunResult, record_then_change()

### Community 61 - "driver_update.rs"
Cohesion: 0.15
Nodes (21): backup_root(), cim_and_store_json_parse(), compare_versions(), enumerate_pnputil_devices(), enumerate_pnputil_driver_store(), evaluate_version_from_store(), json_items(), json_str() (+13 more)

### Community 62 - "real_windows_env.rs"
Cohesion: 0.10
Nodes (6): FILE_ATTRIBUTE_REPARSE_POINT, HkcuTestEnvGuard, TempTestEnvGuard, test_ntfs_junction_and_readonly_cleanup_sandbox(), test_real_win32_registry_types_numeric_sz_binary_and_tree_roundtrip(), wintune_real_readers_are_consistent()

### Community 63 - "WinBlast Optimizer"
Cohesion: 0.10
Nodes (20): 1. 🦀 Pure-Rust Rune Engine & Zero-Lag GUI, 2. 🛡️ Dual-Layer Transactional Rollback & Safety, 3. ⏱️ NT Kernel Telemetry & Microsecond Latency Suite, 4. 🧠 Intelligent Hardware & CPU Core Parking Engine, Advanced Optimization Matrix (168 Curated Tweaks), Build Commands, Building & Verification, Comprehensive Quality Assurance & Test Matrix (+12 more)

### Community 64 - "FilterStrictSelection"
Cohesion: 0.14
Nodes (7): ConfirmationRequirement, Confirmed, NotRequired, Required, FilterableEntry, FilterStrictSelection, SelectionMetrics

### Community 65 - "FeatureInstallState"
Cohesion: 0.16
Nodes (15): FeatureInstallState, Disabled, DisablePending, Enabled, EnablePending, Removed, curated_windows_features_meta(), dism_error_from_output() (+7 more)

### Community 66 - "ColorScheme"
Cohesion: 0.11
Nodes (12): accent_stays_distinct_from_danger_and_success(), ColorScheme, .ALL, CrimsonSunset, CyberIndigo, EmeraldMint, MidnightStealth, SchemeSpec (+4 more)

### Community 67 - "thermal_modes.rs"
Cohesion: 0.08
Nodes (24): ACTION_KIND, ASUS_THROTTLE_POLICY, decide_respects_ceiling_and_heat(), GetOverlayFn, GPU_PL_STATUS, LEDGER_ID, nvidia_smi(), OVERLAY_BALANCED (+16 more)

### Community 68 - "wintune_scanner.rs"
Cohesion: 0.11
Nodes (31): split_key(), blocked_error(), Blocked, blocked(), ManagedByPolicy, OtherUser, match_op(), not_applicable() (+23 more)

### Community 69 - "dijkstra.rs"
Cohesion: 0.18
Nodes (15): display_reg_value_name(), test_risk_valuation(), escape_win32_quoted_arg(), escape_xml(), format_reg_add_cmd(), format_reg_delete_cmd(), generate_autounattend_xml(), map_hive() (+7 more)

### Community 70 - "TaskCache"
Cohesion: 0.12
Nodes (14): DriverCategory, Audio, Biometric, Bluetooth, Camera, Chipset, Display, Input (+6 more)

### Community 71 - "i-slint-renderer-femtovg/lib.rs"
Cohesion: 0.06
Nodes (7): FemtoVGOpenGLRenderer, FemtoVGOpenGLRendererExt, FemtoVGRenderer<B>, FemtoVGRenderer<opengl::OpenGLBackend>, FemtoVGRendererExt, PhysicalSize, select_render_target()

### Community 72 - "net_latency.rs"
Cohesion: 0.19
Nodes (10): DpcJitterResult, LatencyBenchmarkSnapshot, measure_dpc_jitter(), PING_TARGETS, PingTarget, probe_network_target(), run_full_latency_benchmark(), TargetPingResult (+2 more)

### Community 73 - "reg_mutator.rs"
Cohesion: 0.19
Nodes (24): is_known_numeric_reg_sz(), test_known_numeric_reg_sz(), normalize_reg_value_name(), delete_key_if_empty(), delete_tree(), delete_value(), delete_value_for_vendor(), delete_value_literal() (+16 more)

### Community 74 - "tools/startup.rs"
Cohesion: 0.19
Nodes (14): CRITICAL_CORE_SERVICES, encode_startup_approved_bytes(), expand_system_root_vars(), expand_system_root_vars_handles_multibyte_paths(), is_microsoft_run_command(), is_microsoft_service_binary(), is_protected_core_service(), list_live_services() (+6 more)

### Community 75 - "ps_runner.rs"
Cohesion: 0.11
Nodes (17): block_telemetry_hosts(), block_telemetry_hosts_in_content(), find_exact_marker_line(), HOSTS_BLOCK_FOOTER, HOSTS_BLOCK_HEADER, hosts_file_path(), hosts_not_yet_blocked(), hosts_not_yet_blocked_lists_only_new_hosts() (+9 more)

### Community 76 - "PlatformSecurityInfo"
Cohesion: 0.25
Nodes (6): BinaryReader<'a>, ParamValue, Bool, Bytes, I64, Str

### Community 77 - "OpenGLBackend"
Cohesion: 0.06
Nodes (11): FemtoVGRenderer<OpenGLBackend>, GLWindowSurface, Screen, Snapshot, OpenGLBackend, .NAME, OpenGLInterface, SnapshotTargetGuard (+3 more)

### Community 78 - ".setup"
Cohesion: 0.14
Nodes (14): cached_disk_report(), ComponentThermal, NVIDIA_SMI_STATUS, probe_acpi_wmi_and_perf(), probe_gpu_thermals(), read_cpu_temp(), SystemThermalSnapshot, test_thermal_snapshot_read_no_panic() (+6 more)

### Community 79 - "app.rs"
Cohesion: 0.04
Nodes (58): ActiveDropdown, ColorScheme, Language, None, ThemeMode, ThemeStyle, BeforeAfterImpact, CleanSortMode (+50 more)

### Community 80 - "backend.rs"
Cohesion: 0.11
Nodes (9): optional_feature_matches(), SandboxMetricsSampler, SandboxTempDir, temp_ledger(), test_parking_action_fails_closed_when_unreadable(), test_parking_undo_is_pinned_to_original_plan(), test_restore_stock_allows_parking_and_is_undoable(), test_sandbox_core_parking_labels_metrics_and_power_sync() (+1 more)

### Community 81 - "core/theme.rs"
Cohesion: 0.10
Nodes (38): ACCENT, ACCENT_HOVER, ACCENT_PRESS, BADGE_ALPHA, BG_CARD, BG_CARD_HOVER, BG_PRIMARY, BG_SIDEBAR (+30 more)

### Community 83 - "shell.rs"
Cohesion: 0.14
Nodes (12): every_view_is_listed_once_and_resolves(), _assert_model_types(), elapsed_formatting(), every_view_name_resolves(), format_elapsed(), LANGUAGE_EN_NAMES, MAX_TOASTS, Shell (+4 more)

### Community 84 - "ThermalMode"
Cohesion: 0.10
Nodes (16): AutoGovernor, .CONFIRMATIONS, .MIN_DWELL_S, AutoInput, Load, Temperature, decide(), heat_tweak_order() (+8 more)

### Community 86 - "diff_sync.rs"
Cohesion: 0.16
Nodes (7): MAX_TELEMETRY_CHANNELS, PreInternedStrings, TelemetryChannelSpec, TelemetryDiffSync, TelemetryShadow, TweakDiffSync, TweakStaticDescriptor

### Community 87 - "Runtime"
Cohesion: 0.22
Nodes (13): backup_driver(), download_and_install_driver_with_progress(), DriverError, BackupFailed, DownloadFailed, InstallFailed, Other, ScanFailed (+5 more)

### Community 88 - "apply_setting"
Cohesion: 0.26
Nodes (32): apply_setting(), undo_setting(), a_failure_halfway_restores_everything(), a_refused_write_leaves_no_undo_row(), a_value_windows_ignores_is_reported_and_undone(), all_kinds(), all_operation_kinds_round_trip_byte_exact(), build_battery_and_lid_gates() (+24 more)

### Community 89 - "wgpu.rs"
Cohesion: 0.09
Nodes (3): FemtoVGWGPURenderer, FemtoVGWGPURendererExt, wgpu_take_snapshot_pixels()

### Community 91 - "wintune_sandbox_e2e.rs"
Cohesion: 0.08
Nodes (11): undo_tweak_with(), a_refused_undo_changes_nothing_at_all(), BALANCED, conditional_tweak_action_is_skipped_without_its_key(), DISPLAY_SET, DISPLAY_SUB, KEY, tweak() (+3 more)

### Community 92 - "edge_cases_unorthodox.rs"
Cohesion: 0.19
Nodes (13): apply_legacy_f8_boot_menu(), BitLockerProtectionState, Indeterminate, ProtectedOn, ProtectionOff, BootMenuPolicyResult, AppliedLegacy, RestoredStandard (+5 more)

### Community 93 - "FeatureInstallState"
Cohesion: 0.43
Nodes (5): classify_efficiency_records(), query_win32_core_topology(), test_classify_efficiency_records_hybrid_and_non_ht_and_uniform(), test_cpu_detect_host_safe(), Win32CoreTopology

### Community 94 - "tbw.rs"
Cohesion: 0.12
Nodes (23): controller_variants_without_phison_firmware_are_not_guessed(), crucial_bx100_bx200_are_not_matched(), F1, F6, is_phison_firmware(), is_virtual_disk_model(), known_families_resolve(), lookup_sata_write_counter() (+15 more)

### Community 96 - "decode_oem_bytes"
Cohesion: 0.25
Nodes (8): create_restore_point(), ensure_preflight_restore_point(), ensure_preflight_restore_point_with(), is_recent_restore_point_present_with(), list_restore_points(), parse_restore_point_time(), test_ensure_preflight_restore_point_sandbox(), test_parse_restore_point_time_formats()

### Community 97 - "TimedCommand"
Cohesion: 0.26
Nodes (4): hung_command_is_stopped_after_its_timeout(), kill_process_tree(), output_is_captured(), TimedCommand

### Community 98 - "DriveMediaKind"
Cohesion: 0.29
Nodes (6): DriveMediaKind, Hdd, Nvme, Removable, Ssd, Unknown

### Community 99 - "InstalledAppxPackage"
Cohesion: 0.20
Nodes (6): AppxSafetyTier, AiBloat, Caution, ProtectedCore, SafeBloat, InstalledAppxPackage

### Community 100 - "Project History & Release Version Ledger"
Cohesion: 0.27
Nodes (11): apply_chassis_governor(), ChassisProfile, evaluate_chassis_profile(), FormFactor, Desktop, Laptop, Unknown, probe_system_form_factor() (+3 more)

### Community 101 - "StartupEntry"
Cohesion: 0.15
Nodes (13): list_startup_entries(), read_startup_approved_enabled(), scan_run_key(), scan_startup_folder(), scan_uwp_startup_tasks(), StartupEntry, StartupSource, RegistryHkcuRun (+5 more)

### Community 102 - "ui_parity.rs"
Cohesion: 0.17
Nodes (17): AppMode, Advanced, Easy, changelog_toggle_and_rollback_id_validation(), diff_modal_shows_inspected_tweak_and_closes(), easy_advanced_and_engine_mode_switches(), every_slint_translation_key_exists_in_the_catalogs(), every_theme_combination_reaches_slint() (+9 more)

### Community 103 - "draw"
Cohesion: 0.28
Nodes (14): chinese_font_and_grafted_symbols_rasterize(), contrast_darkens_thin_strokes(), crisp_mode_puts_vertical_stems_on_full_pixels(), darkest_row(), draw(), every_bundled_font_draws_turkish_text_in_every_mode(), flat_bottomed_letters_sit_on_the_baseline_row(), gid() (+6 more)

### Community 104 - "Texture"
Cohesion: 0.10
Nodes (16): Texture, TextureCache, blur_and_colorize(), CanvasRc, FemtovgBoxShadowCache, GLItemRenderer, ItemGraphicsCache, ItemGraphicsCacheEntry (+8 more)

### Community 106 - "HibernationStatus"
Cohesion: 0.22
Nodes (3): HibernationStatus, query_hibernation_and_standby(), set_hibernation_enabled()

### Community 108 - "UpdateStatus"
Cohesion: 0.29
Nodes (7): UpdateStatus, Available, Checking, Downloading, Idle, ReadyToRestart, UpToDate

### Community 109 - "Changelog"
Cohesion: 0.12
Nodes (16): Added, Changed, Changelog, Fixed, Fixed & Improved, Highlights, v0.1.0] - 2026-10-28, v0.2.0] - 2026-11-03 (+8 more)

### Community 110 - "AutoTuneProfile"
Cohesion: 0.15
Nodes (10): AutoTunePlan, AutoTuneProfile, GamingLowLatency, LaptopBatterySaving, ProAudioDpc, WorkstationStability, create_auto_tune_plan(), test_iso_29119_auto_tune_plan_generation_all_profiles() (+2 more)

### Community 112 - "ui_scrollbar_test.rs"
Cohesion: 0.25
Nodes (5): I18n, test_all_languages_and_all_keys_exhaustive(), test_i18n_all_languages_populated(), test_left_menu_translations_all_8_languages(), TRANSLATIONS

### Community 113 - "storage.rs"
Cohesion: 0.13
Nodes (19): test_windows_info_detect_host(), AdaptiveTuningConfig, apply_adaptive_tuning(), evaluate_adaptive_tuning(), MemoryStats, query_physical_ram(), test_apply_adaptive_tuning_sandbox(), test_evaluate_adaptive_tuning_high_spec_nvme() (+11 more)

### Community 114 - "raster.rs"
Cohesion: 0.13
Nodes (15): open_contours_are_closed_and_bounds_cover_all_points(), SegmentPen, coverage_equals_exact_area_for_fractional_square(), flattened_circle_area_matches_pi_r_squared(), Flattener, hole_with_opposite_winding_is_empty_and_overlap_is_clamped(), pixel_aligned_square_is_fully_covered_inside_and_empty_outside(), Point (+7 more)

### Community 115 - "tools/game_overlay.rs"
Cohesion: 0.56
Nodes (7): format_sc_output(), output_has_sc_code(), sc_start_mode(), set_service_start_type(), start_service(), stop_service(), validate_service_name()

### Community 116 - "views/startup.rs"
Cohesion: 0.16
Nodes (14): StartupSortMode, NameAsc, NameDesc, Source, StatusActiveFirst, StatusInactiveFirst, build_rows(), is_run_once() (+6 more)

### Community 117 - "lazy_loader.rs"
Cohesion: 0.20
Nodes (10): DriverProgress, BackingUp, Comparing, Complete, Downloading, Failed, Idle, Installing (+2 more)

### Community 118 - "TaskCache"
Cohesion: 0.12
Nodes (8): LedgerEntryView, GameOverlaySettings, OverlaySetting, DvrDisabled, GameBarDisabled, GameModeEnabled, read_u32(), write_u32()

### Community 120 - "gaming.rs"
Cohesion: 0.11
Nodes (13): GamingSubTab, FpsBenchmark, GameOverlay, GameProfiles, GameSuitability, LiveMonitor, GameSuitabilityReport, SuitabilityCheck (+5 more)

### Community 121 - "sync_vec"
Cohesion: 0.18
Nodes (3): DASH, SensorsView, temp_tone()

### Community 122 - "reg_helpers.rs"
Cohesion: 0.22
Nodes (7): PresetCategory, Custom, Gaming, Latency, PowerEfficiency, Privacy, Workstation

### Community 123 - "images.rs"
Cohesion: 0.11
Nodes (5): base_image_flags(), image_buffer_to_image_source(), Texture<R>, TextureCache<R>, TextureCacheKey

### Community 124 - "MonotonicCubicProgress"
Cohesion: 0.25
Nodes (4): BatchDescriptor, HudFrame, MAX_BATCHES, MonotonicCubicProgress

### Community 126 - "BitSet256"
Cohesion: 0.24
Nodes (6): BitSet256, find_min_weight_cycle_edge(), kahn_schedule(), resolve_cycles(), SccResult, tarjan_scc()

### Community 127 - "ui_slint/i18n.rs"
Cohesion: 0.13
Nodes (19): test_view_translations_all_8_languages_complete(), tr_view(), VIEW_TRANSLATIONS, apply_language(), install(), is_known_key(), lookup(), ACTIONS (+11 more)

### Community 129 - "SystemMetrics"
Cohesion: 0.18
Nodes (3): MetricsSampler, SystemMonitor, SystemMetrics

### Community 130 - "elevation.rs"
Cohesion: 0.19
Nodes (5): check_elevation(), is_elevated(), is_session_user(), OwnedHandle, token_user_sid()

### Community 131 - "parking.rs"
Cohesion: 0.08
Nodes (22): apply_parking_snapshot(), BALANCED_SCHEME, capture_parking_snapshot(), capture_parking_snapshot_with(), compute_is_fully_unparked(), CoreParkingState, CoreStatus, CPMAXCORES (+14 more)

### Community 132 - "DiskSubsystemReport"
Cohesion: 0.15
Nodes (9): DiskSubsystemReport, PhysicalDriveHealth, print_live_disk_report(), probe_volume_fallback(), test_disk_subsystem_report_probe_no_panic(), HostWrites, NotAvailable, Reported (+1 more)

### Community 133 - "ui_layout_collision.rs"
Cohesion: 0.20
Nodes (14): check_view(), Harness, harness(), HEIGHT, is_text(), key(), no_text_collisions_or_overflow_at_any_width(), overlap_y() (+6 more)

### Community 134 - "RenderMode"
Cohesion: 0.12
Nodes (16): config(), CONTRAST, DEFAULT_CONTRAST, GENERATION, generation(), MODE, RenderMode, .ALL (+8 more)

### Community 135 - "BackendTweakValue"
Cohesion: 0.17
Nodes (10): StackFmt, BackendTweakValue, Bool, Int, Megabytes, MillisTenths, None, PercentTenths (+2 more)

### Community 136 - "dijkstra.rs"
Cohesion: 0.27
Nodes (8): DijkstraScheduler, ExecutionOrder, ExecutionStep, test_dijkstra_cycle_resolution(), test_dijkstra_dependency_order(), test_dijkstra_empty_schedule(), test_dijkstra_reboot_cost_prioritizes_instant_tweaks(), MAX_NODES

### Community 137 - "task_scanner.rs"
Cohesion: 0.19
Nodes (15): canonical_task_path(), ComGuard, decode_oem_bytes(), get_task_enabled(), is_disabled_status(), normalize_task_path(), parse_csv_line(), parse_task_state_lines() (+7 more)

### Community 138 - "hardware.rs"
Cohesion: 0.23
Nodes (4): cpu_title(), HardwareView, kv(), power_plan_name()

### Community 139 - "FaultDiagnosticsReport"
Cohesion: 0.12
Nodes (11): FaultAction, ClearCbsRebootFlags, ClearMinidumps, ClearPendingRenames, RestartSystem, FaultDiagnosticsReport, MinidumpEntry, parse_multi_sz_lossless() (+3 more)

### Community 141 - "RegRawSnapshot"
Cohesion: 0.18
Nodes (17): decode_hex(), decode_hex_rejects_non_ascii_without_panicking(), encode_hex(), merge_composite_pair(), parse_composite_pairs(), read_composite_entry(), RegRawSnapshot, test_composite_string_merge_preserves_siblings() (+9 more)

### Community 144 - "hashmap"
Cohesion: 0.32
Nodes (5): ConflictResolution, RavenEngine, test_raven_pareto_dominance(), test_raven_weighted_conflict_resolution(), TweakCriteria

### Community 145 - "diff.rs"
Cohesion: 0.28
Nodes (13): diff_pair_card(), diff_single_card(), diff_view(), DiffRow, directed_pair(), header_with_dir(), rows_for(), Tone (+5 more)

### Community 146 - "views/latency.rs"
Cohesion: 0.29
Nodes (5): better(), comparison(), jitter_text(), LatencyView, ping_text()

### Community 147 - "tools/automation.rs"
Cohesion: 0.12
Nodes (14): assess_system_health(), install_maintenance_task(), is_maintenance_task_installed(), MaintenanceTaskKind, DailyMemoryPurge, TelemetryGuard, WeeklyTempCleaner, MaintenanceTaskStatus (+6 more)

### Community 148 - "test_disks.ps1"
Cohesion: 0.33
Nodes (4): GpuVendor, Amd, Intel, Nvidia

### Community 149 - "image_source.rs"
Cohesion: 0.13
Nodes (6): image_tracks_source(), init_offscreen_platform(), OffscreenPlatform, OffscreenWindow, poll_once(), solid_image()

### Community 150 - "apply_lever"
Cohesion: 0.22
Nodes (14): ThermalOutcome, apply_lever(), apply_levers(), automatic_cycling_never_grows_the_ledger(), class1_variants_recorded_when_present(), failed_write_is_reported_and_not_recorded(), lever_of(), overlay_skipped_off_balanced_and_vendor_unsupported_is_honest() (+6 more)

### Community 151 - "DriverUpdateItem"
Cohesion: 0.18
Nodes (8): create_sandbox_test_item(), download_and_install_driver(), DriverUpdateItem, scan_online_drivers(), scan_online_drivers_with_progress(), test_create_sandbox_item_metadata(), test_driver_sandbox_lifecycle(), test_driver_sandbox_lifecycle_execution()

### Community 152 - "winblast_glyphs.rs"
Cohesion: 0.11
Nodes (5): GlyphKey, Atlas, ATLAS_SIZE, Slot, try_draw()

### Community 153 - "disks.rs"
Cohesion: 0.05
Nodes (43): ata_fixture_goodram_cx400_g2_unknown_unit_is_not_available(), ata_receive_drive_data(), DiskPerformanceSnapshot, DriveSmartData, extract_null_terminated_str(), HandleGuard, hex_fixture(), NOT_REPORTED (+35 more)

### Community 154 - "windows_repair.rs"
Cohesion: 0.38
Nodes (7): decode_tool_output(), last_lines(), progress_lines_are_dropped(), RepairTask, run_tool(), summary(), utf16_output_is_decoded()

### Community 155 - "BackendTweakStatus"
Cohesion: 0.22
Nodes (9): BackendTweakStatus, Applied, Failed, Pending, Queued, Running, Skipped, TweakShadow (+1 more)

### Community 156 - "src/engine.rs"
Cohesion: 0.11
Nodes (10): coords_key(), font_key(), FONTS, GlyphPlacement, INTER, keys_are_stable_and_distinguish_inputs(), MAX_PX, MIN_PX (+2 more)

### Community 157 - "WinBlast Optimizer — Developer & Architecture Guide"
Cohesion: 0.18
Nodes (11): Adding a New Declarative Tweak, Checklist for Adding Tweaks:, Coding & Safety Guidelines, WinBlast Optimizer — Developer & Architecture Guide, Key Subsystems:, Running Tests:, System Architecture, Testing with `SystemBackend` & `SandboxEnv` (+3 more)

### Community 158 - ".sample"
Cohesion: 0.33
Nodes (7): compute_nt_cpu_deltas(), compute_nt_cpu_deltas_into(), NtCpuSampler, NtQuerySystemInformation(), query_nt_processor_performance(), query_nt_processor_performance_into(), SystemProcessorPerformanceInformation

### Community 159 - "views/network_diag.rs"
Cohesion: 0.29
Nodes (7): WorkerDropGuard<P>, acquire_single_instance(), detect_screen_workarea(), main(), run_slint(), show_already_running(), apply_settings()

### Community 160 - ".brush_to_paint"
Cohesion: 0.14
Nodes (6): GlyphBrush, Fill, Stroke, to_femtovg_color(), to_femtovg_stops(), PhysicalLength

### Community 161 - "font_coverage.rs"
Cohesion: 0.27
Nodes (10): files(), font(), inter_covers_all_non_cjk_ui_letters(), missing(), mono_covers_ascii_and_turkish(), root(), TURKISH, ui_letters() (+2 more)

### Community 163 - "sync_vec"
Cohesion: 0.10
Nodes (7): new_model(), sync_vec(), sync_vec_grows_shrinks_and_updates(), AutomationView, BackupView, goal_id(), PlannerView

### Community 165 - "process.rs"
Cohesion: 0.16
Nodes (10): default_timeout(), known_folder(), known_program_data_dir(), open_url_unelevated(), paths_and_unknown_names_are_unchanged(), resolve_program(), SilentCommand, system32_dir() (+2 more)

### Community 166 - "network_diag.rs"
Cohesion: 0.11
Nodes (11): DEFAULT_ROUTE_ADAPTER, DNS_CATALOG, DnsProbeResult, NetAction, ApplyDns, FlushDns, ResetDnsDhcp, NetworkDiagnostics (+3 more)

### Community 168 - "SystemHealthAssessment"
Cohesion: 0.14
Nodes (11): HealthSeverity, Critical, Info, Warning, OverallHealthGrade, Good, NeedsOptimization, Optimal (+3 more)

### Community 170 - "UserSettings"
Cohesion: 0.21
Nodes (6): MAX_ZOOM, MIN_ZOOM, out_of_range_values_are_clamped(), partial_json_keeps_other_defaults(), roundtrip_via_env_override(), UserSettings

### Community 171 - "BitSet256"
Cohesion: 0.10
Nodes (4): BitSet256, .EMPTY, CellBitSet256, contains_ascii_icase()

### Community 172 - "drivers.rs"
Cohesion: 0.16
Nodes (5): Ctx, category_from_id(), DriversView, FILTER_CATEGORIES, Views

### Community 182 - "Lever"
Cohesion: 0.13
Nodes (13): Lever, .ALL, Boost, CoolingPolicy, Epp, GpuPower, MaxState, Parking (+5 more)

### Community 183 - "text_render.rs"
Cohesion: 0.17
Nodes (15): apply(), CJK_SC_FAMILY, DEFAULT_TEXT_CONTRAST, DEFAULT_TEXT_RENDERING, DEFAULT_UI_FONT, effective_family(), env_override(), font_index() (+7 more)

### Community 184 - ".sample"
Cohesion: 0.31
Nodes (6): active_logical_core_count(), query_processor_group_bases(), sample_live_cpu_and_parking(), SystemMonitor, test_monitor_cold_main_thread_never_sleeps_or_spikes(), test_monitor_sample()

### Community 186 - "Spring"
Cohesion: 0.16
Nodes (10): EASING_CLASSIC, EASING_COMPACT, EASING_GLASSY, EASING_MATERIALISTIC, EASING_MINIMALISTIC, Spring, .BOUNCY, .NONE (+2 more)

### Community 187 - "VendorKind"
Cohesion: 0.18
Nodes (10): powershell(), read_asus(), read_lenovo(), real_set_vendor_fan_mode(), real_vendor_fan_control(), vendor_target(), VendorFan, VendorKind (+2 more)

### Community 188 - "normalize_appx_family_name"
Cohesion: 0.25
Nodes (11): classify_appx_package(), extract_appx_short_name(), is_appx_arch(), is_appx_version(), is_crockford_pub_id(), is_microsoft_appx_publisher(), list_installed_appx_from_cache(), list_installed_appx_from_cache_with_provisioned() (+3 more)

### Community 255 - ".navigate"
Cohesion: 0.07
Nodes (15): panic_payload_to_string(), BiosInfoLoaded, CpuDetected, DriverScanCompleted, FaultReportLoaded, GameTelemetryProbed, LatencyUpdated, MetricsSnapshot (+7 more)

### Community 256 - "instant"
Cohesion: 0.27
Nodes (6): BenchmarkRunner, BenchmarkScore, disk_read_is_measured(), measure_disk_read_mb_s(), measure_ram_latency_ns(), ram_latency_is_measured_not_fixed()

### Community 257 - "TextureImporter"
Cohesion: 0.31
Nodes (3): femtovg::renderer::OpenGl, femtovg::renderer::WGPURenderer, TextureImporter

### Community 260 - "ShelfPacker"
Cohesion: 0.31
Nodes (5): allocations_never_overlap_and_stay_inside(), PADDING, Shelf, ShelfPacker, too_big_fails_and_reset_frees_space()

### Community 261 - "views/gpu.rs"
Cohesion: 0.10
Nodes (21): accented_languages_are_not_transliterated(), DATA, every_catalog_tweak_has_explanation_and_impact(), every_ledger_action_id_has_explanation(), Explain, get(), Impact, impact() (+13 more)

### Community 263 - "extra_i18n.rs"
Cohesion: 0.30
Nodes (10): Entry, EXTRA, fill(), index(), is_extra_key(), keys_unique_texts_nonempty_placeholders_consistent(), lookup_and_fill(), placeholders() (+2 more)

### Community 264 - "run_parking_action"
Cohesion: 0.23
Nodes (4): ParkingAction, RestoreStock, UnparkAll, run_parking_action()

### Community 265 - ".state_read"
Cohesion: 0.05
Nodes (4): CachedScanBackend<'a>, CpuInfo, CleanTargetScan, LiveServiceInfo

### Community 266 - "DriverUpdateState"
Cohesion: 0.29
Nodes (7): DriverUpdateState, Downloading, Installed, Installing, ReadyToInstall, UpdateAvailable, UpToDate

### Community 267 - "TaskCache"
Cohesion: 0.22
Nodes (4): task_leaf_name(), TaskCache, test_evaluate_task_with_kind_all_cache_and_error_branches(), test_task_cache_loaded_does_not_cross_match_prefixes()

### Community 268 - "enum_scm_services_by_type"
Cohesion: 0.48
Nodes (5): enum_scm_services_by_type(), query_scm_service_config(), query_scm_win32_services(), ScHandleGuard, ScmServiceRecord

### Community 269 - "GpuPowerLimits"
Cohesion: 0.31
Nodes (6): gpu_target_watts(), gpu_targets_clamped(), GpuPowerLimits, parse_gpu_power_limits(), real_gpu_power_limits(), real_gpu_power_limits_uncached()

### Community 270 - "contrast.rs"
Cohesion: 0.60
Nodes (4): endpoints_are_fixed_and_curve_is_monotonic(), lut(), MAX_GAMMA, zero_contrast_is_identity_and_more_contrast_is_darker()

### Community 273 - "bitops.rs"
Cohesion: 0.20
Nodes (3): BitSetIter, MAX_TWEAKS, WORDS

### Community 274 - "service_scanner.rs"
Cohesion: 0.36
Nodes (8): check_service_start_type(), evaluate_service(), evaluate_service_value(), evaluate_service_value_with_kind(), get_service_start_type(), start_type_name(), test_evaluate_absent_optional_service(), test_evaluate_service_value_with_kind_all_branches()

### Community 275 - "LeverValue"
Cohesion: 0.17
Nodes (14): change_lever(), LeverValue, GpuWatts, Overlay, Power, Vendor, restore_from_ledger(), StepStatus (+6 more)

### Community 278 - "sysprep_engine.rs"
Cohesion: 0.31
Nodes (6): acquire_registry_mount_privileges(), HiveMountGuard, HiveMountGuard<'a>, propagate_hkcu_dword(), SysprepPropagationReport, test_sysprep_propagation_sandbox()

### Community 282 - "PdhParkingCollector"
Cohesion: 0.29
Nodes (3): parse_pdh_processor_instance(), PdhParkingCollector, test_nt_cpu_delta_handles_idledisable_and_multigroup()

### Community 285 - "UpdateState"
Cohesion: 0.25
Nodes (8): UpdateState, Checking, Downloading, Failed, Idle, ReadyToRestart, UpdateAvailable, UpToDate

### Community 287 - "wintune_engine.rs"
Cohesion: 0.14
Nodes (22): export_profile(), export_profile_with_settings(), import_profile(), import_profile_with_settings(), test_profile_export_import(), TweakProfile, SettingValue, Option (+14 more)

### Community 288 - "Page"
Cohesion: 0.29
Nodes (7): Page, Gaming, Notify, Power, Privacy, Sound, Update

### Community 290 - "SignaturePolicy"
Cohesion: 0.50
Nodes (4): SignaturePolicy, AllowUnsigned, Required, VerifyIfPresent

### Community 306 - "OptionalFeatureKind"
Cohesion: 0.25
Nodes (4): OptionalFeatureKind, Capability, OptionalFeature, WindowsOptionalFeature

### Community 307 - "PresetKey"
Cohesion: 0.50
Nodes (4): PresetKey, Gaming, LaptopBattery, ProAudio

## Knowledge Gaps
- **1590 isolated node(s):** `Easy`, `Advanced`, `EasyDashboard`, `AdvancedMatrix`, `GpuTuning` (+1585 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2579 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **136 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `TextKey` connect `Core UI Internationalization & Text Catalog` to `Disk Cleaning & Temporary File Purger`, `views/gpu.rs`, `hardware.rs`, `theme.rs`, `diff.rs`, `views/latency.rs`, `matrix.rs`, `clean_apps.rs`, `sync_vec`, `registry_scanner.rs`, `drivers.rs`, `ColorScheme`, `app.rs`, `shell.rs`, `ui_parity.rs`, `AutoTuneProfile`, `ui_scrollbar_test.rs`, `views/startup.rs`, `gaming.rs`, `sync_vec`, `ui_slint/i18n.rs`?**
  _High betweenness centrality (0.190) - this node is a cross-community bridge._
- **Are the 28 inferred relationships involving `AppState` (e.g. with `UiThemeStyle` and `OptimizationGoal`) actually correct?**
  _`AppState` has 28 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Easy`, `Advanced`, `EasyDashboard` to the rest of the system?**
  _1590 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Core UI Internationalization & Text Catalog` be split into smaller, more focused modules?**
  _Cohesion score 0.00315955766192733 - nodes in this community are weakly interconnected._
- **Why does `AppState` connect `Disk Cleaning & Temporary File Purger` to `spawn_guarded_worker`, `FailAtMutationBackend`, `Scandetailkind Appxinstalled Appxinstalledps`, `astar.rs`, `app.rs`, `in_progress_hud.rs`, `super`, `matrix.rs`, `System Architecture Changelog`, `clean_apps.rs`, `UiThemeStyle`, `cleaner.rs`, `componenthandle`, `WorkerEvent`, `registry_scanner.rs`, `wintune_catalog.rs`, `game_prereqs.rs`, `parking.rs`, `FailAtMutationBackend`, `TweakAction`, `ui_render_preview.rs`, `ui_views.rs`, `probe_physical_drive`, `spawn_guarded_worker`, `ColorScheme`, `dijkstra.rs`, `TaskCache`, `net_latency.rs`, `.setup`, `app.rs`, `backend.rs`, `shell.rs`, `ThermalMode`, `RestorePoint`, `InstalledAppxPackage`, `StartupEntry`, `ui_parity.rs`, `HibernationStatus`, `PdhParkingCollector`, `UpdateStatus`, `Changelog`, `AutoTuneProfile`, `views/startup.rs`, `TaskCache`, `gaming.rs`, `sync_vec`, `SystemMetrics`, `parking.rs`, `DiskSubsystemReport`, `ui_layout_collision.rs`, `dijkstra.rs`, `hardware.rs`, `FaultDiagnosticsReport`, `ColorScheme`, `hashmap`, `diff.rs`, `views/latency.rs`, `tools/automation.rs`, `apply_lever`, `DriverUpdateItem`, `disks.rs`, `windows_repair.rs`, `WinBlast Optimizer — Developer & Architecture Guide`, `views/network_diag.rs`, `sync_vec`, `network_diag.rs`, `SystemHealthAssessment`, `UserSettings`, `drivers.rs`, `.navigate`, `instant`, `views/gpu.rs`, `run_parking_action`, `.state_read`, `PlatformSecurityInfo`, `PowerSchemeInfo`, `LiveScheduledTaskInfo`, `LiveGameTelemetry`, `OptionalFeatureKind`?**
  _High betweenness centrality (0.186) - this node is a cross-community bridge._
- **Should `action_button_guarded` be split into smaller, more focused modules?**
  _Cohesion score 0.008298755186721992 - nodes in this community are weakly interconnected._
- **Why does `SystemBackend` connect `FailAtMutationBackend` to `instant`, `SystemMetrics`, `parking.rs`, `DiskSubsystemReport`, `Disk Cleaning & Temporary File Purger`, `run_parking_action`, `.state_read`, `Scandetailkind Appxinstalled Appxinstalledps`, `FaultDiagnosticsReport`, `TaskCache`, `GpuPowerLimits`, `RegRawSnapshot`, `PlatformSecurityInfo`, `in_progress_hud.rs`, `Integration Suite: Tweak Sandbox E2E`, `SandboxEnv`, `tools/automation.rs`, `PowerSchemeInfo`, `LeverValue`, `sysprep_engine.rs`, `DriverUpdateItem`, `apply_lever`, `LiveScheduledTaskInfo`, `load_embedded_rules`, `WinBlast Optimizer — Developer & Architecture Guide`, `Win32 Registry Scanner & Mutator`, `RealBackend`, `cleaner.rs`, `wintune_engine.rs`, `registry_scanner.rs`, `wintune_catalog.rs`, `network_diag.rs`, `game_prereqs.rs`, `SystemHealthAssessment`, `parking.rs`, `PowerCapabilities`, `FailAtMutationBackend`, `risk.rs`, `LiveGameTelemetry`, `TweakAction`, `OptionalFeatureKind`, `.take_injected_error`, `probe_physical_drive`, `State Ledger & Restore Point Engine`, `VendorKind`, `real_windows_env.rs`, `FeatureInstallState`, `thermal_modes.rs`, `wintune_scanner.rs`, `net_latency.rs`, `ps_runner.rs`, `.setup`, `app.rs`, `backend.rs`, `apply_setting`, `FailAtMutationBackend`, `wintune_sandbox_e2e.rs`, `edge_cases_unorthodox.rs`, `RestorePoint`, `decode_oem_bytes`, `InstalledAppxPackage`, `Project History & Release Version Ledger`, `StartupEntry`, `HibernationStatus`, `PdhParkingCollector`, `Changelog`, `storage.rs`, `TaskCache`?**
  _High betweenness centrality (0.108) - this node is a cross-community bridge._