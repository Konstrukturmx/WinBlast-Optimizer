# Graph Report - WinBlast0  (2026-12-01)

## Corpus Check
- 178 files · ~442,133 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 117 file(s) not represented in the graph (top: .slint 78, .toml 15, .ttf 7)
- WARNING: 117 of 337 files seen (35%) have no supported extractor and are missing from this graph entirely. It may look complete while representing only part of the codebase.

## Summary
- 6277 nodes · 13227 edges · 334 communities (180 shown, 154 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 778 edges (avg confidence: 0.77)
- Token cost: 13,424 input · 14,275 output

## Graph Freshness
- Built from commit: `54f41b59`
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
- Language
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
- vm_wintune.rs
- PresetPackage
- CleanTargetKind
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
- Texture
- ColorScheme
- BitSet256
- edge_cases_unorthodox.rs
- FeatureInstallState
- tbw.rs
- RestorePoint
- decode_oem_bytes
- font_coverage.rs
- SettingValues
- InstalledAppxPackage
- Project History & Release Version Ledger
- SettingError
- ui_parity.rs
- SegmentPen
- wintune_scanner.rs
- window_icon.rs
- HibernationStatus
- PdhParkingCollector
- drivers.rs
- Changelog
- empty_recycle_bin
- GameOverlaySettings
- ui_scrollbar_test.rs
- storage.rs
- raster.rs
- tools/game_overlay.rs
- views/startup.rs
- lazy_loader.rs
- GameOverlaySettings
- gaming.rs
- test_status_i18n_all_languages_and_core_specs
- reg_helpers.rs
- images.rs
- MonotonicCubicProgress
- adaptive_tuning.rs
- apply_lever
- SharedString
- SystemMetrics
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
- .setup
- ColorScheme
- hashmap
- diff.rs
- componenthandle
- tools/automation.rs
- test_disks.ps1
- image_source.rs
- apply_lever
- DriverUpdateItem
- winblast_glyphs.rs
- disks.rs
- windows_repair.rs
- LiveScheduledTaskInfo
- src/engine.rs
- WinBlast Optimizer — Developer & Architecture Guide
- .sample
- views/network_diag.rs
- .brush_to_paint
- sync_vec
- sensors.rs
- process.rs
- network_diag.rs
- .navigate
- CleanTargetScan
- BitSet256
- Lever
- text_render.rs
- dashboard.rs
- edge_cases_unorthodox.rs
- WindowsInfo
- VendorKind
- normalize_appx_family_name
- BiosSystemInfo
- instant
- TextureImporter
- ShelfPacker
- views/gpu.rs
- PdhParkingCollector
- refcell
- run_parking_action
- SandboxEnv
- DriverUpdateState
- TaskCache
- views/latency.rs
- GpuPowerLimits
- fuzz_mutation_properties.rs
- ActiveDropdown
- contrast.rs
- .sample
- service_scanner.rs
- NetAction
- AutoTuneProfile
- planner.rs
- BitSetIter
- .set_status_spec
- app_wintune.rs
- NodeCost
- UpdateStatus
- serialize
- GameProfile
- views/automation.rs
- views/gpu.rs
- .sign
- SystemHealthAssessment
- test_error_formatting
- BackendTweakStatus
- sysprep_engine.rs
- PowerCapabilities
- UpdateState
- LiveServiceInfo
- path
- WindowsOptionalFeature
- HostWrites
- HealthSeverity
- MemoryTrimResult

## God Nodes (most connected - your core abstractions)
1. `TextKey` - 658 edges
2. `AppState` - 368 edges
3. `ViewTextKey` - 249 edges
4. `SystemBackend` - 210 edges
5. `SandboxEnv` - 175 edges
6. `WorkerEvent` - 123 edges
7. `StatusMessageSpec` - 108 edges
8. `RealBackend` - 108 edges
9. `SlowScanBackend` - 85 edges
10. `Language` - 81 edges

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
- 2-file cycle: `src/core/backend.rs -> src/hardware/parking.rs -> src/core/backend.rs`
- 2-file cycle: `src/ui_slint/palette.rs -> src/ui_slint/shell.rs -> src/ui_slint/palette.rs`
- 2-file cycle: `vendor/i-slint-renderer-femtovg/itemrenderer.rs -> vendor/i-slint-renderer-femtovg/lib.rs -> vendor/i-slint-renderer-femtovg/itemrenderer.rs`
- 2-file cycle: `vendor/i-slint-renderer-femtovg/images.rs -> vendor/i-slint-renderer-femtovg/itemrenderer.rs -> vendor/i-slint-renderer-femtovg/images.rs`
- 2-file cycle: `vendor/i-slint-renderer-femtovg/lib.rs -> vendor/i-slint-renderer-femtovg/wgpu.rs -> vendor/i-slint-renderer-femtovg/lib.rs`
- 2-file cycle: `src/backup/restore_point.rs -> src/core/backend.rs -> src/backup/restore_point.rs`
- 3-file cycle: `vendor/i-slint-renderer-femtovg/images.rs -> vendor/i-slint-renderer-femtovg/itemrenderer.rs -> vendor/i-slint-renderer-femtovg/lib.rs -> vendor/i-slint-renderer-femtovg/images.rs`

## Communities (334 total, 154 thin omitted)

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
Nodes (7): AppState, StartupStatusFilter, ActiveOnly, All, InactiveOnly, AutoTuneCompleted, MemoryTrimmed

### Community 8 - "Integration Suite: Tweak Sandbox E2E"
Cohesion: 0.05
Nodes (3): FailAtMutationBackend, SlowScanBackend, test_epoch_and_stale_scan_fencing_preserves_instant_mutation()

### Community 10 - "Scandetailkind Appxinstalled Appxinstalledps"
Cohesion: 0.08
Nodes (46): escape_pipe(), format_pipe_reg_target(), parse_pipe_reg_target(), test_pipe_escape_handles_default_and_backslashes(), unescape_pipe(), apply_action_slice_with(), apply_registry_value(), apply_tweaks_by_id() (+38 more)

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
Cohesion: 0.07
Nodes (27): create_and_activate_performance_plan(), fallback_scheme_name(), format_guid(), get_active_power_scheme(), is_on_ac_power(), list_power_schemes(), LocalGuidPtr, map_win32_err() (+19 more)

### Community 16 - "in_progress_hud.rs"
Cohesion: 0.07
Nodes (39): load_embedded_rules(), apply_tweak_with(), test_apply_tweak_fallback_execution(), test_unorthodox_concurrent_worker_event_stress(), a1_write_ahead_rows_are_committed(), a2_foreign_prior_types_round_trip_byte_exact(), a2_rollback_removes_created_keys(), a4_reset_to_default_leaves_absent_values_absent() (+31 more)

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
Nodes (10): AppState, satisfies(), WinTuneOutcome, Bulk, Crashed, Set, Undone, SettingValue (+2 more)

### Community 21 - "spawn_guarded_worker"
Cohesion: 0.08
Nodes (8): spawn_guarded_worker(), Waker, WorkerDropGuard, FaultActionDone, NetworkActionDone, OneDriveEdgeResult, ScheduledTaskRunResult, record_then_change()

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
Cohesion: 0.09
Nodes (13): style_previews_follow_mode_and_scheme(), SurfaceSpec, ThemeMode, Dark, Light, ThemePalette, UiThemeStyle, .ALL (+5 more)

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
Cohesion: 0.08
Nodes (24): BinaryReader, DIGEST_LEN, FORMAT_REVISION_V1, HEADER_LEN, MAX_AUTHOR_LEN, MAX_DESCRIPTION_LEN, MAX_OVERRIDE_COUNT, MAX_PACKAGE_BYTES (+16 more)

### Community 33 - "cleaner.rs"
Cohesion: 0.12
Nodes (12): delete_dir_contents(), dir_meta_if_real(), ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION, ERROR_USER_MAPPED_FILE, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_REPARSE_POINT, is_reparse_point() (+4 more)

### Community 34 - "Language"
Cohesion: 0.12
Nodes (27): Language, .ALL, Chinese, English, French, German, Japanese, Russian (+19 more)

### Community 35 - "WorkerEvent"
Cohesion: 0.04
Nodes (47): Failed, WorkerEvent, AppxAndFeaturesLoaded, AppxBatchRemoved, AppxScanFailed, CleanExecuted, CleanScanFailed, CleanTargetsScanned (+39 more)

### Community 36 - "registry_scanner.rs"
Cohesion: 0.13
Nodes (33): RiskValuation, TweakDefinition, ActionEval, Evaluated, FeatureAuthRequired, SkippedPower, evaluate_single_action(), evaluate_tweak() (+25 more)

### Community 37 - "wintune_catalog.rs"
Cohesion: 0.06
Nodes (57): BuildRange, EMBEDDED, find(), LEDGER_PREFIX, ledger_title(), OpFlags, PolicyRef, PowerRef (+49 more)

### Community 39 - "game_prereqs.rs"
Cohesion: 0.11
Nodes (28): catalog_undetected(), detect_directx_legacy(), detect_dotnet_desktop_8(), detect_dotnet_desktop_9(), detect_dotnet_framework_481(), detect_openal(), detect_vcredist_2015_2022_x64(), detect_vcredist_2015_2022_x86() (+20 more)

### Community 40 - "parking.rs"
Cohesion: 0.10
Nodes (21): test_gpu_vendor_compatibility(), detect_dxgi_vram_table(), detect_gpus(), detect_vendor(), DetectedGpu, DevInfoGuard, DISPLAY_CLASS_PREFIX, GpuVendor (+13 more)

### Community 41 - "risk.rs"
Cohesion: 0.04
Nodes (44): DynamicDwordFormula, LogicalCoreCount, TotalRamInKb, TotalRamInKbPlusMargin, EMBEDDED_CATALOG_AI_PRIVACY_EXT, EMBEDDED_CATALOG_APPX, EMBEDDED_CATALOG_GAMING_LATENCY_ULTRA, EMBEDDED_CATALOG_HARDWARE (+36 more)

### Community 42 - "ps_runner.rs"
Cohesion: 0.09
Nodes (12): CPU_SAMPLE_MIN_INTERVAL, GetPerformanceInfo(), NtQueryTimerResolution(), PerformanceInformation, query_nt_timer_resolution(), query_system_perf_info(), query_system_process_and_thread_counts(), query_system_thread_count() (+4 more)

### Community 43 - "FailAtMutationBackend"
Cohesion: 0.09
Nodes (9): is_reversible_action(), LedgerEntry, LedgerEntryView, LedgerEntryView<'a>, StateLedger, .SCHEMA_VERSION, SystemBaseline, test_ledger_crud() (+1 more)

### Community 45 - "features_apps.rs"
Cohesion: 0.14
Nodes (19): AI_BLOAT_PREFIXES, check_onedrive_kfm_active(), CURATED_WINGET_APPS, DISM_LOCK, extract_winget_error_detail(), find_onedrive_setup_exe(), is_progress_noise_char(), PROTECTED_CORE_PREFIXES (+11 more)

### Community 46 - "svc_mutator.rs"
Cohesion: 0.11
Nodes (17): WinBlastError, AppX, Backup, Database, DatabaseConversion, ElevationRequired, Hardware, Io (+9 more)

### Community 47 - "WGPUBackend"
Cohesion: 0.06
Nodes (16): BeginRendering, Acquired, Skipped, GraphicsBackend, .NAME, WindowSurface, composite_alpha_mode(), FemtoVGRenderer<WGPUBackend> (+8 more)

### Community 49 - "vm_wintune.rs"
Cohesion: 0.18
Nodes (17): catalog(), guard(), key_dump(), op_key(), powercfg_value(), reg_query(), run(), temp_ledger() (+9 more)

### Community 50 - "PresetPackage"
Cohesion: 0.17
Nodes (18): OverrideKey, ParamValue, Bool, Bytes, I64, Str, U64, PresetGuards (+10 more)

### Community 51 - "CleanTargetKind"
Cohesion: 0.13
Nodes (14): CleanExecutionReport, CleanTargetKind, .ALL, DeliveryOptimizationCache, Prefetch, RecycleBin, ThumbnailCache, UserTemp (+6 more)

### Community 52 - "ui_render_preview.rs"
Cohesion: 0.11
Nodes (9): apply(), to_slint(), H, Headless, render_all_views(), render_preview_frames(), render_wintune_page(), settle_and_save() (+1 more)

### Community 53 - "GLItemRenderer<'a, R>"
Cohesion: 0.05
Nodes (9): append_rect_with_radius_to_path(), GLItemRenderer<'a, R>, is_drawn_by_wrapping_opacity(), passes_to_wrapped_backdrop_blur(), rect_to_path(), rect_with_radius_to_path(), PhysicalBorderRadius, PhysicalPoint (+1 more)

### Community 55 - "ui_views.rs"
Cohesion: 0.10
Nodes (61): about_shows_real_version_and_style_studio_switches_style(), automation_profiles_autotune_trim_health_and_maintenance(), backup_ledger_undo_reverts_an_applied_tweak(), backup_restore_point_profile_and_unattend_roundtrip_in_sandbox(), clean_apps_appx_filter_protected_core_and_selection(), clean_apps_disk_cleaner_scan_toggle_and_clean_in_sandbox(), clean_apps_sub_tabs_drive_state(), clean_apps_winget_catalog_filter_and_selection() (+53 more)

### Community 56 - "LazyPayload"
Cohesion: 0.10
Nodes (11): background_panic_is_contained_and_clears_in_flight_flag(), background_probe_delivers_payload_without_blocking(), extract_panic_message(), InFlightGuard, LazyLoader, LazyPayload, Bios, Disks (+3 more)

### Community 57 - "CoreEvent"
Cohesion: 0.09
Nodes (23): CoreEvent, AutoTuneCompleted, BiosInfoLoaded, CleanerCleanCompleted, CleanerScanCompleted, DiskReportLoaded, DriverScanCompleted, HealthScoreUpdated (+15 more)

### Community 58 - "State Ledger & Restore Point Engine"
Cohesion: 0.16
Nodes (9): appx_package_matches_family(), AppxCache, check_package_removed(), check_package_removed_ps(), split_appx_name_and_publisher(), test_appx_cache_loaded_empty_no_fallback(), test_appx_publisher_suffix_matching(), test_evaluate_package_with_kind_all_cache_branches() (+1 more)

### Community 59 - "task_scanner.rs"
Cohesion: 0.08
Nodes (22): SandboxOp, AppxRemove, BlockHosts, CleanExecuted, CreateRestorePoint, ExplorerRestarted, FeatureSet, GpuMsi (+14 more)

### Community 61 - "driver_update.rs"
Cohesion: 0.15
Nodes (21): backup_root(), cim_and_store_json_parse(), compare_versions(), enumerate_pnputil_devices(), enumerate_pnputil_driver_store(), evaluate_version_from_store(), json_items(), json_str() (+13 more)

### Community 62 - "real_windows_env.rs"
Cohesion: 0.10
Nodes (5): FILE_ATTRIBUTE_REPARSE_POINT, HkcuTestEnvGuard, TempTestEnvGuard, test_ntfs_junction_and_readonly_cleanup_sandbox(), test_real_backend_readonly_live_host_audit()

### Community 63 - "WinBlast Optimizer"
Cohesion: 0.10
Nodes (20): 1. 🦀 Pure-Rust Rune Engine & Zero-Lag GUI, 2. 🛡️ Dual-Layer Transactional Rollback & Safety, 3. ⏱️ NT Kernel Telemetry & Microsecond Latency Suite, 4. 🧠 Intelligent Hardware & CPU Core Parking Engine, Advanced Optimization Matrix (168 Curated Tweaks), Build Commands, Building & Verification, Comprehensive Quality Assurance & Test Matrix (+12 more)

### Community 64 - "FilterStrictSelection"
Cohesion: 0.13
Nodes (8): MAX_TWEAKS, ConfirmationRequirement, Confirmed, NotRequired, Required, FilterableEntry, FilterStrictSelection, SelectionMetrics

### Community 65 - "FeatureInstallState"
Cohesion: 0.15
Nodes (17): FeatureInstallState, Disabled, DisablePending, Enabled, EnablePending, Removed, OptionalFeatureKind, Capability (+9 more)

### Community 66 - "SandboxEnv"
Cohesion: 0.11
Nodes (3): optional_feature_matches(), SandboxState, validate_registry_mutation_path()

### Community 67 - "thermal_modes.rs"
Cohesion: 0.08
Nodes (21): ACTION_KIND, ASUS_THROTTLE_POLICY, decide_respects_ceiling_and_heat(), GetOverlayFn, GPU_PL_STATUS, OVERLAY_BALANCED, OVERLAY_BEST_EFFICIENCY, OVERLAY_BEST_PERF (+13 more)

### Community 68 - "wintune_scanner.rs"
Cohesion: 0.11
Nodes (22): is_edition_allowed(), matches_edition(), not_applicable(), NotApplicable, Build, Edition, Gpu, Missing (+14 more)

### Community 69 - "autounattend.rs"
Cohesion: 0.21
Nodes (16): display_reg_value_name(), normalize_reg_value_name(), test_risk_valuation(), escape_win32_quoted_arg(), escape_xml(), format_reg_add_cmd(), format_reg_delete_cmd(), generate_autounattend_xml() (+8 more)

### Community 70 - "TaskCache"
Cohesion: 0.12
Nodes (14): DriverCategory, Audio, Biometric, Bluetooth, Camera, Chipset, Display, Input (+6 more)

### Community 71 - "i-slint-renderer-femtovg/lib.rs"
Cohesion: 0.06
Nodes (7): FemtoVGOpenGLRenderer, FemtoVGOpenGLRendererExt, FemtoVGRenderer<B>, FemtoVGRenderer<opengl::OpenGLBackend>, FemtoVGRendererExt, PhysicalSize, select_render_target()

### Community 72 - "net_latency.rs"
Cohesion: 0.20
Nodes (10): DpcJitterResult, LatencyBenchmarkSnapshot, measure_dpc_jitter(), PING_TARGETS, PingTarget, probe_network_target(), run_full_latency_benchmark(), TargetPingResult (+2 more)

### Community 73 - "reg_mutator.rs"
Cohesion: 0.16
Nodes (24): is_known_numeric_reg_sz(), test_known_numeric_reg_sz(), delete_key_if_empty(), delete_tree(), delete_value(), delete_value_for_vendor(), delete_value_literal(), REG_DELETE_RIGHT (+16 more)

### Community 74 - "tools/startup.rs"
Cohesion: 0.08
Nodes (33): set_scheduled_task_enabled(), CRITICAL_CORE_SERVICES, encode_startup_approved_bytes(), enum_scm_services_by_type(), expand_system_root_vars(), expand_system_root_vars_handles_multibyte_paths(), is_microsoft_run_command(), is_microsoft_service_binary() (+25 more)

### Community 75 - "ps_runner.rs"
Cohesion: 0.12
Nodes (16): block_telemetry_hosts(), block_telemetry_hosts_in_content(), find_exact_marker_line(), HOSTS_BLOCK_FOOTER, HOSTS_BLOCK_HEADER, hosts_file_path(), hosts_not_yet_blocked(), hosts_not_yet_blocked_lists_only_new_hosts() (+8 more)

### Community 77 - "OpenGLBackend"
Cohesion: 0.06
Nodes (11): FemtoVGRenderer<OpenGLBackend>, GLWindowSurface, Screen, Snapshot, OpenGLBackend, .NAME, OpenGLInterface, SnapshotTargetGuard (+3 more)

### Community 78 - ".setup"
Cohesion: 0.13
Nodes (15): SilentCommand, cached_disk_report(), ComponentThermal, NVIDIA_SMI_STATUS, probe_acpi_wmi_and_perf(), probe_gpu_thermals(), read_cpu_temp(), SystemThermalSnapshot (+7 more)

### Community 79 - "app.rs"
Cohesion: 0.04
Nodes (53): AppMode, Advanced, Easy, BeforeAfterImpact, CleanSortMode, NameAsc, SizeAsc, SizeDesc (+45 more)

### Community 80 - "backend.rs"
Cohesion: 0.09
Nodes (10): CachedScanBackend, MetricsSampler, SandboxMetricsSampler, SandboxTempDir, SystemMonitor, temp_ledger(), test_parking_action_fails_closed_when_unreadable(), test_parking_undo_is_pinned_to_original_plan() (+2 more)

### Community 81 - "core/theme.rs"
Cohesion: 0.06
Nodes (50): ACCENT, ACCENT_HOVER, ACCENT_PRESS, accent_stays_distinct_from_danger_and_success(), BADGE_ALPHA, BG_CARD, BG_CARD_HOVER, BG_PRIMARY (+42 more)

### Community 83 - "shell.rs"
Cohesion: 0.09
Nodes (23): ACTIONS, clean_label(), empty_query_lists_actions_first_without_tweak_row(), every_view_is_listed_once_and_resolves(), item(), MAX_RESULTS, query_matches_are_ranked_and_end_with_tweak_search(), rank() (+15 more)

### Community 84 - "ThermalMode"
Cohesion: 0.10
Nodes (16): AutoGovernor, .CONFIRMATIONS, .MIN_DWELL_S, AutoInput, Load, Temperature, decide(), heat_tweak_order() (+8 more)

### Community 86 - "diff_sync.rs"
Cohesion: 0.15
Nodes (7): MAX_TELEMETRY_CHANNELS, PreInternedStrings, TelemetryChannelSpec, TelemetryDiffSync, TelemetryShadow, TweakDiffSync, TweakStaticDescriptor

### Community 87 - "Runtime"
Cohesion: 0.22
Nodes (13): backup_driver(), download_and_install_driver_with_progress(), DriverError, BackupFailed, DownloadFailed, InstallFailed, Other, ScanFailed (+5 more)

### Community 88 - "wintune_sandbox_e2e.rs"
Cohesion: 0.08
Nodes (74): parse_catalog(), undo_tweak_with(), apply_setting(), blocked_error(), undo_setting(), scan_setting(), a_failure_halfway_restores_everything(), a_pause_chosen_in_windows_or_expired_is_not_taken_for_ours() (+66 more)

### Community 89 - "Texture"
Cohesion: 0.09
Nodes (16): Texture, TextureCache, blur_and_colorize(), CanvasRc, FemtovgBoxShadowCache, GLItemRenderer, ItemGraphicsCache, ItemGraphicsCacheEntry (+8 more)

### Community 90 - "ColorScheme"
Cohesion: 0.12
Nodes (11): MAX_ZOOM, MIN_ZOOM, out_of_range_values_are_clamped(), partial_json_keeps_other_defaults(), ColorScheme, .ALL, CrimsonSunset, CyberIndigo (+3 more)

### Community 91 - "BitSet256"
Cohesion: 0.24
Nodes (6): BitSet256, find_min_weight_cycle_edge(), kahn_schedule(), resolve_cycles(), SccResult, tarjan_scc()

### Community 92 - "edge_cases_unorthodox.rs"
Cohesion: 0.19
Nodes (13): apply_legacy_f8_boot_menu(), BitLockerProtectionState, Indeterminate, ProtectedOn, ProtectionOff, BootMenuPolicyResult, AppliedLegacy, RestoredStandard (+5 more)

### Community 93 - "FeatureInstallState"
Cohesion: 0.23
Nodes (6): classify_efficiency_records(), CpuInfo, query_win32_core_topology(), test_classify_efficiency_records_hybrid_and_non_ht_and_uniform(), test_cpu_detect_host_safe(), Win32CoreTopology

### Community 94 - "tbw.rs"
Cohesion: 0.12
Nodes (23): controller_variants_without_phison_firmware_are_not_guessed(), crucial_bx100_bx200_are_not_matched(), F1, F6, is_phison_firmware(), is_virtual_disk_model(), known_families_resolve(), lookup_sata_write_counter() (+15 more)

### Community 96 - "decode_oem_bytes"
Cohesion: 0.22
Nodes (10): create_restore_point(), ensure_preflight_restore_point(), ensure_preflight_restore_point_with(), is_recent_restore_point_present_with(), list_restore_points(), parse_restore_point_time(), test_ensure_preflight_restore_point_sandbox(), test_parse_restore_point_time_formats() (+2 more)

### Community 97 - "font_coverage.rs"
Cohesion: 0.25
Nodes (10): files(), font(), inter_covers_all_non_cjk_ui_letters(), missing(), mono_covers_ascii_and_turkish(), root(), TURKISH, ui_letters() (+2 more)

### Community 98 - "SettingValues"
Cohesion: 0.17
Nodes (16): export_profile(), export_profile_with_settings(), import_profile(), import_profile_with_settings(), test_profile_export_import(), TweakProfile, SettingValues, split_known() (+8 more)

### Community 99 - "InstalledAppxPackage"
Cohesion: 0.18
Nodes (7): AppxSafetyTier, AiBloat, Caution, ProtectedCore, SafeBloat, InstalledAppxPackage, list_installed_appx_from_cache()

### Community 100 - "Project History & Release Version Ledger"
Cohesion: 0.27
Nodes (11): apply_chassis_governor(), ChassisProfile, evaluate_chassis_profile(), FormFactor, Desktop, Laptop, Unknown, probe_system_form_factor() (+3 more)

### Community 101 - "SettingError"
Cohesion: 0.12
Nodes (16): SettingError, AboveOther, BelowOther, ChangedLater, ForeignType, ManagedByPolicy, NotAllowed, NotAvailable (+8 more)

### Community 102 - "ui_parity.rs"
Cohesion: 0.20
Nodes (14): changelog_toggle_and_rollback_id_validation(), diff_modal_shows_inspected_tweak_and_closes(), easy_advanced_and_engine_mode_switches(), every_slint_translation_key_exists_in_the_catalogs(), every_theme_combination_reaches_slint(), harness(), hud_follows_background_work_and_can_be_dismissed(), language_switch_relocalizes_live_without_restart() (+6 more)

### Community 104 - "wintune_scanner.rs"
Cohesion: 0.09
Nodes (36): decode_hex(), decode_hex_rejects_non_ascii_without_panicking(), encode_hex(), is_list_of(), list_items(), list_items_are_edited_without_touching_the_rest(), merge_composite_pair(), merge_list_item() (+28 more)

### Community 106 - "HibernationStatus"
Cohesion: 0.17
Nodes (5): RollbackRefreshData, HibernationStatus, PowerSchemeInfo, query_hibernation_and_standby(), set_hibernation_enabled()

### Community 108 - "drivers.rs"
Cohesion: 0.27
Nodes (3): category_from_id(), DriversView, FILTER_CATEGORIES

### Community 109 - "Changelog"
Cohesion: 0.12
Nodes (16): Added, Changed, Changelog, Fixed, Fixed & Improved, Highlights, v0.1.0] - 2026-10-28, v0.2.0] - 2026-11-03 (+8 more)

