# Graph Report - WinBlast0  (2026-12-01)

## Corpus Check
- 184 files · ~463,137 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 122 file(s) not represented in the graph (top: .slint 79, .toml 19, .ttf 7)
- WARNING: 122 of 348 files seen (35%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 6440 nodes · 13655 edges · 333 communities (176 shown, 157 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 866 edges (avg confidence: 0.78)
- Token cost: 13,424 input · 14,275 output

## Graph Freshness
- Built from commit: `e44d5072`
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
- disks.rs
- ui_render_preview.rs
- GLItemRenderer<'a, R>
- ui_views.rs
- LazyPayload
- CoreEvent
- AppxCache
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
- OpenGLInterface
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
- Texture
- ColorScheme
- reg_helpers.rs
- edge_cases_unorthodox.rs
- FailAtMutationBackend
- tbw.rs
- dns_config.rs
- restore_point.rs
- tweak_explain.rs
- catalog
- InstalledAppxPackage
- Project History & Release Version Ledger
- SettingError
- ui_parity.rs
- SegmentPen
- palette.rs
- window_icon.rs
- HibernationStatus
- PdhParkingCollector
- drivers.rs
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
- apply_lever
- Lever
- reg_helpers.rs
- images.rs
- MonotonicCubicProgress
- adaptive_tuning.rs
- SandboxState
- views/gpu.rs
- wintune_i18n.rs
- elevation.rs
- parking.rs
- DriveMediaKind
- ui_layout_collision.rs
- RenderMode
- BackendTweakValue
- dijkstra.rs
- task_scanner.rs
- hardware.rs
- deserialize
- .navigate
- ColorScheme
- rc
- diff.rs
- VendorKind
- tools/automation.rs
- test_disks.ps1
- image_source.rs
- BitSet256
- PresetPackage
- winblast_glyphs.rs
- .sample
- windows_repair.rs
- dns_sandbox_e2e.rs
- src/engine.rs
- WinBlast Optimizer — Developer & Architecture Guide
- OpenGLBackend
- main.rs
- itemrenderer.rs
- sync_vec
- sensors.rs
- process.rs
- network_diag.rs
- edge_cases_unorthodox.rs
- query_nt_processor_performance_into
- BitSet256
- selection_automation_e2e.rs
- cpu.rs
- text_render.rs
- dashboard.rs
- TweakAction
- hashset
- DriverUpdateItem
- GLWindowSurface
- planner.rs
- instant
- TextureImporter
- ShelfPacker
- matrix.rs
- SystemMetrics
- WindowsInfo
- run_parking_action
- SandboxEnv
- autounattend.rs
- CachedScanBackend<'a>
- views/latency.rs
- LiveServiceInfo
- path
- GameProfile
- appx_scanner.rs
- service_scanner.rs
- RegRawSnapshot
- LiveServiceInfo
- RestorePoint
- hashmap
- .set_status_spec
- app_wintune.rs
- PdhParkingCollector
- UpdateStatus
- serialize
- contrast.rs
- enum_scm_services_by_type
- GpuPowerLimits
- MetricsSampler
- sysprep_engine.rs
- DriverUpdateState
- StartupEntry
- BackendTweakStatus
- LeverValue
- BitSetIter
- CleanTargetScan
- PresetKey

## God Nodes (most connected - your core abstractions)
1. `TextKey` - 658 edges
2. `AppState` - 370 edges
3. `ViewTextKey` - 249 edges
4. `SystemBackend` - 225 edges
5. `SandboxEnv` - 186 edges
6. `WorkerEvent` - 126 edges
7. `RealBackend` - 115 edges
8. `StatusMessageSpec` - 108 edges
9. `StateLedger` - 86 edges
10. `SlowScanBackend` - 85 edges

## Surprising Connections (you probably didn't know these)
- `every_planned_item_is_built_or_left_out_for_a_stated_reason()` --calls--> `find()`  [INFERRED]
  tests/winhance_parity.rs → src/core/wintune_catalog.rs
- `WinBlast Optimizer — Developer & Architecture Guide` --references--> `SandboxEnv`  [EXTRACTED]
  DEVELOPMENT.md → src/core/backend.rs
- `Changelog` --references--> `AppState`  [EXTRACTED]
  CHANGELOG.md → src/app.rs
- `WinBlast Optimizer — Developer & Architecture Guide` --references--> `AppState`  [EXTRACTED]
  DEVELOPMENT.md → src/app.rs
- `Changelog` --references--> `SystemBackend`  [EXTRACTED]
  CHANGELOG.md → src/core/backend.rs

## Import Cycles
- 1-file cycle: `src/ui_sync/diff_sync.rs -> src/ui_sync/diff_sync.rs`
- 2-file cycle: `src/ui_slint/palette.rs -> src/ui_slint/shell.rs -> src/ui_slint/palette.rs`
- 2-file cycle: `src/core/backend.rs -> src/hardware/parking.rs -> src/core/backend.rs`
- 2-file cycle: `vendor/i-slint-renderer-femtovg/itemrenderer.rs -> vendor/i-slint-renderer-femtovg/lib.rs -> vendor/i-slint-renderer-femtovg/itemrenderer.rs`
- 2-file cycle: `vendor/i-slint-renderer-femtovg/images.rs -> vendor/i-slint-renderer-femtovg/itemrenderer.rs -> vendor/i-slint-renderer-femtovg/images.rs`
- 2-file cycle: `vendor/i-slint-renderer-femtovg/lib.rs -> vendor/i-slint-renderer-femtovg/wgpu.rs -> vendor/i-slint-renderer-femtovg/lib.rs`
- 2-file cycle: `src/backup/restore_point.rs -> src/core/backend.rs -> src/backup/restore_point.rs`
- 3-file cycle: `vendor/i-slint-renderer-femtovg/images.rs -> vendor/i-slint-renderer-femtovg/itemrenderer.rs -> vendor/i-slint-renderer-femtovg/lib.rs -> vendor/i-slint-renderer-femtovg/images.rs`

## Communities (333 total, 157 thin omitted)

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
Cohesion: 0.06
Nodes (29): aot_prewarm_and_zero_alloc_borrowed_reads(), atomic_epoch_invalidation_fences_all_entries_in_o1(), CacheMetrics, CacheMetricsSnapshot, CachePadded, CacheSet, CacheSet<K, V>, CacheSlot (+21 more)

### Community 4 - ".Toggle .Set .Apply"
Cohesion: 0.06
Nodes (42): BLOCKING_FILE_CALLS, BLOCKING_REGISTRY_CALLS, BOUNDS_CHECK_MARKERS, BugRule, IntegerTruncationCast, OutOfBoundsIndexing, UnbufferedBlockingLoop, UncheckedUnwrapOrExpect (+34 more)

### Community 5 - "Disk Cleaning & Temporary File Purger"
Cohesion: 0.03
Nodes (8): AppState, StartupStatusFilter, ActiveOnly, All, InactiveOnly, AutoTuneCompleted, DiskReportLoaded, MemoryTrimmed

### Community 8 - "Integration Suite: Tweak Sandbox E2E"
Cohesion: 0.04
Nodes (3): PanickingBackend, SlowScanBackend, test_epoch_and_stale_scan_fencing_preserves_instant_mutation()

### Community 10 - "executor/engine.rs"
Cohesion: 0.10
Nodes (31): LedgerEntry, parse_pipe_reg_target(), unescape_pipe(), ABSENT_SENTINEL, apply_tweaks_by_id(), apply_tweaks_by_id_with(), delete_created_keys(), LedgerTarget (+23 more)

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
Nodes (27): create_and_activate_performance_plan(), fallback_scheme_name(), format_guid(), get_active_power_scheme(), is_on_ac_power(), list_power_schemes(), LocalGuidPtr, map_win32_err() (+19 more)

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
Cohesion: 0.12
Nodes (11): AppState, satisfies(), WinTuneOutcome, Bulk, Crashed, Set, Undone, SettingValue (+3 more)

### Community 21 - "spawn_guarded_worker"
Cohesion: 0.10
Nodes (6): spawn_guarded_worker(), Waker, WorkerDropGuard, OneDriveEdgeResult, ScheduledTaskRunResult, record_then_change()

### Community 22 - "load_embedded_rules"
Cohesion: 0.17
Nodes (23): diff(), guard(), hive(), key_values(), Maker, PARKING_SETTINGS, powercfg_q(), probe() (+15 more)

### Community 23 - "updater.rs"
Cohesion: 0.09
Nodes (32): apply_and_restart(), check_latest_release(), clean_exe_path(), CURL_HTTPS_ONLY, download_release_asset(), DOWNLOAD_URL_PREFIX, fetch_url_json(), GhAsset (+24 more)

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
Cohesion: 0.08
Nodes (16): style_previews_follow_mode_and_scheme(), SurfaceSpec, ThemeMode, Dark, Light, ThemePalette, UiThemeStyle, .ALL (+8 more)

### Community 28 - "GPU Silicon & Hardware Tuning Policies"
Cohesion: 0.12
Nodes (24): lookup(), tweak_description(), tweak_title(), lookup(), tweak_description(), tweak_title(), lookup(), tweak_description() (+16 more)

### Community 29 - "Hardware Diagnostics & GPU Silicon Tuning"
Cohesion: 0.07
Nodes (31): PresetError, CollectionTooLarge, ConflictingTweaks, DependencyUnsatisfied, DigestMismatch, DuplicateTweakId, EmptyField, ExecutionFailed (+23 more)

### Community 30 - "registry_scanner.rs"
Cohesion: 0.12
Nodes (30): check_dword(), connected_monitor_ids(), DISPLAY_CLASS_LOWER, evaluate_dword(), evaluate_dword_value(), evaluate_dword_value_with_kind(), get_binary(), get_dword() (+22 more)

### Community 31 - "Win32 Registry Scanner & Mutator"
Cohesion: 0.07
Nodes (27): BinaryReader, DIGEST_LEN, FORMAT_REVISION_V1, HEADER_LEN, MAX_AUTHOR_LEN, MAX_DESCRIPTION_LEN, MAX_OVERRIDE_COUNT, MAX_PACKAGE_BYTES (+19 more)

### Community 32 - "RealBackend"
Cohesion: 0.03
Nodes (4): RealBackend, PowerCapabilities, query_power_capabilities(), PlatformSecurityInfo

### Community 33 - "cleaner.rs"
Cohesion: 0.07
Nodes (31): CleanExecutionReport, CleanTargetKind, .ALL, DeliveryOptimizationCache, Prefetch, RecycleBin, ThumbnailCache, UserTemp (+23 more)

### Community 34 - "view_i18n.rs"
Cohesion: 0.67
Nodes (3): test_view_translations_all_8_languages_complete(), tr_view(), VIEW_TRANSLATIONS

### Community 35 - "WorkerEvent"
Cohesion: 0.04
Nodes (47): WorkerEvent, AppxAndFeaturesLoaded, AppxBatchRemoved, AppxScanFailed, CleanExecuted, CleanScanFailed, CleanTargetsScanned, CoreParkingActionCompleted (+39 more)

### Community 36 - "registry_scanner.rs"
Cohesion: 0.14
Nodes (32): CachedScanBackend, RiskValuation, TweakDefinition, ActionEval, Evaluated, FeatureAuthRequired, SkippedPower, evaluate_single_action() (+24 more)

### Community 37 - "wintune_catalog.rs"
Cohesion: 0.06
Nodes (47): BuildRange, EMBEDDED, Kind, Choice, Power, LEDGER_PREFIX, OpFlags, PolicyRef (+39 more)

### Community 39 - "game_prereqs.rs"
Cohesion: 0.11
Nodes (28): catalog_undetected(), detect_directx_legacy(), detect_dotnet_desktop_8(), detect_dotnet_desktop_9(), detect_dotnet_framework_481(), detect_openal(), detect_vcredist_2015_2022_x64(), detect_vcredist_2015_2022_x86() (+20 more)

### Community 40 - "parking.rs"
Cohesion: 0.10
Nodes (21): test_gpu_vendor_compatibility(), detect_dxgi_vram_table(), detect_gpus(), detect_vendor(), DetectedGpu, DevInfoGuard, DISPLAY_CLASS_PREFIX, GpuVendor (+13 more)

### Community 41 - "risk.rs"
Cohesion: 0.07
Nodes (25): display_reg_value_name(), EMBEDDED_CATALOG_AI_PRIVACY_EXT, EMBEDDED_CATALOG_APPX, EMBEDDED_CATALOG_GAMING_LATENCY_ULTRA, EMBEDDED_CATALOG_HARDWARE, EMBEDDED_CATALOG_OS_SETTINGS, EMBEDDED_CATALOG_PERF_POWER_EXT, EMBEDDED_CATALOG_PRIVACY (+17 more)

### Community 42 - "monitor.rs"
Cohesion: 0.09
Nodes (12): CPU_SAMPLE_MIN_INTERVAL, GetPerformanceInfo(), NtQueryTimerResolution(), PerformanceInformation, query_nt_timer_resolution(), query_system_perf_info(), query_system_process_and_thread_counts(), query_system_thread_count() (+4 more)

### Community 43 - "FailAtMutationBackend"
Cohesion: 0.08
Nodes (8): is_reversible_action(), LedgerEntryView, LedgerEntryView<'a>, StateLedger, .SCHEMA_VERSION, SystemBaseline, test_ledger_crud(), apply_tweak()

### Community 45 - "features_apps.rs"
Cohesion: 0.12
Nodes (28): AI_BLOAT_PREFIXES, check_onedrive_kfm_active(), classify_appx_package(), CURATED_WINGET_APPS, DISM_LOCK, extract_appx_short_name(), extract_winget_error_detail(), find_onedrive_setup_exe() (+20 more)

### Community 46 - "svc_mutator.rs"
Cohesion: 0.10
Nodes (25): Result, test_error_formatting(), test_error_helpers(), WinBlastError, AppX, Backup, Com, Database (+17 more)

### Community 47 - "WGPUBackend"
Cohesion: 0.05
Nodes (16): BeginRendering, Acquired, Skipped, GraphicsBackend, .NAME, WindowSurface, composite_alpha_mode(), FemtoVGRenderer<WGPUBackend> (+8 more)

### Community 49 - "vm_wintune.rs"
Cohesion: 0.19
Nodes (17): guard(), key_dump(), offered(), op_key(), powercfg_value(), reg_query(), run(), sc_start() (+9 more)

### Community 50 - "componenthandle"
Cohesion: 0.11
Nodes (6): AboutView, REPO_NAME, REPO_URL, DiagnosticsView, ISSUES_URL, open_external()

### Community 51 - "disks.rs"
Cohesion: 0.04
Nodes (44): ata_fixture_goodram_cx400_g2_unknown_unit_is_not_available(), ata_receive_drive_data(), DiskPerformanceSnapshot, DiskSubsystemReport, DriveSmartData, extract_null_terminated_str(), HandleGuard, hex_fixture() (+36 more)

### Community 52 - "ui_render_preview.rs"
Cohesion: 0.14
Nodes (7): H, Headless, render_all_views(), render_preview_frames(), render_wintune_page(), settle_and_save(), W

### Community 53 - "GLItemRenderer<'a, R>"
Cohesion: 0.08
Nodes (4): GLItemRenderer<'a, R>, is_drawn_by_wrapping_opacity(), ItemGraphicsCacheEntry<R>, passes_to_wrapped_backdrop_blur()

### Community 55 - "ui_views.rs"
Cohesion: 0.06
Nodes (76): GamingSubTab, FpsBenchmark, GameOverlay, GameProfiles, GameSuitability, LiveMonitor, GameSuitabilityReport, SuitabilityCheck (+68 more)

### Community 56 - "LazyPayload"
Cohesion: 0.10
Nodes (11): background_panic_is_contained_and_clears_in_flight_flag(), background_probe_delivers_payload_without_blocking(), extract_panic_message(), InFlightGuard, LazyLoader, LazyPayload, Bios, Disks (+3 more)

### Community 57 - "CoreEvent"
Cohesion: 0.08
Nodes (25): CoreEvent, AutoTuneCompleted, BiosInfoLoaded, CleanerCleanCompleted, CleanerScanCompleted, DiskReportLoaded, DriverScanCompleted, HealthScoreUpdated (+17 more)

### Community 59 - "task_scanner.rs"
Cohesion: 0.09
Nodes (20): SandboxOp, AppxRemove, BlockHosts, CleanExecuted, CreateRestorePoint, ExplorerRestarted, FeatureSet, GpuMsi (+12 more)

### Community 61 - "driver_update.rs"
Cohesion: 0.15
Nodes (21): backup_root(), cim_and_store_json_parse(), compare_versions(), enumerate_pnputil_devices(), enumerate_pnputil_driver_store(), evaluate_version_from_store(), json_items(), json_str() (+13 more)

### Community 62 - "real_windows_env.rs"
Cohesion: 0.08
Nodes (9): is_known_numeric_reg_sz(), test_known_numeric_reg_sz(), FILE_ATTRIBUTE_REPARSE_POINT, HkcuTestEnvGuard, TempTestEnvGuard, test_ntfs_junction_and_readonly_cleanup_sandbox(), test_real_backend_readonly_live_host_audit(), test_real_win32_registry_types_numeric_sz_binary_and_tree_roundtrip() (+1 more)

### Community 63 - "WinBlast Optimizer"
Cohesion: 0.10
Nodes (20): 1. 🦀 Pure-Rust Rune Engine & Zero-Lag GUI, 2. 🛡️ Dual-Layer Transactional Rollback & Safety, 3. ⏱️ NT Kernel Telemetry & Microsecond Latency Suite, 4. 🧠 Intelligent Hardware & CPU Core Parking Engine, Advanced Optimization Matrix (168 Curated Tweaks), Build Commands, Building & Verification, Comprehensive Quality Assurance & Test Matrix (+12 more)

### Community 64 - "FilterStrictSelection"
Cohesion: 0.13
Nodes (8): MAX_TWEAKS, ConfirmationRequirement, Confirmed, NotRequired, Required, FilterableEntry, FilterStrictSelection, SelectionMetrics

### Community 65 - "FeatureInstallState"
Cohesion: 0.15
Nodes (18): FeatureInstallState, Disabled, DisablePending, Enabled, EnablePending, Removed, OptionalFeatureKind, Capability (+10 more)

### Community 66 - ".take_injected_error"
Cohesion: 0.08
Nodes (3): optional_feature_matches(), SetHags, SetMpo

### Community 67 - "thermal_modes.rs"
Cohesion: 0.08
Nodes (23): ACTION_KIND, ASUS_THROTTLE_POLICY, decide_respects_ceiling_and_heat(), GetOverlayFn, GPU_PL_STATUS, nvidia_smi(), OVERLAY_BALANCED, OVERLAY_BEST_EFFICIENCY (+15 more)

### Community 68 - "wintune_scanner.rs"
Cohesion: 0.08
Nodes (41): absent_is_enough(), Blocked, CoolingMode, blocked(), ManagedByPolicy, OtherUser, RemoteSession, match_op() (+33 more)

### Community 69 - "autounattend.rs"
Cohesion: 0.11
Nodes (11): OsRequirement, Reversibility, Instant, RequiresLogoff, RequiresPackageReinstall, RequiresReboot, TweakState, AlreadyOptimized (+3 more)

### Community 70 - "TaskCache"
Cohesion: 0.12
Nodes (14): DriverCategory, Audio, Biometric, Bluetooth, Camera, Chipset, Display, Input (+6 more)

### Community 71 - "i-slint-renderer-femtovg/lib.rs"
Cohesion: 0.07
Nodes (7): FemtoVGOpenGLRenderer, FemtoVGOpenGLRendererExt, FemtoVGRenderer<B>, FemtoVGRenderer<opengl::OpenGLBackend>, FemtoVGRendererExt, PhysicalSize, select_render_target()

### Community 72 - "net_latency.rs"
Cohesion: 0.20
Nodes (10): DpcJitterResult, LatencyBenchmarkSnapshot, measure_dpc_jitter(), PING_TARGETS, PingTarget, probe_network_target(), run_full_latency_benchmark(), TargetPingResult (+2 more)

### Community 73 - "reg_mutator.rs"
Cohesion: 0.21
Nodes (22): normalize_reg_value_name(), delete_key_if_empty(), delete_tree(), delete_value(), delete_value_for_vendor(), delete_value_literal(), REG_DELETE_RIGHT, restore_tree() (+14 more)

### Community 74 - "tools/startup.rs"
Cohesion: 0.19
Nodes (14): CRITICAL_CORE_SERVICES, encode_startup_approved_bytes(), expand_system_root_vars(), expand_system_root_vars_handles_multibyte_paths(), is_microsoft_run_command(), is_microsoft_service_binary(), is_protected_core_service(), list_live_services() (+6 more)

### Community 75 - "ps_runner.rs"
Cohesion: 0.11
Nodes (17): block_telemetry_hosts(), block_telemetry_hosts_in_content(), find_exact_marker_line(), HOSTS_BLOCK_FOOTER, HOSTS_BLOCK_HEADER, hosts_file_path(), hosts_not_yet_blocked(), hosts_not_yet_blocked_lists_only_new_hosts() (+9 more)

### Community 76 - "PlatformSecurityInfo"
Cohesion: 0.22
Nodes (7): BinaryReader<'a>, ParamValue, Bool, Bytes, I64, Str, U64

### Community 77 - "OpenGLInterface"
Cohesion: 0.13
Nodes (3): FemtoVGRenderer<OpenGLBackend>, OpenGLInterface, WebGLNeedsNoCurrentContext

### Community 78 - ".setup"
Cohesion: 0.13
Nodes (15): SilentCommand, cached_disk_report(), ComponentThermal, NVIDIA_SMI_STATUS, probe_acpi_wmi_and_perf(), probe_gpu_thermals(), read_cpu_temp(), SystemThermalSnapshot (+7 more)

### Community 79 - "app.rs"
Cohesion: 0.04
Nodes (54): ActiveDropdown, ColorScheme, Language, None, ThemeMode, ThemeStyle, BeforeAfterImpact, CleanSortMode (+46 more)

### Community 80 - "backend.rs"
Cohesion: 0.08
Nodes (9): resolve_persistent_app_dir(), SandboxMetricsSampler, SandboxTempDir, temp_ledger(), test_parking_action_fails_closed_when_unreadable(), test_parking_undo_is_pinned_to_original_plan(), test_restore_stock_allows_parking_and_is_undoable(), test_sandbox_core_parking_labels_metrics_and_power_sync() (+1 more)

### Community 81 - "core/theme.rs"
Cohesion: 0.06
Nodes (50): ACCENT, ACCENT_HOVER, ACCENT_PRESS, accent_stays_distinct_from_danger_and_success(), BADGE_ALPHA, BG_CARD, BG_CARD_HOVER, BG_PRIMARY (+42 more)

### Community 83 - "shell.rs"
Cohesion: 0.08
Nodes (12): AppMode, Advanced, Easy, _assert_model_types(), elapsed_formatting(), format_elapsed(), LANGUAGE_EN_NAMES, MAX_TOASTS (+4 more)

### Community 84 - "ThermalMode"
Cohesion: 0.10
Nodes (16): AutoGovernor, .CONFIRMATIONS, .MIN_DWELL_S, AutoInput, Load, Temperature, decide(), heat_tweak_order() (+8 more)

### Community 86 - "diff_sync.rs"
Cohesion: 0.13
Nodes (9): StackFmt, MAX_TELEMETRY_CHANNELS, PreInternedStrings, TelemetryChannelSpec, TelemetryDiffSync, TelemetryShadow, TweakDiffSync, TweakSnapshot (+1 more)

### Community 87 - "Runtime"
Cohesion: 0.22
Nodes (13): backup_driver(), download_and_install_driver_with_progress(), DriverError, BackupFailed, DownloadFailed, InstallFailed, Other, ScanFailed (+5 more)

### Community 88 - "wintune_sandbox_e2e.rs"
Cohesion: 0.08
Nodes (88): parse_catalog(), apply_tweak_with(), undo_tweak_with(), apply_setting(), blocked_error(), undo_setting(), scan_setting(), a_failure_halfway_restores_everything() (+80 more)

### Community 89 - "Texture"
Cohesion: 0.11
Nodes (15): Texture, TextureCache, blur_and_colorize(), CanvasRc, FemtovgBoxShadowCache, GLItemRenderer, ItemGraphicsCache, ItemGraphicsCacheEntry (+7 more)

### Community 90 - "ColorScheme"
Cohesion: 0.17
Nodes (7): ColorScheme, .ALL, CrimsonSunset, CyberIndigo, EmeraldMint, MidnightStealth, COLOR_SCHEMES

### Community 91 - "reg_helpers.rs"
Cohesion: 0.11
Nodes (36): is_unsupported_power_guid_error(), decode_hex(), decode_hex_rejects_non_ascii_without_panicking(), encode_hex(), escape_pipe(), format_pipe_reg_target(), is_list_of(), list_items() (+28 more)

### Community 92 - "edge_cases_unorthodox.rs"
Cohesion: 0.19
Nodes (13): apply_legacy_f8_boot_menu(), BitLockerProtectionState, Indeterminate, ProtectedOn, ProtectionOff, BootMenuPolicyResult, AppliedLegacy, RestoredStandard (+5 more)

### Community 94 - "tbw.rs"
Cohesion: 0.09
Nodes (27): controller_variants_without_phison_firmware_are_not_guessed(), crucial_bx100_bx200_are_not_matched(), F1, F6, HostWrites, NotAvailable, Reported, RequiresAdmin (+19 more)

### Community 95 - "dns_config.rs"
Cohesion: 0.14
Nodes (15): DohServer, find_adapter(), FIND_DEFAULT, guid_ok(), LEDGER_ID, lookup_works(), only_plain_https_templates_and_real_adapter_ids_pass(), parse() (+7 more)

### Community 96 - "restore_point.rs"
Cohesion: 0.17
Nodes (9): create_restore_point(), ensure_preflight_restore_point(), ensure_preflight_restore_point_with(), is_recent_restore_point_present_with(), parse_restore_point_time(), protection_enabled(), set_protection(), test_ensure_preflight_restore_point_sandbox() (+1 more)

### Community 97 - "tweak_explain.rs"
Cohesion: 0.17
Nodes (16): accented_languages_are_not_transliterated(), DATA, every_catalog_tweak_has_explanation_and_impact(), every_ledger_action_id_has_explanation(), Explain, get(), Impact, impact() (+8 more)

### Community 98 - "catalog"
Cohesion: 0.13
Nodes (16): simulate_preset_dry_run(), catalog(), ledger_title(), SettingValues, unattend_tweaks(), embedded_catalog_is_valid(), every_member_switch_exists_and_belongs_to_a_tweak(), every_planned_gaming_setting_is_in_the_catalog() (+8 more)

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
Cohesion: 0.19
Nodes (14): changelog_toggle_and_rollback_id_validation(), diff_modal_shows_inspected_tweak_and_closes(), easy_advanced_and_engine_mode_switches(), every_slint_translation_key_exists_in_the_catalogs(), every_theme_combination_reaches_slint(), harness(), hud_follows_background_work_and_can_be_dismissed(), language_switch_relocalizes_live_without_restart() (+6 more)

### Community 104 - "palette.rs"
Cohesion: 0.17
Nodes (16): is_known_key(), ACTIONS, clean_label(), empty_query_lists_actions_first_without_tweak_row(), every_view_is_listed_once_and_resolves(), item(), MAX_RESULTS, query_matches_are_ranked_and_end_with_tweak_search() (+8 more)

### Community 106 - "HibernationStatus"
Cohesion: 0.12
Nodes (5): RollbackRefreshData, HibernationStatus, PowerSchemeInfo, query_hibernation_and_standby(), set_hibernation_enabled()

### Community 108 - "drivers.rs"
Cohesion: 0.27
Nodes (3): category_from_id(), DriversView, FILTER_CATEGORIES

### Community 109 - "Changelog"
Cohesion: 0.12
Nodes (16): Added, Changed, Changelog, Fixed, Fixed & Improved, Highlights, v0.1.0] - 2026-10-28, v0.2.0] - 2026-11-03 (+8 more)

