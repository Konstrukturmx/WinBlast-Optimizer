# Graph Report - WinBlast0  (2026-12-01)

## Corpus Check
- 182 files · ~462,229 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 122 file(s) not represented in the graph (top: .slint 79, .toml 19, .ttf 7)
- WARNING: 122 of 346 files seen (35%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 6426 nodes · 13638 edges · 339 communities (168 shown, 171 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 864 edges (avg confidence: 0.78)
- Token cost: 13,424 input · 14,275 output

## Graph Freshness
- Built from commit: `822d9480`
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
- UiThemeStyle
- GPU Silicon & Hardware Tuning Policies
- Hardware Diagnostics & GPU Silicon Tuning
- registry_scanner.rs
- Win32 Registry Scanner & Mutator
- RealBackend
- cleaner.rs
- Language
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
- State Ledger & Restore Point Engine
- task_scanner.rs
- driver_update.rs
- real_windows_env.rs
- WinBlast Optimizer
- FilterStrictSelection
- FeatureInstallState
- .take_injected_error
- thermal_modes.rs
- deserialize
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
- RegStringValue
- shell.rs
- ThermalMode
- diff_sync.rs
- Runtime
- wintune_sandbox_e2e.rs
- Texture
- ColorScheme
- parse_guid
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
- CoreParkingState
- diff.rs
- lazy_loader.rs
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
- parse_cim_devices
- main.rs
- .brush_to_paint
- sync_vec
- sensors.rs
- process.rs
- network_diag.rs
- TimedCommand
- query_nt_processor_performance_into
- BitSet256
- cpu.rs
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
- SystemMetrics
- WindowsInfo
- run_parking_action
- SandboxEnv
- autounattend.rs
- CachedScanBackend<'a>
- views/latency.rs
- LiveServiceInfo
- BiosSystemInfo
- GameProfile
- restart_explorer_safely
- service_scanner.rs
- .block_telemetry_hosts
- LiveServiceInfo
- RestorePoint
- StackFmt<N>
- .set_status_spec
- app_wintune.rs
- PdhParkingCollector
- UpdateStatus
- serialize
- contrast.rs
- enum_scm_services_by_type
- UpdateState
- MetricsSampler
- WindowsOptionalFeature
- DriverUpdateState
- StartupSource
- BackendTweakStatus
- CpuInfo
- BitSetIter
- PowerSchemeInfo
- ThermalHealth
- HostWrites
- NodeCost
- PowerCapabilities
- resolve_persistent_app_dir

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

## Communities (339 total, 171 thin omitted)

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
Cohesion: 0.07
Nodes (22): aot_prewarm_and_zero_alloc_borrowed_reads(), atomic_epoch_invalidation_fences_all_entries_in_o1(), CacheMetrics, CacheMetricsSnapshot, CachePadded, CacheSet, CacheSet<K, V>, CacheSlot (+14 more)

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
Cohesion: 0.08
Nodes (47): LedgerEntry, is_unsupported_power_guid_error(), escape_pipe(), format_pipe_reg_target(), parse_pipe_reg_target(), unescape_pipe(), apply_action_slice_with(), apply_registry_value() (+39 more)

### Community 11 - "astar.rs"
Cohesion: 0.15
Nodes (8): AStarNode, AStarPlanner, BitSet256, OptimizationGoal, OptimizationPlan, test_astar_finds_optimal_gaming_path(), test_astar_respects_reboot_constraint(), TweakCandidate

### Community 12 - "theme.rs"
Cohesion: 0.05
Nodes (36): ADMIN_RUN_MSG, ERROR_PREFIX_TABLE, KFM_REDIRECT_MSG, POLICY_LOCKED_LABEL, PresetKey, Gaming, LaptopBattery, ProAudio (+28 more)

### Community 13 - "app.rs"
Cohesion: 0.09
Nodes (34): localize_ledger_action(), CAT_BROWSERS, CAT_DEVELOPMENT, CAT_DIAGNOSTICS, CAT_MEDIA, CAT_UTILITIES, CATEGORY_TABLE, contains_ascii_ci() (+26 more)

### Community 14 - "astar.rs"
Cohesion: 0.04
Nodes (49): ScanDetailKind, AppxInstalled, AppxInstalledPs, AppxNoPackage, AppxRemovedOptimized, AppxRemovedPs, BinaryMatch, BinaryNotConfigured (+41 more)

### Community 15 - "power.rs"
Cohesion: 0.06
Nodes (9): fallback_scheme_name(), is_on_ac_power(), parse_guid_rejects_non_ascii_without_panicking(), query_hibernation_and_standby(), resolve_indirect_string(), set_hibernation_enabled(), set_usb_root_hub_power_saving(), strip_indirect_prefix() (+1 more)

### Community 16 - "in_progress_hud.rs"
Cohesion: 0.07
Nodes (35): load_embedded_rules(), test_unorthodox_concurrent_worker_event_stress(), test_real_backend_readonly_live_host_audit(), a1_write_ahead_rows_are_committed(), a2_foreign_prior_types_round_trip_byte_exact(), a2_rollback_removes_created_keys(), a4_reset_to_default_leaves_absent_values_absent(), a4_undo_restores_user_value_not_default() (+27 more)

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
Cohesion: 0.14
Nodes (10): AppState, satisfies(), WinTuneOutcome, Bulk, Crashed, Set, Undone, SettingValue (+2 more)

### Community 21 - "spawn_guarded_worker"
Cohesion: 0.09
Nodes (7): spawn_guarded_worker(), DiskTrimCompleted, ExplorerRestarted, FaultActionDone, OneDriveEdgeResult, ScheduledTaskRunResult, record_then_change()

### Community 22 - "load_embedded_rules"
Cohesion: 0.17
Nodes (23): diff(), guard(), hive(), key_values(), Maker, PARKING_SETTINGS, powercfg_q(), probe() (+15 more)

### Community 23 - "updater.rs"
Cohesion: 0.13
Nodes (24): apply_and_restart(), check_latest_release(), clean_exe_path(), CURL_HTTPS_ONLY, download_release_asset(), DOWNLOAD_URL_PREFIX, fetch_url_json(), GhAsset (+16 more)

### Community 24 - "System Architecture Changelog"
Cohesion: 0.06
Nodes (31): ActiveView, AdvancedMatrix, .ALL_VIEWS, AutomationCenter, BackupCenter, CleanAndApps, CoreParking, DiskHealth (+23 more)

### Community 25 - "clean_apps.rs"
Cohesion: 0.17
Nodes (9): CleanAppsSubTab, AppxFeatures, DiskCleaner, WinGetInstaller, CleanAppsView, folded(), format_mb(), target_id() (+1 more)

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
Cohesion: 0.13
Nodes (30): check_dword(), connected_monitor_ids(), DISPLAY_CLASS_LOWER, evaluate_dword(), evaluate_dword_value(), evaluate_dword_value_with_kind(), get_binary(), get_dword() (+22 more)

### Community 31 - "Win32 Registry Scanner & Mutator"
Cohesion: 0.07
Nodes (27): BinaryReader, DIGEST_LEN, FORMAT_REVISION_V1, HEADER_LEN, MAX_AUTHOR_LEN, MAX_DESCRIPTION_LEN, MAX_OVERRIDE_COUNT, MAX_PACKAGE_BYTES (+19 more)

### Community 33 - "cleaner.rs"
Cohesion: 0.07
Nodes (31): CleanExecutionReport, CleanTargetKind, .ALL, DeliveryOptimizationCache, Prefetch, RecycleBin, ThumbnailCache, UserTemp (+23 more)

### Community 34 - "Language"
Cohesion: 0.12
Nodes (27): Language, .ALL, Chinese, English, French, German, Japanese, Russian (+19 more)

### Community 35 - "WorkerEvent"
Cohesion: 0.04
Nodes (46): WorkerEvent, AppxAndFeaturesLoaded, AppxBatchRemoved, AppxScanFailed, CleanExecuted, CleanScanFailed, CleanTargetsScanned, CoreParkingActionCompleted (+38 more)

### Community 36 - "registry_scanner.rs"
Cohesion: 0.14
Nodes (32): CachedScanBackend, RiskValuation, TweakDefinition, ActionEval, Evaluated, FeatureAuthRequired, SkippedPower, evaluate_single_action() (+24 more)

### Community 37 - "wintune_catalog.rs"
Cohesion: 0.05
Nodes (58): BuildRange, EMBEDDED, Kind, Choice, Power, LEDGER_PREFIX, ledger_title(), OpFlags (+50 more)

### Community 39 - "game_prereqs.rs"
Cohesion: 0.11
Nodes (28): catalog_undetected(), detect_directx_legacy(), detect_dotnet_desktop_8(), detect_dotnet_desktop_9(), detect_dotnet_framework_481(), detect_openal(), detect_vcredist_2015_2022_x64(), detect_vcredist_2015_2022_x86() (+20 more)

### Community 40 - "parking.rs"
Cohesion: 0.10
Nodes (22): RollbackRefreshData, test_gpu_vendor_compatibility(), detect_dxgi_vram_table(), detect_gpus(), detect_vendor(), DetectedGpu, DevInfoGuard, DISPLAY_CLASS_PREFIX (+14 more)

### Community 41 - "risk.rs"
Cohesion: 0.07
Nodes (25): EMBEDDED_CATALOG_AI_PRIVACY_EXT, EMBEDDED_CATALOG_APPX, EMBEDDED_CATALOG_GAMING_LATENCY_ULTRA, EMBEDDED_CATALOG_HARDWARE, EMBEDDED_CATALOG_OS_SETTINGS, EMBEDDED_CATALOG_PERF_POWER_EXT, EMBEDDED_CATALOG_PRIVACY, EMBEDDED_CATALOG_REGISTRY_LAG (+17 more)

### Community 42 - "monitor.rs"
Cohesion: 0.09
Nodes (12): CPU_SAMPLE_MIN_INTERVAL, GetPerformanceInfo(), NtQueryTimerResolution(), PerformanceInformation, query_nt_timer_resolution(), query_system_perf_info(), query_system_process_and_thread_counts(), query_system_thread_count() (+4 more)

### Community 43 - "FailAtMutationBackend"
Cohesion: 0.08
Nodes (8): is_reversible_action(), LedgerEntryView, LedgerEntryView<'a>, StateLedger, .SCHEMA_VERSION, SystemBaseline, test_ledger_crud(), apply_tweak()

### Community 45 - "features_apps.rs"
Cohesion: 0.14
Nodes (19): AI_BLOAT_PREFIXES, check_onedrive_kfm_active(), CURATED_WINGET_APPS, DISM_LOCK, extract_winget_error_detail(), find_onedrive_setup_exe(), is_progress_noise_char(), PROTECTED_CORE_PREFIXES (+11 more)

### Community 46 - "svc_mutator.rs"
Cohesion: 0.08
Nodes (30): test_error_formatting(), test_error_helpers(), WinBlastError, AppX, Backup, Com, Database, DatabaseConversion (+22 more)

### Community 47 - "WGPUBackend"
Cohesion: 0.05
Nodes (20): BeginRendering, Acquired, Skipped, GraphicsBackend, .NAME, WindowSurface, composite_alpha_mode(), femtovg::renderer::WGPURenderOutput (+12 more)

### Community 49 - "vm_wintune.rs"
Cohesion: 0.18
Nodes (17): guard(), key_dump(), offered(), op_key(), powercfg_value(), reg_query(), run(), sc_start() (+9 more)

### Community 50 - "componenthandle"
Cohesion: 0.28
Nodes (3): AboutView, REPO_NAME, REPO_URL

### Community 51 - "disks.rs"
Cohesion: 0.07
Nodes (34): ata_fixture_goodram_cx400_g2_unknown_unit_is_not_available(), ata_receive_drive_data(), DiskPerformanceSnapshot, DiskSubsystemReport, DriveSmartData, extract_null_terminated_str(), HandleGuard, hex_fixture() (+26 more)

### Community 52 - "ui_render_preview.rs"
Cohesion: 0.08
Nodes (11): EngineMode, Instant, Normal, test_unorthodox_micro_and_ultrawide_viewports(), H, Headless, render_all_views(), render_preview_frames() (+3 more)

### Community 53 - "GLItemRenderer<'a, R>"
Cohesion: 0.05
Nodes (9): append_rect_with_radius_to_path(), GLItemRenderer<'a, R>, is_drawn_by_wrapping_opacity(), passes_to_wrapped_backdrop_blur(), rect_to_path(), rect_with_radius_to_path(), PhysicalBorderRadius, PhysicalPoint (+1 more)

### Community 55 - "ui_views.rs"
Cohesion: 0.07
Nodes (66): DiagnosticsView, ISSUES_URL, open_external(), about_shows_real_version_and_style_studio_switches_style(), automation_profiles_autotune_trim_health_and_maintenance(), backup_ledger_undo_reverts_an_applied_tweak(), backup_restore_point_profile_and_unattend_roundtrip_in_sandbox(), clean_apps_appx_filter_protected_core_and_selection() (+58 more)

### Community 56 - "LazyPayload"
Cohesion: 0.16
Nodes (9): background_panic_is_contained_and_clears_in_flight_flag(), background_probe_delivers_payload_without_blocking(), LazyLoader, LazyPayload, Bios, Disks, Drivers, Thermals (+1 more)

### Community 57 - "CoreEvent"
Cohesion: 0.09
Nodes (23): CoreEvent, AutoTuneCompleted, BiosInfoLoaded, CleanerCleanCompleted, CleanerScanCompleted, DiskReportLoaded, DriverScanCompleted, HealthScoreUpdated (+15 more)

### Community 58 - "State Ledger & Restore Point Engine"
Cohesion: 0.16
Nodes (9): appx_package_matches_family(), AppxCache, check_package_removed(), check_package_removed_ps(), split_appx_name_and_publisher(), test_appx_cache_loaded_empty_no_fallback(), test_appx_publisher_suffix_matching(), test_evaluate_package_with_kind_all_cache_branches() (+1 more)

### Community 59 - "task_scanner.rs"
Cohesion: 0.09
Nodes (20): SandboxOp, AppxRemove, BlockHosts, CleanExecuted, CreateRestorePoint, ExplorerRestarted, FeatureSet, GpuMsi (+12 more)

### Community 61 - "driver_update.rs"
Cohesion: 0.18
Nodes (13): backup_root(), create_sandbox_test_item(), download_and_install_driver(), MAX_RETRIES, PS_UTF8, test_backup_root_exists(), test_create_sandbox_item_metadata(), test_driver_sandbox_lifecycle() (+5 more)

### Community 62 - "real_windows_env.rs"
Cohesion: 0.08
Nodes (7): is_known_numeric_reg_sz(), test_known_numeric_reg_sz(), FILE_ATTRIBUTE_REPARSE_POINT, HkcuTestEnvGuard, TempTestEnvGuard, test_ntfs_junction_and_readonly_cleanup_sandbox(), test_real_win32_registry_types_numeric_sz_binary_and_tree_roundtrip()

### Community 63 - "WinBlast Optimizer"
Cohesion: 0.10
Nodes (20): 1. 🦀 Pure-Rust Rune Engine & Zero-Lag GUI, 2. 🛡️ Dual-Layer Transactional Rollback & Safety, 3. ⏱️ NT Kernel Telemetry & Microsecond Latency Suite, 4. 🧠 Intelligent Hardware & CPU Core Parking Engine, Advanced Optimization Matrix (168 Curated Tweaks), Build Commands, Building & Verification, Comprehensive Quality Assurance & Test Matrix (+12 more)

### Community 64 - "FilterStrictSelection"
Cohesion: 0.13
Nodes (8): MAX_TWEAKS, ConfirmationRequirement, Confirmed, NotRequired, Required, FilterableEntry, FilterStrictSelection, SelectionMetrics

### Community 65 - "FeatureInstallState"
Cohesion: 0.15
Nodes (17): FeatureInstallState, Disabled, DisablePending, Enabled, EnablePending, Removed, OptionalFeatureKind, Capability (+9 more)

### Community 66 - ".take_injected_error"
Cohesion: 0.09
Nodes (3): optional_feature_matches(), SetHags, SetMpo

### Community 67 - "thermal_modes.rs"
Cohesion: 0.05
Nodes (69): ACTION_KIND, apply_lever(), apply_levers(), ASUS_THROTTLE_POLICY, automatic_cycling_never_grows_the_ledger(), change_lever(), class1_variants_recorded_when_present(), decide_respects_ceiling_and_heat() (+61 more)

### Community 68 - "deserialize"
Cohesion: 0.06
Nodes (56): decode_hex(), decode_hex_rejects_non_ascii_without_panicking(), encode_hex(), is_list_of(), list_items(), list_items_are_edited_without_touching_the_rest(), merge_composite_pair(), merge_list_item() (+48 more)

### Community 69 - "autounattend.rs"
Cohesion: 0.10
Nodes (13): OsRequirement, Reversibility, Instant, RequiresLogoff, RequiresPackageReinstall, RequiresReboot, MUTATION_LOCK, TweakState (+5 more)

### Community 70 - "TaskCache"
Cohesion: 0.11
Nodes (15): DriverCategory, Audio, Biometric, Bluetooth, Camera, Chipset, Display, Input (+7 more)

### Community 71 - "i-slint-renderer-femtovg/lib.rs"
Cohesion: 0.06
Nodes (7): FemtoVGOpenGLRenderer, FemtoVGOpenGLRendererExt, FemtoVGRenderer<B>, FemtoVGRenderer<opengl::OpenGLBackend>, FemtoVGRendererExt, PhysicalSize, select_render_target()

### Community 72 - "net_latency.rs"
Cohesion: 0.20
Nodes (10): DpcJitterResult, LatencyBenchmarkSnapshot, measure_dpc_jitter(), PING_TARGETS, PingTarget, probe_network_target(), run_full_latency_benchmark(), TargetPingResult (+2 more)

### Community 73 - "reg_mutator.rs"
Cohesion: 0.19
Nodes (22): normalize_reg_value_name(), delete_key_if_empty(), delete_tree(), delete_value(), delete_value_for_vendor(), delete_value_literal(), REG_DELETE_RIGHT, restore_tree() (+14 more)

### Community 74 - "tools/startup.rs"
Cohesion: 0.16
Nodes (20): set_scheduled_task_enabled(), CRITICAL_CORE_SERVICES, encode_startup_approved_bytes(), expand_system_root_vars(), expand_system_root_vars_handles_multibyte_paths(), is_microsoft_run_command(), is_microsoft_service_binary(), is_protected_core_service() (+12 more)

### Community 75 - "ps_runner.rs"
Cohesion: 0.18
Nodes (15): block_telemetry_hosts(), block_telemetry_hosts_in_content(), find_exact_marker_line(), HOSTS_BLOCK_FOOTER, HOSTS_BLOCK_HEADER, hosts_file_path(), hosts_not_yet_blocked(), hosts_not_yet_blocked_lists_only_new_hosts() (+7 more)

### Community 77 - "OpenGLBackend"
Cohesion: 0.06
Nodes (11): FemtoVGRenderer<OpenGLBackend>, GLWindowSurface, Screen, Snapshot, OpenGLBackend, .NAME, OpenGLInterface, SnapshotTargetGuard (+3 more)

### Community 78 - ".setup"
Cohesion: 0.21
Nodes (9): cached_disk_report(), ComponentThermal, NVIDIA_SMI_STATUS, probe_acpi_wmi_and_perf(), probe_gpu_thermals(), read_cpu_temp(), SystemThermalSnapshot, test_thermal_snapshot_read_no_panic() (+1 more)

### Community 79 - "app.rs"
Cohesion: 0.03
Nodes (63): ActiveDropdown, ColorScheme, Language, None, ThemeMode, ThemeStyle, AppMode, Advanced (+55 more)

### Community 80 - "backend.rs"
Cohesion: 0.12
Nodes (8): SandboxMetricsSampler, SandboxTempDir, temp_ledger(), test_parking_action_fails_closed_when_unreadable(), test_parking_undo_is_pinned_to_original_plan(), test_restore_stock_allows_parking_and_is_undoable(), test_sandbox_core_parking_labels_metrics_and_power_sync(), CleanTargetScan

### Community 81 - "core/theme.rs"
Cohesion: 0.06
Nodes (50): ACCENT, ACCENT_HOVER, ACCENT_PRESS, accent_stays_distinct_from_danger_and_success(), BADGE_ALPHA, BG_CARD, BG_CARD_HOVER, BG_PRIMARY (+42 more)

### Community 83 - "shell.rs"
Cohesion: 0.10
Nodes (9): _assert_model_types(), elapsed_formatting(), format_elapsed(), LANGUAGE_EN_NAMES, MAX_TOASTS, Shell, TextSettings, toast_tone() (+1 more)

### Community 84 - "ThermalMode"
Cohesion: 0.10
Nodes (17): AutoGovernor, .CONFIRMATIONS, .MIN_DWELL_S, AutoInput, Load, Temperature, decide(), heat_tweak_order() (+9 more)

### Community 86 - "diff_sync.rs"
Cohesion: 0.13
Nodes (9): StackFmt, MAX_TELEMETRY_CHANNELS, PreInternedStrings, TelemetryChannelSpec, TelemetryDiffSync, TelemetryShadow, TweakDiffSync, TweakSnapshot (+1 more)

### Community 87 - "Runtime"
Cohesion: 0.22
Nodes (12): backup_driver(), download_and_install_driver_with_progress(), DriverError, BackupFailed, DownloadFailed, InstallFailed, Other, ScanFailed (+4 more)

### Community 88 - "wintune_sandbox_e2e.rs"
Cohesion: 0.07
Nodes (93): catalog(), apply_tweak_with(), undo_tweak_with(), apply_setting(), undo_setting(), scan_setting(), a_failure_halfway_restores_everything(), a_pause_chosen_in_windows_or_expired_is_not_taken_for_ours() (+85 more)

### Community 89 - "Texture"
Cohesion: 0.10
Nodes (16): Texture, TextureCache, blur_and_colorize(), CanvasRc, FemtovgBoxShadowCache, GLItemRenderer, ItemGraphicsCache, ItemGraphicsCacheEntry (+8 more)

### Community 90 - "ColorScheme"
Cohesion: 0.10
Nodes (14): MAX_ZOOM, MIN_ZOOM, out_of_range_values_are_clamped(), partial_json_keeps_other_defaults(), ColorScheme, .ALL, CrimsonSunset, CyberIndigo (+6 more)

### Community 91 - "parse_guid"
Cohesion: 0.24
Nodes (20): create_and_activate_performance_plan(), format_guid(), get_active_power_scheme(), list_power_schemes(), LocalGuidPtr, map_win32_err(), normalize_guid_str(), parse_guid() (+12 more)

### Community 92 - "edge_cases_unorthodox.rs"
Cohesion: 0.19
Nodes (13): apply_legacy_f8_boot_menu(), BitLockerProtectionState, Indeterminate, ProtectedOn, ProtectionOff, BootMenuPolicyResult, AppliedLegacy, RestoredStandard (+5 more)

### Community 94 - "tbw.rs"
Cohesion: 0.12
Nodes (23): controller_variants_without_phison_firmware_are_not_guessed(), crucial_bx100_bx200_are_not_matched(), F1, F6, is_phison_firmware(), is_virtual_disk_model(), known_families_resolve(), lookup_sata_write_counter() (+15 more)

### Community 95 - "dns_config.rs"
Cohesion: 0.13
Nodes (15): DohServer, find_adapter(), FIND_DEFAULT, guid_ok(), LEDGER_ID, lookup_works(), only_plain_https_templates_and_real_adapter_ids_pass(), parse() (+7 more)

### Community 96 - "restore_point.rs"
Cohesion: 0.17
Nodes (9): create_restore_point(), ensure_preflight_restore_point(), ensure_preflight_restore_point_with(), is_recent_restore_point_present_with(), parse_restore_point_time(), protection_enabled(), set_protection(), test_ensure_preflight_restore_point_sandbox() (+1 more)

### Community 97 - "tweak_explain.rs"
Cohesion: 0.18
Nodes (16): accented_languages_are_not_transliterated(), DATA, every_catalog_tweak_has_explanation_and_impact(), every_ledger_action_id_has_explanation(), Explain, get(), Impact, impact() (+8 more)

### Community 98 - "SettingValues"
Cohesion: 0.15
Nodes (18): changed_ids(), simulate_preset_dry_run(), export_profile(), export_profile_with_settings(), import_profile(), import_profile_with_settings(), test_profile_export_import(), TweakProfile (+10 more)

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
Cohesion: 0.35
Nodes (8): Result, format_sc_output(), output_has_sc_code(), sc_start_mode(), set_service_start_type(), start_service(), stop_service(), validate_service_name()

### Community 116 - "views/startup.rs"
Cohesion: 0.16
Nodes (14): StartupSortMode, NameAsc, NameDesc, Source, StatusActiveFirst, StatusInactiveFirst, build_rows(), is_run_once() (+6 more)

### Community 117 - "lazy_loader.rs"
Cohesion: 0.20
Nodes (10): DriverProgress, BackingUp, Comparing, Complete, Downloading, Failed, Idle, Installing (+2 more)

### Community 118 - "GameOverlaySettings"
Cohesion: 0.13
Nodes (9): GameOverlaySettings, GameSuitabilityReport, OverlaySetting, DvrDisabled, GameBarDisabled, GameModeEnabled, read_u32(), SuitabilityCheck (+1 more)

### Community 120 - "gaming.rs"
Cohesion: 0.12
Nodes (11): GamingSubTab, FpsBenchmark, GameOverlay, GameProfiles, GameSuitability, LiveMonitor, dns_category(), dns_status() (+3 more)

### Community 121 - "Lever"
Cohesion: 0.14
Nodes (11): Lever, .ALL, Boost, CoolingPolicy, Epp, GpuPower, MaxState, Parking (+3 more)

### Community 122 - "reg_helpers.rs"
Cohesion: 0.22
Nodes (7): PresetCategory, Custom, Gaming, Latency, PowerEfficiency, Privacy, Workstation

### Community 123 - "images.rs"
Cohesion: 0.11
Nodes (5): base_image_flags(), image_buffer_to_image_source(), Texture<R>, TextureCache<R>, TextureCacheKey

### Community 124 - "MonotonicCubicProgress"
Cohesion: 0.25
Nodes (4): BatchDescriptor, HudFrame, MAX_BATCHES, MonotonicCubicProgress

### Community 127 - "Ctx"
Cohesion: 0.16
Nodes (3): Ctx, Views, PrivacyView

### Community 129 - "wintune_i18n.rs"
Cohesion: 0.26
Nodes (19): find(), DATA, error_text(), errors_are_localized_with_their_details(), every_text_exists_in_all_languages_and_english_matches(), group(), ledger_title(), option() (+11 more)

### Community 130 - "elevation.rs"
Cohesion: 0.19
Nodes (5): check_elevation(), is_elevated(), is_session_user(), OwnedHandle, token_user_sid()

### Community 131 - "parking.rs"
Cohesion: 0.14
Nodes (18): apply_parking_snapshot(), BALANCED_SCHEME, capture_parking_snapshot(), capture_parking_snapshot_with(), CPMAXCORES, CPMAXCORES1, CPMINCORES, CPMINCORES1 (+10 more)

### Community 132 - "disks.rs"
Cohesion: 0.05
Nodes (21): detect_platform_security_info(), DriveMediaKind, Hdd, Nvme, Removable, Ssd, Unknown, HandleGuard (+13 more)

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
Cohesion: 0.27
Nodes (8): DijkstraScheduler, ExecutionOrder, ExecutionStep, test_dijkstra_cycle_resolution(), test_dijkstra_dependency_order(), test_dijkstra_empty_schedule(), test_dijkstra_reboot_cost_prioritizes_instant_tweaks(), MAX_NODES

### Community 137 - "task_scanner.rs"
Cohesion: 0.10
Nodes (19): canonical_task_path(), ComGuard, decode_oem_bytes(), get_task_enabled(), is_disabled_status(), normalize_task_path(), parse_csv_line(), parse_task_state_lines() (+11 more)

### Community 138 - "hardware.rs"
Cohesion: 0.23
Nodes (4): cpu_title(), HardwareView, kv(), power_plan_name()

### Community 139 - "FaultDiagnosticsReport"
Cohesion: 0.12
Nodes (11): FaultAction, ClearCbsRebootFlags, ClearMinidumps, ClearPendingRenames, RestartSystem, FaultDiagnosticsReport, MinidumpEntry, parse_multi_sz_lossless() (+3 more)

### Community 141 - ".navigate"
Cohesion: 0.07
Nodes (14): panic_payload_to_string(), BiosInfoLoaded, CpuDetected, DriverScanCompleted, GameTelemetryProbed, LatencyUpdated, MetricsSnapshot, MonitorStopped (+6 more)

### Community 143 - "ColorScheme"
Cohesion: 0.18
Nodes (5): roundtrip_via_env_override(), UserSettings, apply_settings(), SlintBridge, write_bmp()

### Community 144 - "CoreParkingState"
Cohesion: 0.19
Nodes (4): compute_is_fully_unparked(), CoreParkingState, CoreStatus, test_core_parking_detect()

### Community 145 - "diff.rs"
Cohesion: 0.28
Nodes (13): diff_pair_card(), diff_single_card(), diff_view(), DiffRow, directed_pair(), header_with_dir(), rows_for(), Tone (+5 more)

### Community 147 - "tools/automation.rs"
Cohesion: 0.05
Nodes (35): assess_system_health(), AutoTunePlan, AutoTuneProfile, GamingLowLatency, LaptopBatterySaving, ProAudioDpc, WorkstationStability, create_auto_tune_plan() (+27 more)

### Community 148 - "test_disks.ps1"
Cohesion: 0.29
Nodes (5): GpuVendor, Amd, Intel, Nvidia, PresetGuards

### Community 149 - "image_source.rs"
Cohesion: 0.13
Nodes (6): image_tracks_source(), init_offscreen_platform(), OffscreenPlatform, OffscreenWindow, poll_once(), solid_image()

### Community 150 - "BitSet256"
Cohesion: 0.24
Nodes (6): BitSet256, find_min_weight_cycle_edge(), kahn_schedule(), resolve_cycles(), SccResult, tarjan_scc()

### Community 151 - "PresetPackage"
Cohesion: 0.13
Nodes (19): build_signing_transcript(), compute_sha256(), OverrideKey, ParamValue, Bool, Bytes, I64, Str (+11 more)

### Community 152 - "winblast_glyphs.rs"
Cohesion: 0.11
Nodes (5): GlyphKey, Atlas, ATLAS_SIZE, Slot, try_draw()

### Community 153 - ".sample"
Cohesion: 0.27
Nodes (7): active_logical_core_count(), NtCpuSampler, query_processor_group_bases(), sample_live_cpu_and_parking(), SystemMonitor, test_monitor_cold_main_thread_never_sleeps_or_spikes(), test_monitor_sample()

### Community 154 - "windows_repair.rs"
Cohesion: 0.38
Nodes (7): decode_tool_output(), last_lines(), progress_lines_are_dropped(), RepairTask, run_tool(), summary(), utf16_output_is_decoded()

### Community 155 - "dns_sandbox_e2e.rs"
Cohesion: 0.06
Nodes (47): AppState, DnsForm, DnsPage, DnsReport, problem_text(), Work, Apply, Read (+39 more)

### Community 156 - "src/engine.rs"
Cohesion: 0.09
Nodes (26): chinese_font_and_grafted_symbols_rasterize(), contrast_darkens_thin_strokes(), coords_key(), crisp_mode_puts_vertical_stems_on_full_pixels(), darkest_row(), draw(), every_bundled_font_draws_turkish_text_in_every_mode(), flat_bottomed_letters_sit_on_the_baseline_row() (+18 more)

### Community 157 - "WinBlast Optimizer — Developer & Architecture Guide"
Cohesion: 0.18
Nodes (11): Adding a New Declarative Tweak, Checklist for Adding Tweaks:, Coding & Safety Guidelines, WinBlast Optimizer — Developer & Architecture Guide, Key Subsystems:, Running Tests:, System Architecture, Testing with `SystemBackend` & `SandboxEnv` (+3 more)

### Community 158 - "parse_cim_devices"
Cohesion: 0.31
Nodes (9): cim_and_store_json_parse(), enumerate_pnputil_devices(), enumerate_pnputil_driver_store(), json_items(), json_str(), parse_cim_devices(), parse_store_packages(), PnpDeviceInfo (+1 more)

### Community 159 - "main.rs"
Cohesion: 0.33
Nodes (6): WorkerDropGuard<P>, acquire_single_instance(), detect_screen_workarea(), main(), run_slint(), show_already_running()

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
Cohesion: 0.17
Nodes (13): default_timeout(), hand_to_explorer(), known_folder(), known_program_data_dir(), open_url_unelevated(), open_windows_page(), paths_and_unknown_names_are_unchanged(), resolve_program() (+5 more)

### Community 166 - "network_diag.rs"
Cohesion: 0.15
Nodes (7): DNS_CATALOG, DnsProbeResult, NetAction, FlushDns, NetworkDiagnostics, query_local_ip(), read_tcp_overrides()

### Community 168 - "TimedCommand"
Cohesion: 0.33
Nodes (4): hung_command_is_stopped_after_its_timeout(), kill_process_tree(), output_is_captured(), TimedCommand

### Community 170 - "query_nt_processor_performance_into"
Cohesion: 0.31
Nodes (7): compute_nt_cpu_deltas(), compute_nt_cpu_deltas_into(), NtQuerySystemInformation(), query_nt_processor_performance(), query_nt_processor_performance_into(), SystemProcessorPerformanceInformation, test_nt_cpu_delta_handles_idledisable_and_multigroup()

### Community 171 - "BitSet256"
Cohesion: 0.08
Nodes (6): BitSet256, .EMPTY, BitSetIter, CellBitSet256, contains_ascii_icase(), WORDS

### Community 182 - "cpu.rs"
Cohesion: 0.43
Nodes (5): classify_efficiency_records(), query_win32_core_topology(), test_classify_efficiency_records_hybrid_and_non_ht_and_uniform(), test_cpu_detect_host_safe(), Win32CoreTopology

### Community 183 - "text_render.rs"
Cohesion: 0.17
Nodes (15): apply(), CJK_SC_FAMILY, DEFAULT_TEXT_CONTRAST, DEFAULT_TEXT_RENDERING, DEFAULT_UI_FONT, effective_family(), env_override(), font_index() (+7 more)

### Community 184 - "dashboard.rs"
Cohesion: 0.26
Nodes (6): category_buckets(), DashboardView, health_caption(), health_counts(), health_score(), health_tone()

### Community 185 - "TweakAction"
Cohesion: 0.08
Nodes (24): DynamicDwordFormula, LogicalCoreCount, TotalRamInKb, TotalRamInKbPlusMargin, PowerTargetScope, AcAndDc, AcOnly, DcOnly (+16 more)

### Community 186 - "hashset"
Cohesion: 0.32
Nodes (5): ConflictResolution, RavenEngine, test_raven_pareto_dominance(), test_raven_weighted_conflict_resolution(), TweakCriteria

### Community 187 - "DriverUpdateItem"
Cohesion: 0.21
Nodes (5): DriverProgressCallback, DriverUpdateItem, scan_class_registry(), scan_online_drivers(), scan_online_drivers_with_progress()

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
Cohesion: 0.08
Nodes (26): MatrixQuery, MatrixSortMode, Category, Default, NameAsc, NameDesc, Risk, Status (+18 more)

### Community 264 - "run_parking_action"
Cohesion: 0.23
Nodes (4): ParkingAction, RestoreStock, UnparkAll, run_parking_action()

### Community 266 - "autounattend.rs"
Cohesion: 0.22
Nodes (14): display_reg_value_name(), escape_win32_quoted_arg(), escape_xml(), format_reg_add_cmd(), format_reg_delete_cmd(), generate_autounattend_xml(), map_hive(), sanitize_computer_name() (+6 more)

### Community 268 - "views/latency.rs"
Cohesion: 0.29
Nodes (5): better(), comparison(), jitter_text(), LatencyView, ping_text()

### Community 273 - "restart_explorer_safely"
Cohesion: 0.29
Nodes (4): broadcast_shell_settings_changed(), EnvBlockGuard, HandleCloser, restart_explorer_safely()

### Community 274 - "service_scanner.rs"
Cohesion: 0.31
Nodes (9): check_service_start_type(), dependents(), evaluate_service(), evaluate_service_value(), evaluate_service_value_with_kind(), get_service_start_type(), start_type_name(), test_evaluate_absent_optional_service() (+1 more)

### Community 287 - ".set_status_spec"
Cohesion: 0.08
Nodes (10): PresetKind, Gaming, LaptopBattery, ProAudio, ApplyCompleted, BaselineReset, LatencyBenchmarkCompleted, PerfBenchmarkCompleted (+2 more)

### Community 288 - "app_wintune.rs"
Cohesion: 0.05
Nodes (40): is_list(), PAGES, power_label(), read_data(), SettingLive, TIME_CHOICES, time_label(), WinTuneData (+32 more)

### Community 295 - "UpdateStatus"
Cohesion: 0.22
Nodes (8): UpdateStatus, Available, Checking, Downloading, Failed, Idle, ReadyToRestart, UpToDate

### Community 306 - "contrast.rs"
Cohesion: 0.60
Nodes (4): endpoints_are_fixed_and_curve_is_monotonic(), lut(), MAX_GAMMA, zero_contrast_is_identity_and_more_contrast_is_darker()

### Community 307 - "enum_scm_services_by_type"
Cohesion: 0.39
Nodes (5): enum_scm_services_by_type(), query_scm_service_config(), query_scm_win32_services(), ScHandleGuard, ScmServiceRecord

### Community 313 - "UpdateState"
Cohesion: 0.25
Nodes (8): UpdateState, Checking, Downloading, Failed, Idle, ReadyToRestart, UpdateAvailable, UpToDate

### Community 316 - "DriverUpdateState"
Cohesion: 0.18
Nodes (10): compare_versions(), DriverUpdateState, Downloading, Installed, Installing, ReadyToInstall, UpdateAvailable, UpToDate (+2 more)

### Community 317 - "StartupSource"
Cohesion: 0.25
Nodes (7): StartupSource, RegistryHkcuRun, RegistryHklmRun, ScheduledTaskLogon, StartupFolderAllUsers, StartupFolderCurrentUser, UwpStartupTask

### Community 318 - "BackendTweakStatus"
Cohesion: 0.22
Nodes (9): BackendTweakStatus, Applied, Failed, Pending, Queued, Running, Skipped, TweakShadow (+1 more)

### Community 323 - "ThermalHealth"
Cohesion: 0.33
Nodes (5): ThermalHealth, Cool, Hot, Optimal, Warm

### Community 324 - "HostWrites"
Cohesion: 0.40
Nodes (4): HostWrites, NotAvailable, Reported, RequiresAdmin

## Knowledge Gaps
- **1636 isolated node(s):** `Update`, `Power`, `Privacy`, `Notify`, `Sound` (+1631 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2687 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **171 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `TextKey` connect `Core UI Internationalization & Text Catalog` to `planner.rs`, `Disk Cleaning & Temporary File Purger`, `matrix.rs`, `hardware.rs`, `theme.rs`, `views/latency.rs`, `diff.rs`, `tools/automation.rs`, `clean_apps.rs`, `sync_vec`, `sensors.rs`, `dashboard.rs`, `app.rs`, `shell.rs`, `ColorScheme`, `tweak_explain.rs`, `ui_parity.rs`, `drivers.rs`, `ui_scrollbar_test.rs`, `views/startup.rs`, `gaming.rs`, `Ctx`?**
  _High betweenness centrality (0.207) - this node is a cross-community bridge._
- **Are the 30 inferred relationships involving `AppState` (e.g. with `DnsPage` and `WinTuneState`) actually correct?**
  _`AppState` has 30 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Update`, `Power`, `Privacy` to the rest of the system?**
  _1636 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Core UI Internationalization & Text Catalog` be split into smaller, more focused modules?**
  _Cohesion score 0.00315955766192733 - nodes in this community are weakly interconnected._
- **Why does `AppState` connect `Disk Cleaning & Temporary File Purger` to `spawn_guarded_worker`, `FailAtMutationBackend`, `executor/engine.rs`, `astar.rs`, `in_progress_hud.rs`, `spawn_guarded_worker`, `System Architecture Changelog`, `clean_apps.rs`, `UiThemeStyle`, `cleaner.rs`, `Language`, `WorkerEvent`, `registry_scanner.rs`, `game_prereqs.rs`, `parking.rs`, `FailAtMutationBackend`, `test_wave1_ledger_rollback_and_concurrency_regressions`, `disks.rs`, `ui_render_preview.rs`, `ui_views.rs`, `CoreEvent`, `thermal_modes.rs`, `TaskCache`, `net_latency.rs`, `.setup`, `app.rs`, `backend.rs`, `shell.rs`, `ThermalMode`, `ColorScheme`, `tweak_explain.rs`, `SettingValues`, `InstalledAppxPackage`, `ui_parity.rs`, `HibernationStatus`, `PdhParkingCollector`, `drivers.rs`, `Changelog`, `views/startup.rs`, `GameOverlaySettings`, `gaming.rs`, `Ctx`, `disks.rs`, `ui_layout_collision.rs`, `dijkstra.rs`, `hardware.rs`, `FaultDiagnosticsReport`, `.navigate`, `ColorScheme`, `CoreParkingState`, `diff.rs`, `lazy_loader.rs`, `tools/automation.rs`, `windows_repair.rs`, `dns_sandbox_e2e.rs`, `WinBlast Optimizer — Developer & Architecture Guide`, `sync_vec`, `sensors.rs`, `network_diag.rs`, `dashboard.rs`, `TweakAction`, `hashset`, `DriverUpdateItem`, `planner.rs`, `instant`, `matrix.rs`, `SystemMetrics`, `WindowsInfo`, `run_parking_action`, `autounattend.rs`, `views/latency.rs`, `LiveServiceInfo`, `BiosSystemInfo`, `GameProfile`, `LiveServiceInfo`, `RestorePoint`, `.set_status_spec`, `app_wintune.rs`, `UpdateStatus`, `serialize`, `WindowsOptionalFeature`, `CpuInfo`, `PowerSchemeInfo`?**
  _High betweenness centrality (0.191) - this node is a cross-community bridge._
- **Should `action_button_guarded` be split into smaller, more focused modules?**
  _Cohesion score 0.008298755186721992 - nodes in this community are weakly interconnected._
- **Why does `SystemBackend` connect `FailAtMutationBackend` to `instant`, `parking.rs`, `disks.rs`, `Disk Cleaning & Temporary File Purger`, `WindowsInfo`, `run_parking_action`, `SandboxEnv`, `task_scanner.rs`, `CachedScanBackend<'a>`, `FaultDiagnosticsReport`, `executor/engine.rs`, `LiveServiceInfo`, `BiosSystemInfo`, `CoreParkingState`, `GameProfile`, `in_progress_hud.rs`, `tools/automation.rs`, `AppState`, `load_embedded_rules`, `LiveServiceInfo`, `RestorePoint`, `dns_sandbox_e2e.rs`, `WinBlast Optimizer — Developer & Architecture Guide`, `Win32 Registry Scanner & Mutator`, `app_wintune.rs`, `RealBackend`, `cleaner.rs`, `registry_scanner.rs`, `wintune_catalog.rs`, `network_diag.rs`, `game_prereqs.rs`, `parking.rs`, `Integration Suite: Tweak Sandbox E2E`, `svc_mutator.rs`, `serialize`, `disks.rs`, `TweakAction`, `MetricsSampler`, `DriverUpdateItem`, `task_scanner.rs`, `WindowsOptionalFeature`, `State Ledger & Restore Point Engine`, `CpuInfo`, `FeatureInstallState`, `PowerSchemeInfo`, `thermal_modes.rs`, `deserialize`, `autounattend.rs`, `PowerCapabilities`, `net_latency.rs`, `ps_runner.rs`, `.setup`, `app.rs`, `backend.rs`, `RegStringValue`, `wintune_sandbox_e2e.rs`, `edge_cases_unorthodox.rs`, `FailAtMutationBackend`, `dns_config.rs`, `restore_point.rs`, `SettingValues`, `InstalledAppxPackage`, `Project History & Release Version Ledger`, `HibernationStatus`, `PdhParkingCollector`, `Changelog`, `storage.rs`, `GameOverlaySettings`?**
  _High betweenness centrality (0.085) - this node is a cross-community bridge._