### Community 110 - "empty_recycle_bin"
Cohesion: 0.50
Nodes (4): ComStaGuard, empty_recycle_bin(), init_com_sta(), query_recycle_bin()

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
Cohesion: 0.31
Nodes (8): test_windows_info_detect_host(), format_sc_output(), output_has_sc_code(), sc_start_mode(), set_service_start_type(), start_service(), stop_service(), validate_service_name()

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

### Community 121 - "test_status_i18n_all_languages_and_core_specs"
Cohesion: 0.25
Nodes (8): BatchCompleted, HagsUpdated, LanguageChanged, MpoUpdated, ScanCompleted, ScanFailed, test_status_i18n_all_languages_and_core_specs(), test_turkish_language_changed_status_message()

### Community 122 - "reg_helpers.rs"
Cohesion: 0.22
Nodes (7): PresetCategory, Custom, Gaming, Latency, PowerEfficiency, Privacy, Workstation

### Community 123 - "images.rs"
Cohesion: 0.12
Nodes (5): base_image_flags(), image_buffer_to_image_source(), Texture<R>, TextureCache<R>, TextureCacheKey

### Community 124 - "MonotonicCubicProgress"
Cohesion: 0.25
Nodes (4): BatchDescriptor, HudFrame, MAX_BATCHES, MonotonicCubicProgress