### Community 110 - "font_coverage.rs"
Cohesion: 0.23
Nodes (10): files(), font(), inter_covers_all_non_cjk_ui_letters(), missing(), mono_covers_ascii_and_turkish(), root(), TURKISH, ui_letters() (+2 more)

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
Cohesion: 0.13
Nodes (18): StartupSortMode, NameAsc, NameDesc, Source, StatusActiveFirst, StatusInactiveFirst, StartupTasksSubTab, ScheduledTasks (+10 more)

### Community 117 - "lazy_loader.rs"
Cohesion: 0.20
Nodes (10): DriverProgress, BackingUp, Comparing, Complete, Downloading, Failed, Idle, Installing (+2 more)

### Community 118 - "dns_sandbox_e2e.rs"
Cohesion: 0.22
Nodes (17): apply(), undo(), DohMode, Automatic, Off, Template, a_failed_lookup_is_reported_and_stays_undoable(), ledger() (+9 more)

### Community 120 - "apply_lever"
Cohesion: 0.17
Nodes (22): apply_lever(), apply_levers(), automatic_cycling_never_grows_the_ledger(), change_lever(), class1_variants_recorded_when_present(), failed_write_is_reported_and_not_recorded(), lever_of(), open_entries() (+14 more)

### Community 121 - "Lever"
Cohesion: 0.12
Nodes (13): Lever, .ALL, Boost, CoolingPolicy, Epp, GpuPower, MaxState, Parking (+5 more)

### Community 122 - "reg_helpers.rs"
Cohesion: 0.22
Nodes (7): PresetCategory, Custom, Gaming, Latency, PowerEfficiency, Privacy, Workstation

### Community 123 - "images.rs"
Cohesion: 0.12
Nodes (5): base_image_flags(), image_buffer_to_image_source(), Texture<R>, TextureCache<R>, TextureCacheKey

### Community 124 - "MonotonicCubicProgress"
Cohesion: 0.25
Nodes (4): BatchDescriptor, HudFrame, MAX_BATCHES, MonotonicCubicProgress

### Community 127 - "views/gpu.rs"
Cohesion: 0.16
Nodes (7): gpu_tweaks(), GpuView, PREFERRED_GPU_ORDER, risk_index(), risk_label(), state_meta(), PrivacyView

### Community 129 - "wintune_i18n.rs"
Cohesion: 0.26
Nodes (19): find(), DATA, error_text(), errors_are_localized_with_their_details(), every_text_exists_in_all_languages_and_english_matches(), group(), ledger_title(), option() (+11 more)

### Community 130 - "elevation.rs"
Cohesion: 0.19
Nodes (5): check_elevation(), is_elevated(), is_session_user(), OwnedHandle, token_user_sid()

### Community 131 - "parking.rs"
Cohesion: 0.09
Nodes (22): apply_parking_snapshot(), BALANCED_SCHEME, capture_parking_snapshot(), capture_parking_snapshot_with(), compute_is_fully_unparked(), CoreParkingState, CoreStatus, CPMAXCORES (+14 more)