### Community 126 - "apply_lever"
Cohesion: 0.32
Nodes (8): apply_lever(), class1_variants_recorded_when_present(), failed_write_is_reported_and_not_recorded(), overlay_skipped_off_balanced_and_vendor_unsupported_is_honest(), overlay_target(), power_target(), power_targets_monotonic_in_heat(), sbx_ledger()

### Community 127 - "SharedString"
Cohesion: 0.16
Nodes (8): Ctx, apply_language(), install(), is_known_key(), lookup(), Views, nav_keys(), nav_labels_exist_and_start_with_a_letter()

### Community 130 - "elevation.rs"
Cohesion: 0.19
Nodes (5): check_elevation(), is_elevated(), is_session_user(), OwnedHandle, token_user_sid()

### Community 131 - "parking.rs"
Cohesion: 0.08
Nodes (24): is_unsupported_power_guid_error(), Result, apply_parking_snapshot(), BALANCED_SCHEME, capture_parking_snapshot(), capture_parking_snapshot_with(), compute_is_fully_unparked(), CoreParkingState (+16 more)

### Community 132 - "disks.rs"
Cohesion: 0.07
Nodes (34): ata_fixture_goodram_cx400_g2_unknown_unit_is_not_available(), ata_receive_drive_data(), DiskPerformanceSnapshot, DiskSubsystemReport, DriveSmartData, extract_null_terminated_str(), HandleGuard, hex_fixture() (+26 more)