### Community 132 - "DriveMediaKind"
Cohesion: 0.17
Nodes (10): DriveMediaKind, Hdd, Nvme, Removable, Ssd, Unknown, HandleGuard, probe_drive_media_kind() (+2 more)

### Community 133 - "ui_layout_collision.rs"
Cohesion: 0.20
Nodes (15): check_view(), Harness, harness(), HEIGHT, is_text(), key(), no_text_collisions_or_overflow_at_any_width(), overlap_y() (+7 more)

### Community 134 - "RenderMode"
Cohesion: 0.12
Nodes (16): config(), CONTRAST, DEFAULT_CONTRAST, GENERATION, generation(), MODE, RenderMode, .ALL (+8 more)

### Community 135 - "BackendTweakValue"
Cohesion: 0.22
Nodes (8): BackendTweakValue, Bool, Int, Megabytes, MillisTenths, None, PercentTenths, Static

### Community 136 - "dijkstra.rs"
Cohesion: 0.24
Nodes (8): DijkstraScheduler, ExecutionOrder, ExecutionStep, NodeCost, test_dijkstra_cycle_resolution(), test_dijkstra_dependency_order(), test_dijkstra_empty_schedule(), test_dijkstra_reboot_cost_prioritizes_instant_tweaks()

### Community 137 - "task_scanner.rs"
Cohesion: 0.12
Nodes (17): canonical_task_path(), ComGuard, get_task_enabled(), is_disabled_status(), normalize_task_path(), parse_csv_line(), parse_task_state_lines(), query_single_task_detailed() (+9 more)