### Community 133 - "ui_layout_collision.rs"
Cohesion: 0.20
Nodes (15): check_view(), Harness, harness(), HEIGHT, is_text(), key(), no_text_collisions_or_overflow_at_any_width(), overlap_y() (+7 more)

### Community 134 - "RenderMode"
Cohesion: 0.11
Nodes (19): config(), CONTRAST, DEFAULT_CONTRAST, GENERATION, generation(), MODE, RenderMode, .ALL (+11 more)

### Community 135 - "BackendTweakValue"
Cohesion: 0.17
Nodes (10): StackFmt, BackendTweakValue, Bool, Int, Megabytes, MillisTenths, None, PercentTenths (+2 more)

### Community 136 - "dijkstra.rs"
Cohesion: 0.27
Nodes (8): DijkstraScheduler, ExecutionOrder, ExecutionStep, test_dijkstra_cycle_resolution(), test_dijkstra_dependency_order(), test_dijkstra_empty_schedule(), test_dijkstra_reboot_cost_prioritizes_instant_tweaks(), MAX_NODES

### Community 137 - "task_scanner.rs"
Cohesion: 0.30
Nodes (10): canonical_task_path(), ComGuard, get_task_enabled(), is_disabled_status(), parse_csv_line(), query_single_task_detailed(), query_task_via_com(), query_task_via_schtasks() (+2 more)