### Community 138 - "hardware.rs"
Cohesion: 0.23
Nodes (4): cpu_title(), HardwareView, kv(), power_plan_name()

### Community 139 - "deserialize"
Cohesion: 0.07
Nodes (18): FaultAction, ClearCbsRebootFlags, ClearMinidumps, ClearPendingRenames, RestartSystem, FaultDiagnosticsReport, MinidumpEntry, parse_multi_sz_lossless() (+10 more)

### Community 141 - ".navigate"
Cohesion: 0.07
Nodes (14): panic_payload_to_string(), BiosInfoLoaded, CpuDetected, DriverScanCompleted, GameTelemetryProbed, LatencyUpdated, MetricsSnapshot, MonitorStopped (+6 more)

### Community 143 - "ColorScheme"
Cohesion: 0.13
Nodes (9): MAX_ZOOM, MIN_ZOOM, out_of_range_values_are_clamped(), partial_json_keeps_other_defaults(), roundtrip_via_env_override(), UserSettings, apply_settings(), SlintBridge (+1 more)

### Community 145 - "diff.rs"
Cohesion: 0.28
Nodes (13): diff_pair_card(), diff_single_card(), diff_view(), DiffRow, directed_pair(), header_with_dir(), rows_for(), Tone (+5 more)

### Community 146 - "VendorKind"
Cohesion: 0.18
Nodes (10): powershell(), read_asus(), read_lenovo(), real_set_vendor_fan_mode(), real_vendor_fan_control(), vendor_target(), VendorFan, VendorKind (+2 more)

### Community 147 - "tools/automation.rs"
Cohesion: 0.07
Nodes (25): assess_system_health(), HealthSeverity, Critical, Info, Warning, install_maintenance_task(), is_maintenance_task_installed(), MaintenanceTaskKind (+17 more)

### Community 148 - "test_disks.ps1"
Cohesion: 0.29
Nodes (5): GpuVendor, Amd, Intel, Nvidia, PresetGuards

### Community 149 - "image_source.rs"
Cohesion: 0.09
Nodes (10): image_tracks_source(), init_offscreen_platform(), OffscreenPlatform, OffscreenWindow, poll_once(), solid_image(), femtovg::renderer::WGPURenderOutput, WGPURenderSource (+2 more)

### Community 150 - "BitSet256"
Cohesion: 0.24
Nodes (6): BitSet256, find_min_weight_cycle_edge(), kahn_schedule(), resolve_cycles(), SccResult, tarjan_scc()

### Community 151 - "PresetPackage"
Cohesion: 0.19
Nodes (13): build_signing_transcript(), compute_sha256(), OverrideKey, PresetMetadata, PresetPackage, sample_metadata(), Required, test_canonical_encode_decode_roundtrip_unsigned() (+5 more)

### Community 152 - "winblast_glyphs.rs"
Cohesion: 0.11
Nodes (5): GlyphKey, Atlas, ATLAS_SIZE, Slot, try_draw()

### Community 153 - ".sample"
Cohesion: 0.30
Nodes (7): active_logical_core_count(), NtCpuSampler, query_processor_group_bases(), sample_live_cpu_and_parking(), SystemMonitor, test_monitor_cold_main_thread_never_sleeps_or_spikes(), test_monitor_sample()

### Community 154 - "windows_repair.rs"
Cohesion: 0.38
Nodes (7): decode_tool_output(), last_lines(), progress_lines_are_dropped(), RepairTask, run_tool(), summary(), utf16_output_is_decoded()

### Community 155 - "dns_sandbox_e2e.rs"
Cohesion: 0.07
Nodes (30): AppState, DnsForm, DnsPage, DnsReport, problem_text(), Work, Apply, Read (+22 more)

### Community 156 - "src/engine.rs"
Cohesion: 0.09
Nodes (26): chinese_font_and_grafted_symbols_rasterize(), contrast_darkens_thin_strokes(), coords_key(), crisp_mode_puts_vertical_stems_on_full_pixels(), darkest_row(), draw(), every_bundled_font_draws_turkish_text_in_every_mode(), flat_bottomed_letters_sit_on_the_baseline_row() (+18 more)

### Community 157 - "WinBlast Optimizer — Developer & Architecture Guide"
Cohesion: 0.18
Nodes (11): Adding a New Declarative Tweak, Checklist for Adding Tweaks:, Coding & Safety Guidelines, WinBlast Optimizer — Developer & Architecture Guide, Key Subsystems:, Running Tests:, System Architecture, Testing with `SystemBackend` & `SandboxEnv` (+3 more)

### Community 158 - "OpenGLBackend"
Cohesion: 0.19
Nodes (3): OpenGLBackend, .NAME, SnapshotTargetGuard

### Community 159 - "main.rs"
Cohesion: 0.33
Nodes (6): WorkerDropGuard<P>, acquire_single_instance(), detect_screen_workarea(), main(), run_slint(), show_already_running()

### Community 160 - "itemrenderer.rs"
Cohesion: 0.05
Nodes (12): append_rect_with_radius_to_path(), GlyphBrush, Fill, Stroke, rect_to_path(), rect_with_radius_to_path(), to_femtovg_color(), to_femtovg_stops() (+4 more)

### Community 161 - "sync_vec"
Cohesion: 0.22
Nodes (4): new_model(), sync_vec(), sync_vec_grows_shrinks_and_updates(), AutomationView

### Community 163 - "sensors.rs"
Cohesion: 0.18
Nodes (3): DASH, SensorsView, temp_tone()

### Community 165 - "process.rs"
Cohesion: 0.14
Nodes (16): default_timeout(), hand_to_explorer(), hung_command_is_stopped_after_its_timeout(), kill_process_tree(), known_folder(), known_program_data_dir(), open_url_unelevated(), open_windows_page() (+8 more)

### Community 166 - "network_diag.rs"
Cohesion: 0.15
Nodes (7): DNS_CATALOG, DnsProbeResult, NetAction, FlushDns, NetworkDiagnostics, query_local_ip(), read_tcp_overrides()