### Community 138 - "hardware.rs"
Cohesion: 0.23
Nodes (4): cpu_title(), HardwareView, kv(), power_plan_name()

### Community 139 - "FaultDiagnosticsReport"
Cohesion: 0.12
Nodes (11): FaultAction, ClearCbsRebootFlags, ClearMinidumps, ClearPendingRenames, RestartSystem, FaultDiagnosticsReport, MinidumpEntry, parse_multi_sz_lossless() (+3 more)

### Community 141 - ".setup"
Cohesion: 0.14
Nodes (9): panic_payload_to_string(), CpuDetected, LatencyUpdated, MetricsSnapshot, MonitorStopped, RestorePointsLoaded, StatusUpdate, TelemetryAuditCompleted (+1 more)

### Community 143 - "ColorScheme"
Cohesion: 0.18
Nodes (5): roundtrip_via_env_override(), UserSettings, apply_settings(), SlintBridge, write_bmp()

### Community 144 - "hashmap"
Cohesion: 0.32
Nodes (5): ConflictResolution, RavenEngine, test_raven_pareto_dominance(), test_raven_weighted_conflict_resolution(), TweakCriteria

### Community 145 - "diff.rs"
Cohesion: 0.28
Nodes (13): diff_pair_card(), diff_single_card(), diff_view(), DiffRow, directed_pair(), header_with_dir(), rows_for(), Tone (+5 more)