### Community 168 - "edge_cases_unorthodox.rs"
Cohesion: 0.14
Nodes (5): EngineMode, Instant, Normal, test_unorthodox_concurrent_worker_event_stress(), test_unorthodox_micro_and_ultrawide_viewports()

### Community 170 - "query_nt_processor_performance_into"
Cohesion: 0.31
Nodes (7): compute_nt_cpu_deltas(), compute_nt_cpu_deltas_into(), NtQuerySystemInformation(), query_nt_processor_performance(), query_nt_processor_performance_into(), SystemProcessorPerformanceInformation, test_nt_cpu_delta_handles_idledisable_and_multigroup()

### Community 171 - "BitSet256"
Cohesion: 0.08
Nodes (6): BitSet256, .EMPTY, BitSetIter, CellBitSet256, contains_ascii_icase(), WORDS

### Community 172 - "selection_automation_e2e.rs"
Cohesion: 0.07
Nodes (10): AutoTunePlan, AutoTuneProfile, GamingLowLatency, LaptopBatterySaving, ProAudioDpc, WorkstationStability, create_auto_tune_plan(), test_iso_29119_auto_tune_plan_generation_all_profiles() (+2 more)

### Community 182 - "cpu.rs"
Cohesion: 0.43
Nodes (5): classify_efficiency_records(), query_win32_core_topology(), test_classify_efficiency_records_hybrid_and_non_ht_and_uniform(), test_cpu_detect_host_safe(), Win32CoreTopology

### Community 183 - "text_render.rs"
Cohesion: 0.18
Nodes (15): apply(), CJK_SC_FAMILY, DEFAULT_TEXT_CONTRAST, DEFAULT_TEXT_RENDERING, DEFAULT_UI_FONT, effective_family(), env_override(), font_index() (+7 more)

### Community 184 - "dashboard.rs"
Cohesion: 0.26
Nodes (6): category_buckets(), DashboardView, health_caption(), health_counts(), health_score(), health_tone()

### Community 185 - "TweakAction"
Cohesion: 0.08
Nodes (23): DynamicDwordFormula, LogicalCoreCount, TotalRamInKb, TotalRamInKbPlusMargin, PowerTargetScope, AcAndDc, AcOnly, DcOnly (+15 more)

### Community 186 - "hashset"
Cohesion: 0.31
Nodes (6): ConflictResolution, RavenEngine, test_raven_pareto_dominance(), test_raven_weighted_conflict_resolution(), TweakCriteria, MAX_NODES

### Community 187 - "DriverUpdateItem"
Cohesion: 0.18
Nodes (8): create_sandbox_test_item(), download_and_install_driver(), DriverUpdateItem, scan_online_drivers(), scan_online_drivers_with_progress(), test_create_sandbox_item_metadata(), test_driver_sandbox_lifecycle(), test_driver_sandbox_lifecycle_execution()

### Community 188 - "GLWindowSurface"
Cohesion: 0.16
Nodes (4): GLWindowSurface, Screen, Snapshot, SuspendedRenderer

### Community 255 - "planner.rs"
Cohesion: 0.16
Nodes (4): Ctx, Views, goal_id(), PlannerView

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
Cohesion: 0.11
Nodes (20): MatrixQuery, MatrixSortMode, Category, Default, NameAsc, NameDesc, Risk, Status (+12 more)

### Community 264 - "run_parking_action"
Cohesion: 0.19
Nodes (5): ParkingAction, RestoreStock, UnparkAll, run_parking_action(), ThermalAutoSample

### Community 266 - "autounattend.rs"
Cohesion: 0.23
Nodes (13): escape_win32_quoted_arg(), escape_xml(), format_reg_add_cmd(), format_reg_delete_cmd(), generate_autounattend_xml(), map_hive(), sanitize_computer_name(), sanitize_local_user() (+5 more)

### Community 268 - "views/latency.rs"
Cohesion: 0.29
Nodes (5): better(), comparison(), jitter_text(), LatencyView, ping_text()

### Community 271 - "path"
Cohesion: 0.23
Nodes (10): export_profile(), export_profile_with_settings(), import_profile(), import_profile_with_settings(), test_profile_export_import(), TweakProfile, BLANK, scan() (+2 more)

### Community 273 - "appx_scanner.rs"
Cohesion: 0.29
Nodes (7): appx_package_matches_family(), check_package_removed_ps(), split_appx_name_and_publisher(), test_appx_cache_loaded_empty_no_fallback(), test_appx_publisher_suffix_matching(), test_evaluate_package_with_kind_all_cache_branches(), test_split_appx_name_and_publisher_with_underscores_and_prefix()

### Community 274 - "service_scanner.rs"
Cohesion: 0.31
Nodes (9): check_service_start_type(), dependents(), evaluate_service(), evaluate_service_value(), evaluate_service_value_with_kind(), get_service_start_type(), start_type_name(), test_evaluate_absent_optional_service() (+1 more)

### Community 287 - ".set_status_spec"
Cohesion: 0.07
Nodes (10): PresetKind, Gaming, LaptopBattery, ProAudio, ApplyCompleted, BaselineReset, LatencyBenchmarkCompleted, PerfBenchmarkCompleted (+2 more)

### Community 288 - "app_wintune.rs"
Cohesion: 0.06
Nodes (43): changed_ids(), is_list(), PAGES, power_label(), read_data(), SettingLive, TIME_CHOICES, time_label() (+35 more)

### Community 295 - "UpdateStatus"
Cohesion: 0.18
Nodes (9): UpdateStatus, Available, Checking, Downloading, Failed, Idle, ReadyToRestart, UpToDate (+1 more)

### Community 306 - "contrast.rs"
Cohesion: 0.60
Nodes (4): endpoints_are_fixed_and_curve_is_monotonic(), lut(), MAX_GAMMA, zero_contrast_is_identity_and_more_contrast_is_darker()

### Community 307 - "enum_scm_services_by_type"
Cohesion: 0.48
Nodes (5): enum_scm_services_by_type(), query_scm_service_config(), query_scm_win32_services(), ScHandleGuard, ScmServiceRecord

### Community 313 - "GpuPowerLimits"
Cohesion: 0.31
Nodes (6): gpu_target_watts(), gpu_targets_clamped(), GpuPowerLimits, parse_gpu_power_limits(), real_gpu_power_limits(), real_gpu_power_limits_uncached()