### Community 146 - "componenthandle"
Cohesion: 0.11
Nodes (7): open_url_unelevated(), AboutView, REPO_NAME, REPO_URL, DiagnosticsView, ISSUES_URL, open_external()

### Community 147 - "tools/automation.rs"
Cohesion: 0.16
Nodes (10): install_maintenance_task(), is_maintenance_task_installed(), MaintenanceTaskKind, DailyMemoryPurge, TelemetryGuard, WeeklyTempCleaner, MaintenanceTaskStatus, query_all_maintenance_tasks() (+2 more)

### Community 148 - "test_disks.ps1"
Cohesion: 0.33
Nodes (4): GpuVendor, Amd, Intel, Nvidia

### Community 149 - "image_source.rs"
Cohesion: 0.10
Nodes (10): image_tracks_source(), init_offscreen_platform(), OffscreenPlatform, OffscreenWindow, poll_once(), solid_image(), femtovg::renderer::WGPURenderOutput, WGPURenderSource (+2 more)

### Community 150 - "apply_lever"
Cohesion: 0.14
Nodes (23): apply_levers(), automatic_cycling_never_grows_the_ledger(), change_lever(), lever_of(), LeverValue, GpuWatts, Overlay, Power (+15 more)

### Community 151 - "DriverUpdateItem"
Cohesion: 0.18
Nodes (8): create_sandbox_test_item(), download_and_install_driver(), DriverUpdateItem, scan_online_drivers(), scan_online_drivers_with_progress(), test_create_sandbox_item_metadata(), test_driver_sandbox_lifecycle(), test_driver_sandbox_lifecycle_execution()

### Community 152 - "winblast_glyphs.rs"
Cohesion: 0.11
Nodes (5): GlyphKey, Atlas, ATLAS_SIZE, Slot, try_draw()

### Community 153 - "disks.rs"
Cohesion: 0.06
Nodes (21): detect_platform_security_info(), DriveMediaKind, Hdd, Nvme, Removable, Ssd, Unknown, HandleGuard (+13 more)

### Community 154 - "windows_repair.rs"
Cohesion: 0.25
Nodes (7): decode_tool_output(), last_lines(), progress_lines_are_dropped(), RepairTask, run_tool(), summary(), utf16_output_is_decoded()

### Community 156 - "src/engine.rs"
Cohesion: 0.10
Nodes (23): chinese_font_and_grafted_symbols_rasterize(), contrast_darkens_thin_strokes(), coords_key(), crisp_mode_puts_vertical_stems_on_full_pixels(), darkest_row(), draw(), every_bundled_font_draws_turkish_text_in_every_mode(), flat_bottomed_letters_sit_on_the_baseline_row() (+15 more)

### Community 157 - "WinBlast Optimizer — Developer & Architecture Guide"
Cohesion: 0.18
Nodes (11): Adding a New Declarative Tweak, Checklist for Adding Tweaks:, Coding & Safety Guidelines, WinBlast Optimizer — Developer & Architecture Guide, Key Subsystems:, Running Tests:, System Architecture, Testing with `SystemBackend` & `SandboxEnv` (+3 more)

### Community 158 - ".sample"
Cohesion: 0.33
Nodes (7): compute_nt_cpu_deltas(), compute_nt_cpu_deltas_into(), NtCpuSampler, NtQuerySystemInformation(), query_nt_processor_performance(), query_nt_processor_performance_into(), SystemProcessorPerformanceInformation

### Community 159 - "views/network_diag.rs"
Cohesion: 0.33
Nodes (6): WorkerDropGuard<P>, acquire_single_instance(), detect_screen_workarea(), main(), run_slint(), show_already_running()

### Community 160 - ".brush_to_paint"
Cohesion: 0.14
Nodes (6): GlyphBrush, Fill, Stroke, to_femtovg_color(), to_femtovg_stops(), PhysicalLength

### Community 161 - "sync_vec"
Cohesion: 0.22
Nodes (4): new_model(), sync_vec(), sync_vec_grows_shrinks_and_updates(), BackupView

### Community 163 - "sensors.rs"
Cohesion: 0.11
Nodes (16): accented_languages_are_not_transliterated(), DATA, every_catalog_tweak_has_explanation_and_impact(), every_ledger_action_id_has_explanation(), Explain, get(), Impact, impact() (+8 more)

### Community 165 - "process.rs"
Cohesion: 0.14
Nodes (14): default_timeout(), hand_to_explorer(), hung_command_is_stopped_after_its_timeout(), kill_process_tree(), known_folder(), known_program_data_dir(), output_is_captured(), paths_and_unknown_names_are_unchanged() (+6 more)

### Community 166 - "network_diag.rs"
Cohesion: 0.15
Nodes (7): DEFAULT_ROUTE_ADAPTER, DNS_CATALOG, DnsProbeResult, NetworkDiagnostics, query_local_ip(), read_tcp_overrides(), run_dns_script()

### Community 168 - ".navigate"
Cohesion: 0.10
Nodes (6): BiosInfoLoaded, DiskReportLoaded, DriverScanCompleted, GameTelemetryProbed, PrereqsScanned, ThermalSnapshot

### Community 171 - "BitSet256"
Cohesion: 0.08
Nodes (6): BitSet256, .EMPTY, BitSetIter, CellBitSet256, contains_ascii_icase(), WORDS

### Community 182 - "Lever"
Cohesion: 0.14
Nodes (11): Lever, .ALL, Boost, CoolingPolicy, Epp, GpuPower, MaxState, Parking (+3 more)

### Community 183 - "text_render.rs"
Cohesion: 0.18
Nodes (15): apply(), CJK_SC_FAMILY, DEFAULT_TEXT_CONTRAST, DEFAULT_TEXT_RENDERING, DEFAULT_UI_FONT, effective_family(), env_override(), font_index() (+7 more)

### Community 184 - "dashboard.rs"
Cohesion: 0.29
Nodes (6): category_buckets(), DashboardView, health_caption(), health_counts(), health_score(), health_tone()

### Community 185 - "edge_cases_unorthodox.rs"
Cohesion: 0.08
Nodes (4): EngineMode, Instant, Normal, test_unorthodox_micro_and_ultrawide_viewports()