### Community 315 - "sysprep_engine.rs"
Cohesion: 0.31
Nodes (6): acquire_registry_mount_privileges(), HiveMountGuard, HiveMountGuard<'a>, propagate_hkcu_dword(), SysprepPropagationReport, test_sysprep_propagation_sandbox()

### Community 316 - "DriverUpdateState"
Cohesion: 0.29
Nodes (7): DriverUpdateState, Downloading, Installed, Installing, ReadyToInstall, UpdateAvailable, UpToDate

### Community 317 - "StartupEntry"
Cohesion: 0.15
Nodes (13): list_startup_entries(), read_startup_approved_enabled(), scan_run_key(), scan_startup_folder(), scan_uwp_startup_tasks(), StartupEntry, StartupSource, RegistryHkcuRun (+5 more)

### Community 318 - "BackendTweakStatus"
Cohesion: 0.22
Nodes (9): BackendTweakStatus, Applied, Failed, Pending, Queued, Running, Skipped, TweakShadow (+1 more)

### Community 319 - "LeverValue"
Cohesion: 0.29
Nodes (7): LeverValue, GpuWatts, Overlay, Power, Vendor, restore_from_ledger(), write_lever()

### Community 323 - "PresetKey"
Cohesion: 0.50
Nodes (4): PresetKey, Gaming, LaptopBattery, ProAudio

## Knowledge Gaps
- **1640 isolated node(s):** `English`, `Turkish`, `German`, `French`, `Spanish` (+1635 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2695 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **157 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `TextKey` connect `Core UI Internationalization & Text Catalog` to `Disk Cleaning & Temporary File Purger`, `matrix.rs`, `hardware.rs`, `theme.rs`, `views/latency.rs`, `diff.rs`, `clean_apps.rs`, `sync_vec`, `sensors.rs`, `selection_automation_e2e.rs`, `ui_views.rs`, `dashboard.rs`, `app.rs`, `shell.rs`, `ColorScheme`, `tweak_explain.rs`, `ui_parity.rs`, `drivers.rs`, `ui_scrollbar_test.rs`, `views/startup.rs`, `views/gpu.rs`, `planner.rs`?**
  _High betweenness centrality (0.188) - this node is a cross-community bridge._
- **Are the 30 inferred relationships involving `AppState` (e.g. with `DnsPage` and `WinTuneState`) actually correct?**
  _`AppState` has 30 INFERRED edges - model-reasoned connections that need verification._
- **What connects `English`, `Turkish`, `German` to the rest of the system?**
  _1640 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Core UI Internationalization & Text Catalog` be split into smaller, more focused modules?**
  _Cohesion score 0.00315955766192733 - nodes in this community are weakly interconnected._
- **Why does `AppState` connect `Disk Cleaning & Temporary File Purger` to `spawn_guarded_worker`, `FailAtMutationBackend`, `executor/engine.rs`, `astar.rs`, `app.rs`, `in_progress_hud.rs`, `spawn_guarded_worker`, `System Architecture Changelog`, `clean_apps.rs`, `UiThemeStyle`, `RealBackend`, `cleaner.rs`, `WorkerEvent`, `registry_scanner.rs`, `game_prereqs.rs`, `parking.rs`, `FailAtMutationBackend`, `componenthandle`, `disks.rs`, `ui_views.rs`, `LazyPayload`, `CoreEvent`, `TaskCache`, `net_latency.rs`, `.setup`, `app.rs`, `backend.rs`, `shell.rs`, `ThermalMode`, `ColorScheme`, `tweak_explain.rs`, `catalog`, `InstalledAppxPackage`, `ui_parity.rs`, `HibernationStatus`, `PdhParkingCollector`, `drivers.rs`, `Changelog`, `views/startup.rs`, `apply_lever`, `views/gpu.rs`, `parking.rs`, `DriveMediaKind`, `ui_layout_collision.rs`, `dijkstra.rs`, `hardware.rs`, `deserialize`, `.navigate`, `ColorScheme`, `rc`, `diff.rs`, `tools/automation.rs`, `windows_repair.rs`, `dns_sandbox_e2e.rs`, `WinBlast Optimizer — Developer & Architecture Guide`, `sync_vec`, `sensors.rs`, `network_diag.rs`, `edge_cases_unorthodox.rs`, `selection_automation_e2e.rs`, `dashboard.rs`, `TweakAction`, `hashset`, `DriverUpdateItem`, `planner.rs`, `instant`, `matrix.rs`, `SystemMetrics`, `WindowsInfo`, `run_parking_action`, `autounattend.rs`, `CachedScanBackend<'a>`, `views/latency.rs`, `LiveServiceInfo`, `GameProfile`, `LiveServiceInfo`, `RestorePoint`, `.set_status_spec`, `app_wintune.rs`, `UpdateStatus`, `serialize`, `StartupEntry`, `CleanTargetScan`?**
  _High betweenness centrality (0.182) - this node is a cross-community bridge._
- **Should `action_button_guarded` be split into smaller, more focused modules?**
  _Cohesion score 0.008298755186721992 - nodes in this community are weakly interconnected._
- **Why does `SandboxEnv` connect `SandboxEnv` to `instant`, `ui_layout_collision.rs`, `FailAtMutationBackend`, `Integration Suite: Tweak Sandbox E2E`, `task_scanner.rs`, `executor/engine.rs`, `CachedScanBackend<'a>`, `deserialize`, `LiveServiceInfo`, `GameProfile`, `in_progress_hud.rs`, `VendorKind`, `tools/automation.rs`, `dns_sandbox_e2e.rs`, `WinBlast Optimizer — Developer & Architecture Guide`, `Win32 Registry Scanner & Mutator`, `app_wintune.rs`, `registry_scanner.rs`, `network_diag.rs`, `game_prereqs.rs`, `edge_cases_unorthodox.rs`, `selection_automation_e2e.rs`, `serialize`, `disks.rs`, `ui_views.rs`, `GpuPowerLimits`, `AppxCache`, `task_scanner.rs`, `MetricsSampler`, `DriverUpdateItem`, `CoreEvent`, `sysprep_engine.rs`, `.take_injected_error`, `autounattend.rs`, `.setup`, `backend.rs`, `shell.rs`, `wintune_sandbox_e2e.rs`, `edge_cases_unorthodox.rs`, `FailAtMutationBackend`, `restore_point.rs`, `catalog`, `Project History & Release Version Ledger`, `ui_parity.rs`, `HibernationStatus`, `PdhParkingCollector`, `storage.rs`, `dns_sandbox_e2e.rs`, `apply_lever`, `SandboxState`?**
  _High betweenness centrality (0.101) - this node is a cross-community bridge._