### Community 187 - "VendorKind"
Cohesion: 0.22
Nodes (10): powershell(), read_asus(), read_lenovo(), real_set_vendor_fan_mode(), real_vendor_fan_control(), vendor_target(), VendorFan, VendorKind (+2 more)

### Community 188 - "normalize_appx_family_name"
Cohesion: 0.29
Nodes (10): classify_appx_package(), extract_appx_short_name(), is_appx_arch(), is_appx_version(), is_crockford_pub_id(), is_microsoft_appx_publisher(), list_installed_appx_from_cache_with_provisioned(), normalize_appx_family_name() (+2 more)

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
Cohesion: 0.08
Nodes (24): MatrixQuery, MatrixSortMode, Category, Default, NameAsc, NameDesc, Risk, Status (+16 more)

### Community 262 - "PdhParkingCollector"
Cohesion: 0.29
Nodes (3): parse_pdh_processor_instance(), PdhParkingCollector, test_nt_cpu_delta_handles_idledisable_and_multigroup()

### Community 264 - "run_parking_action"
Cohesion: 0.23
Nodes (4): ParkingAction, RestoreStock, UnparkAll, run_parking_action()

### Community 266 - "DriverUpdateState"
Cohesion: 0.29
Nodes (7): DriverUpdateState, Downloading, Installed, Installing, ReadyToInstall, UpdateAvailable, UpToDate

### Community 267 - "TaskCache"
Cohesion: 0.18
Nodes (7): normalize_task_path(), parse_task_state_lines(), task_leaf_name(), task_state_lines_are_language_independent(), TaskCache, test_evaluate_task_with_kind_all_cache_and_error_branches(), test_task_cache_loaded_does_not_cross_match_prefixes()

### Community 268 - "views/latency.rs"
Cohesion: 0.29
Nodes (5): better(), comparison(), jitter_text(), LatencyView, ping_text()

### Community 269 - "GpuPowerLimits"
Cohesion: 0.25
Nodes (8): gpu_target_watts(), gpu_targets_clamped(), GpuPowerLimits, nvidia_smi(), parse_gpu_power_limits(), real_gpu_power_limits(), real_gpu_power_limits_uncached(), real_set_gpu_power_limit()

### Community 270 - "fuzz_mutation_properties.rs"
Cohesion: 0.13
Nodes (8): OsRequirement, Reversibility, Instant, RequiresLogoff, RequiresPackageReinstall, RequiresReboot, MUTATION_LOCK, test_compound_mutation_atomic_rollback_on_partial_failure()

### Community 271 - "ActiveDropdown"
Cohesion: 0.33
Nodes (6): ActiveDropdown, ColorScheme, Language, None, ThemeMode, ThemeStyle

### Community 272 - "contrast.rs"
Cohesion: 0.60
Nodes (4): endpoints_are_fixed_and_curve_is_monotonic(), lut(), MAX_GAMMA, zero_contrast_is_identity_and_more_contrast_is_darker()

### Community 273 - ".sample"
Cohesion: 0.31
Nodes (6): active_logical_core_count(), query_processor_group_bases(), sample_live_cpu_and_parking(), SystemMonitor, test_monitor_cold_main_thread_never_sleeps_or_spikes(), test_monitor_sample()

### Community 274 - "service_scanner.rs"
Cohesion: 0.36
Nodes (8): check_service_start_type(), evaluate_service(), evaluate_service_value(), evaluate_service_value_with_kind(), get_service_start_type(), start_type_name(), test_evaluate_absent_optional_service(), test_evaluate_service_value_with_kind_all_branches()

### Community 275 - "NetAction"
Cohesion: 0.33
Nodes (4): NetAction, ApplyDns, FlushDns, ResetDnsDhcp

### Community 281 - "AutoTuneProfile"
Cohesion: 0.16
Nodes (9): AutoTunePlan, AutoTuneProfile, GamingLowLatency, LaptopBatterySaving, ProAudioDpc, WorkstationStability, create_auto_tune_plan(), test_iso_29119_auto_tune_plan_generation_all_profiles() (+1 more)

### Community 287 - ".set_status_spec"
Cohesion: 0.08
Nodes (10): PresetKind, Gaming, LaptopBattery, ProAudio, ApplyCompleted, BaselineReset, LatencyBenchmarkCompleted, PerfBenchmarkCompleted (+2 more)

### Community 288 - "app_wintune.rs"
Cohesion: 0.05
Nodes (49): changed_ids(), is_list(), PAGES, power_label(), read_data(), SettingLive, TIME_CHOICES, time_label() (+41 more)

### Community 295 - "UpdateStatus"
Cohesion: 0.29
Nodes (7): UpdateStatus, Available, Checking, Downloading, Idle, ReadyToRestart, UpToDate

### Community 307 - "GameProfile"
Cohesion: 0.20
Nodes (3): run_thermal_mode(), ThermalOutcome, GameProfile

### Community 314 - "views/gpu.rs"
Cohesion: 0.27
Nodes (3): gpu_tweaks(), GpuView, PREFERRED_GPU_ORDER

### Community 315 - ".sign"
Cohesion: 0.18
Nodes (6): build_signing_transcript(), compute_sha256(), SignaturePolicy, AllowUnsigned, Required, VerifyIfPresent

### Community 316 - "SystemHealthAssessment"
Cohesion: 0.18
Nodes (8): assess_system_health(), OverallHealthGrade, Good, NeedsOptimization, Optimal, Suboptimal, SystemHealthAssessment, test_iso_29119_health_assessment_scoring_and_grades()

### Community 317 - "test_error_formatting"
Cohesion: 0.31
Nodes (7): test_error_formatting(), test_error_helpers(), Com, InvalidInput, NtStatus, Registry, Service

### Community 318 - "BackendTweakStatus"
Cohesion: 0.22
Nodes (9): BackendTweakStatus, Applied, Failed, Pending, Queued, Running, Skipped, TweakShadow (+1 more)

### Community 319 - "sysprep_engine.rs"
Cohesion: 0.31
Nodes (6): acquire_registry_mount_privileges(), HiveMountGuard, HiveMountGuard<'a>, propagate_hkcu_dword(), SysprepPropagationReport, test_sysprep_propagation_sandbox()

### Community 322 - "UpdateState"
Cohesion: 0.25
Nodes (8): UpdateState, Checking, Downloading, Failed, Idle, ReadyToRestart, UpdateAvailable, UpToDate

### Community 325 - "path"
Cohesion: 0.50
Nodes (3): BLANK, scan(), ui_strings_only_use_glyphs_that_render()

### Community 327 - "HostWrites"
Cohesion: 0.40
Nodes (4): HostWrites, NotAvailable, Reported, RequiresAdmin

### Community 328 - "HealthSeverity"
Cohesion: 0.40
Nodes (5): HealthSeverity, Critical, Info, Warning, SystemHealthIssue

## Knowledge Gaps
- **1622 isolated node(s):** `ManagedByPolicy`, `OtherUser`, `NotAvailable`, `Unreadable`, `NotKept` (+1617 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2638 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **154 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `AppState` connect `Disk Cleaning & Temporary File Purger` to `spawn_guarded_worker`, `FailAtMutationBackend`, `astar.rs`, `in_progress_hud.rs`, `spawn_guarded_worker`, `System Architecture Changelog`, `clean_apps.rs`, `UiThemeStyle`, `Language`, `WorkerEvent`, `registry_scanner.rs`, `game_prereqs.rs`, `parking.rs`, `risk.rs`, `FailAtMutationBackend`, `CleanTargetKind`, `ui_views.rs`, `LazyPayload`, `CoreEvent`, `autounattend.rs`, `TaskCache`, `net_latency.rs`, `tools/startup.rs`, `.setup`, `app.rs`, `shell.rs`, `ThermalMode`, `ColorScheme`, `FeatureInstallState`, `RestorePoint`, `SettingValues`, `InstalledAppxPackage`, `ui_parity.rs`, `HibernationStatus`, `PdhParkingCollector`, `drivers.rs`, `Changelog`, `views/startup.rs`, `GameOverlaySettings`, `gaming.rs`, `SharedString`, `SystemMetrics`, `parking.rs`, `disks.rs`, `ui_layout_collision.rs`, `dijkstra.rs`, `hardware.rs`, `FaultDiagnosticsReport`, `.setup`, `ColorScheme`, `hashmap`, `diff.rs`, `componenthandle`, `tools/automation.rs`, `apply_lever`, `DriverUpdateItem`, `disks.rs`, `windows_repair.rs`, `LiveScheduledTaskInfo`, `WinBlast Optimizer — Developer & Architecture Guide`, `sync_vec`, `sensors.rs`, `network_diag.rs`, `.navigate`, `CleanTargetScan`, `dashboard.rs`, `edge_cases_unorthodox.rs`, `WindowsInfo`, `BiosSystemInfo`, `instant`, `views/gpu.rs`, `run_parking_action`, `views/latency.rs`, `ActiveDropdown`, `AutoTuneProfile`, `planner.rs`, `.set_status_spec`, `app_wintune.rs`, `UpdateStatus`, `serialize`, `GameProfile`, `views/automation.rs`, `views/gpu.rs`, `SystemHealthAssessment`, `LiveServiceInfo`, `WindowsOptionalFeature`, `MemoryTrimResult`?**
  _High betweenness centrality (0.209) - this node is a cross-community bridge._
- **Are the 29 inferred relationships involving `AppState` (e.g. with `WinTuneState` and `UiThemeStyle`) actually correct?**
  _`AppState` has 29 INFERRED edges - model-reasoned connections that need verification._
- **What connects `ManagedByPolicy`, `OtherUser`, `NotAvailable` to the rest of the system?**
  _1622 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Core UI Internationalization & Text Catalog` be split into smaller, more focused modules?**
  _Cohesion score 0.00315955766192733 - nodes in this community are weakly interconnected._
- **Why does `TextKey` connect `Core UI Internationalization & Text Catalog` to `Disk Cleaning & Temporary File Purger`, `views/gpu.rs`, `hardware.rs`, `theme.rs`, `views/latency.rs`, `diff.rs`, `clean_apps.rs`, `planner.rs`, `sensors.rs`, `dashboard.rs`, `views/automation.rs`, `views/gpu.rs`, `app.rs`, `shell.rs`, `ColorScheme`, `ui_parity.rs`, `drivers.rs`, `ui_scrollbar_test.rs`, `views/startup.rs`, `gaming.rs`, `SharedString`?**
  _High betweenness centrality (0.165) - this node is a cross-community bridge._
- **Should `action_button_guarded` be split into smaller, more focused modules?**
  _Cohesion score 0.008298755186721992 - nodes in this community are weakly interconnected._
- **Why does `SystemBackend` connect `FailAtMutationBackend` to `instant`, `parking.rs`, `disks.rs`, `Disk Cleaning & Temporary File Purger`, `run_parking_action`, `SandboxEnv`, `Scandetailkind Appxinstalled Appxinstalledps`, `FaultDiagnosticsReport`, `TaskCache`, `GpuPowerLimits`, `fuzz_mutation_properties.rs`, `Integration Suite: Tweak Sandbox E2E`, `in_progress_hud.rs`, `tools/automation.rs`, `AppState`, `NetAction`, `apply_lever`, `DriverUpdateItem`, `load_embedded_rules`, `disks.rs`, `LiveScheduledTaskInfo`, `WinBlast Optimizer — Developer & Architecture Guide`, `Win32 Registry Scanner & Mutator`, `app_wintune.rs`, `RealBackend`, `registry_scanner.rs`, `wintune_catalog.rs`, `network_diag.rs`, `game_prereqs.rs`, `parking.rs`, `risk.rs`, `CleanTargetScan`, `serialize`, `test_wave1_ledger_rollback_and_concurrency_regressions`, `GameProfile`, `CleanTargetKind`, `real_windows_env.rs`, `WindowsInfo`, `task_scanner.rs`, `SystemHealthAssessment`, `State Ledger & Restore Point Engine`, `VendorKind`, `sysprep_engine.rs`, `PowerCapabilities`, `FeatureInstallState`, `SandboxEnv`, `.reg_delete_value`, `LiveServiceInfo`, `thermal_modes.rs`, `WindowsOptionalFeature`, `wintune_scanner.rs`, `net_latency.rs`, `MemoryTrimResult`, `ps_runner.rs`, `.setup`, `app.rs`, `backend.rs`, `test_wave1_compound_actions_deep_edge_cases`, `wintune_sandbox_e2e.rs`, `edge_cases_unorthodox.rs`, `FeatureInstallState`, `RestorePoint`, `decode_oem_bytes`, `SettingValues`, `InstalledAppxPackage`, `Project History & Release Version Ledger`, `wintune_scanner.rs`, `HibernationStatus`, `PdhParkingCollector`, `Changelog`, `storage.rs`, `GameOverlaySettings`, `adaptive_tuning.rs`, `apply_lever`, `BiosSystemInfo`?**
  _High betweenness centrality (0.095) - this node is a cross-community bridge._