# WinBlast0 progress

Short summary of where the project stands. Details: [CHANGELOG.md](CHANGELOG.md).

## Released
| Version | Date | Highlights |
|---|---|---|
| 1.9.4 | 2026-12-17 | Reduced motion default with watchdog, automatic PawnIO install, base clock fallbacks for old PCs, scrolling sidebar, undo/scanner fixes; VirusTotal 1/67 (Gridinsoft heuristic) |
| 1.9.3 | 2026-12-16 | Software renderer on old GPUs (Windows 10 start fix), undo fixes, UI fixes for old PCs and small windows; VirusTotal 1/67 (Gridinsoft heuristic) |
| 1.9.2 | 2026-12-12 | Security release: protected start-up copy, checked data folder, signed update manifest, safer Auto-Tune, log file; VirusTotal 1/67 (Gridinsoft heuristic) |
| 1.9.1 | 2026-12-12 | Hardware-agnostic sensor engine, Default/Balanced modes, Calibrate, one-click PawnIO, laptop fans, one theme menu, tray and start-up fixes; VirusTotal 1/67 (Gridinsoft heuristic) |
| 1.9.0 | 2026-12-08 | Real CPU temperature (PawnIO + fallbacks), heat guard, boost-cap mode ladder, signature themes, 1.8.2 changes; VirusTotal 1/67 (Gridinsoft heuristic) |
| 1.8.1 | 2026-12-02 | Run at start-up (Task Scheduler logon task), UI pass (confirmations, keyboard, small windows), no guessed sensor values |
| 1.8.0 | 2026-12-01 | Windows settings parity pass |

## 2.0 work (started 2026-12-17)

- **Stopped 2026-12-18 at the owner's request (all local, nothing pushed).** Stopped again the same evening with main at 8fce62b plus this note. Done in M1–M3: clocks in Sensors and Automatic mode, 12 tweaks retired, ledger v3 with per-tweak batch results, Expert tweaks (setting + strict catalog), crate split (`crates/winblast-core`), Copilot policy tweak and overlap merges, Settings Guard, one meaning for Off, change preview with values now, result dialog, honest undo labels, one preset engine (laptop-aware), command line, installer/uninstaller, RAM cleaner, Prove it. Details in CHANGELOG `[Unreleased]`.
- **Gates on main 8fce62b, run one after another:** 818 tests passed, 0 failed, 55 ignored; clippy clean in both configurations.
- **Merged that evening:** tray without the window; the admin agent and its pipe, with fixes for all six findings of a security review (off by default); named profiles in the window and the tray; a settings scan that was still running could overwrite a newer change's readings (fixed).
- **Stopped and unfinished: one catalog format.** Worktree `.claude/worktrees/agent-ac86003ee3ae902d7` (branch `worktree-agent-ac86003ee3ae902d7`, based on 6f17e26, so it needs main merged in). Nothing is committed there: all work is uncommitted edits, so don't remove or reset that worktree. It has `assets/catalog/*.toml`, the new loader `crates/winblast-core/src/catalog.rs` with `build.rs`, and `tests/catalog_2.rs`. Gates not finished. First check: the catalog tests took 15 s, so compare the load time with the old loader (`startup_timing`).
- **Open from the admin agent:** per-user changes made under another account are missing from the history list (Off on the tweak still undoes them); mixed tweaks are refused when the agent runs as another account; nothing tested with Administrator Protection.
- **Open from named profiles:** if the program dies during a switch, later switches don't undo those tweaks (the history still can). Real tray clicks, a real laptop and the translations (no native speaker) are unchecked.
- **Left, in order:** finish the catalog format, the `PreferSystemMemoryContiguous` tweak, M4 interface (8 pages, top bar, first start, icons, keyboard/screen reader), then release build, full tests, report. Briefs are in `target/briefs/`.
- **`PreferSystemMemoryContiguous` = 1 (owner, 2026-12-18), not added yet:** no NVIDIA or Microsoft documentation found, only community scripts. The NVIDIA driver on the developer PC contains the name, so guard it to NVIDIA and say the effect is unproven. Notes in `target/briefs/brief_psmc.md`; measure it with Prove it.
- **Build rule (owner, 2026-12-18):** one cargo build, test or clippy run at a time on this PC, across all worktrees and sessions.
- **VM tests written but never run:** `vm_ram_cleaner`, `vm_installer`, `vm_agent`.

- M0 memory: `tests/mem_profile.rs` (opt-in, `cargo test --release --test mem_profile -- --profile`) opens every page on the sandbox and then goes to the tray. On this PC (NVIDIA): GPU renderer 258 MB private, software renderer 42 MB. About 196 MB are graphics driver and wgpu allocations outside the heap; 90 MB already when the window is created, and nothing is released in the tray. The installed 1.9.4 showed 475 MB private in the tray (13 MB of it in RAM).
- M0 CI: `.github/workflows/ci.yml` (Windows: clippy in both configurations, all default tests; Linux: `cargo audit`). Green on GitHub since 4578b38 (2026-12-17). The first run found a test that depended on the PC's folder permissions and 5 advisories, fixed by serde_json 1.0.157, rusqlite 0.44 and ed25519-dalek 3 / curve25519-dalek 5.1 (the published 1.9.4 manifest still verifies).
- M0 documents: `tests/docs_examples.rs` checks that the tweak example in DEVELOPMENT.md parses.
- M0 screenshots: the 7 README pictures retaken with the screenshot tour from the 1.9.4 code (2026-12-17).
- M0/M1 unused code: all 26 dependencies are used. The 15 `#[allow(dead_code)]` were on public library items, where the lint never fires, so they were removed; no public item is unreferenced. Removed the test-only `TaskCache::is_task_enabled` and an empty helper in `shell.rs`.
- M1 layering (2026-12-18): `core` is now the lowest layer and uses nothing above it, checked by `tests/layering.rs`. Shared types moved into `core/model.rs` (`GpuVendor`, `ScanDetailKind`, `FreqCalibration`, GUID parsing, protected services, DNS ledger id), with re-exports at the old paths. `SystemBackend` moved from `core/backend.rs` to `src/backend.rs`, `live_effect.rs` to `executor/`, the data folder choice to `core/data_dir.rs` (code unchanged). Removed 3 unused modules (`core/events.rs`, `core/commands.rs`, `hardware/storage.rs`, 350 lines). `hardware` is the next layer and no longer uses the engine (also checked by `tests/layering.rs`): `thermal_modes.rs` and `calibrate.rs` record changes in the ledger, so they moved to `src/modes/`; `GpuPowerLimits`, `trusted_cpu_temp`, `decode_oem_bytes` and `is_unsupported_power_guid_error` moved down to `hardware/nvml.rs`, `hardware/thermal.rs`, `core/process.rs` and `hardware/power.rs`. The engine modules (`backend`, `backup`, `executor`, `scanner`, `tools`, `modes`) still use each other; they become one crate.
- M1 language files (2026-12-18): all translated texts moved out of Rust into `assets/i18n/<code>.toml` (one file per language, sections listed at the top of `en.toml`), embedded and parsed once per language on first use (`core/lang_files.rs`), English as fallback. The Rust i18n code went from about 26,100 lines (tables in `i18n.rs`, `view_i18n.rs`, `extra_i18n.rs`, `status_i18n.rs`, `tweak_i18n/*.rs`) to about 4,000 (enums, keys, lookups); `assets/wintune/i18n.json` and the texts of `assets/explain/tweaks.json` moved into the same files (numbers stay in `assets/explain/impact.json`). Checked: the files were written from the old tables and read back byte for byte (all 8 languages), and a snapshot of 39,705 lookups through the public API (every key, every status and scan-detail variant, error prefixes, ledger actions, tweak, category and settings texts) was identical before and after. New `tests/i18n_files.rs` lists missing and stale keys. A new tweak now needs only its rule and the language files.
- M0 Slint 1.19.1: vendored GPU renderer moved to 1.19.1 (upstream changed only `itemrenderer.rs`: half-pixel glyph alignment for femtovg text, image origin scaling); 640 tests pass, clippy clean in both configurations. Release build checked on screen 2026-12-17 (GPU renderer, NVIDIA, 2560x1351): text, emoji icons and images look as in 1.9.4. Slint 1.19.1 moved its tray window from the message-only windows to hidden top-level windows, so WinBlast0 no longer found its own tray icon and created it again every 3 s (each time with a new GPU device); with that, screenshots repeated an old frame. `tray_window` now searches both places (unit test `the_tray_window_is_found_as_top_level_and_as_message_only`, desktop tests `tray_background` and `window_snapshot`). The full screenshot tour gives 28 different pages out of 29 (FPS is merged into Gaming), as in 1.9.4.
- M2 tray without the window (2026-12-18): Slint makes a hidden native window with its own GPU device for every component as soon as its event loop runs (also the tray icon component and the main window of a hidden start) and kept them while hidden. Now `SLINT_DESTROY_WINDOW_ON_HIDE` destroys the main window with its device when it goes to the tray, the event loop is ended once and restarted to let the other hidden windows go (Slint suspends hidden windows when its loop ends), and the free heap is decommitted (`HeapOptimizeResources`, `HeapCompact`). The component, AppState, timers, workers and the tray icon stay; "Open" makes a new window at the saved `WINDOWPLACEMENT`. `WINBLAST_TRAY_WINDOW=keep` switches it off. Measured with `mem_profile -- --profile` (release, NVIDIA, this PC): before (`keep`) 263 MB private in the tray; now 87-94 MB in the tray (three trips to the tray and back, no growth), 180-227 MB with the window open, first frame about 1.04 s after "Open" (includes up to 100 ms tick). **80 MB not reached:** about 90 MB are already committed before the first window exists (`window created, not shown`: 91 MB, of it 66 MB outside the heap, one block of 31 MB): the GPU driver loaded by the wgpu adapter probe and the UI/text engine; that stays after the devices are gone (61-67 MB outside the heap in the tray, largest block 44 MB). With the software renderer (`WINBLAST_RENDERER=software`): 7 MB before the window, 40 MB with every page opened, 23 MB in the tray, so the rest is the graphics driver, which stays loaded in the process once the adapter was probed; going under 80 MB with the GPU renderer would need a process without it in the tray. Tests: `tray_background -- --startup` (12 steps: no native window after a hidden start, after minimizing and after the X; new window at the old place, maximized state and page) and `window_snapshot -- --desktop` (two snapshots drawn by a window made anew) passed on this PC; unit tests for placement and heap release. Not checked: a real laptop, AMD/Intel GPUs, the VM.

## 1.9.4 (released 2026-12-17, tag v1.9.4)
- Content in the CHANGELOG: reduced motion on by default (switched on once for everyone) with a 15 s animation watchdog, PawnIO installed automatically on the first elevated start (shipped setup first, namazso's latest GitHub release as fallback, both only with a trusted signature from `namazso.eu`), Settings → PawnIO driver toggle, CPU base clock fallbacks for old PCs (boot-measured clock, processor registers through PawnIO, WMI), scrolling sidebar with a visible scrollbar, undo/ledger and task-scanner fixes from the bug scan.
- Checks: 637 tests pass, clippy clean in both configurations, release check passes on the signed exe and manifest. VM run (Windows 10 21H2): all suites pass, desktop part and start-up check included (1.9.3 and 1.9.4 open their window with and without PawnIO; base clock 3800 MHz). The first VM run found the PawnIO certificate name was wrong (`namazso` instead of `namazso.eu`), which refused every install; fixed, with a host test on the shipped setup's real certificate, and the PawnIO round trip passed on the re-run.
- Released with the signed update manifest (main key); VirusTotal 1 / 67 (Gridinsoft, known false positive), 2026-12-17.
- Re-released the same day (assets replaced, tag moved): in-app update was refused since 1.9.2 because GetFileVersionInfo on the running exe's path returns the running image's version after the swap; the installed copy is now compared byte for byte with the checked download (`tests/update_swap.rs` reproduces it). 1.9.2 and 1.9.3 must download 1.9.4 by hand once. New exe SHA-256 5D73E5D2…6709, VirusTotal 1 / 67 (Gridinsoft). 639 tests pass. Then, at the user's request, the updater was loosened: it installs on the signed manifest (hash, size, version = tag) and an intact signature only, no version-resource reads; `tests/update_swap.rs` now runs the real install step over a running exe with a test-key manifest. VM update test (2026-12-17, `target/vm/run_update_test.ps1`): the published 1.9.4 exe, pointed at a local fake GitHub serving a signed test 1.9.5, downloaded it, verified it, and on "Install & Restart Now" replaced itself (`.exe.old` = 1.9.4) and started 1.9.5 with its window. Not yet seen: an in-app update from 1.9.4 to a real published release.
- Not tested: a real old laptop/PC (base clock via processor registers; AMD modules may not allow the P-state register), the GitHub fallback download for real, the watchdog on a real crash. 
- Not fixed yet (from the scan): DNS reset when a write fails partway, hosts file read as non-UTF-8, power-setting write fallback restores only half the state, ledger reads on the UI thread, Explorer restart not retried, autounattend admin account with an empty password.

## 1.9.3 (released 2026-12-16, tag v1.9.3)
- Content in the CHANGELOG: software renderer for old GPUs (Direct3D 12 + resource binding tier 2 check, one restart with the software renderer when the GPU renderer fails before the first frame), undo/ledger fixes (write-ahead revert, no guessed priors, priors read under the lock, partial changes kept), UI fixes for old PCs and small windows.
- The reported Windows 10 "starts and closes" bug was not reproduced (VM has only Hyper-V video). The likeliest cause found in code: Slint's GPU renderer finds no wgpu adapter on older GPUs and 1.9.2 exits. Not confirmed on the affected PC.
- Checks: 615 tests pass, clippy clean in both configurations. VM run (Windows 10 21H2): all suites pass, desktop part and start-up check included (window opens with and without PawnIO). `vm_real_catalog_apply_rollback_is_byte_exact` failed once on `gamedvr_app_capture` (`GameDVR_Enabled` rewritten by Windows' own GameDVR sync after undoing a revert) and passed on the re-run; open: make that undo order-proof.
- Released with the signed update manifest (main key); the release check passed. VirusTotal 1 / 67 (Gridinsoft, known false positive), 2026-12-16. Not done: a real PC with an old GPU, an update from 1.9.2 through the program.
- Not fixed yet (from the scans): English-only status texts (`app.rs` raw messages), no in-flight guard on several refresh buttons, partial AppX batch reported as total failure, composite string values lose REG_EXPAND_SZ, long lists not virtualized.

## 1.9.2 (released 2026-12-12, tag v1.9.2 on 7f17368)
- Security and correctness release; content in the CHANGELOG. 632 tests pass, clippy clean (also with `vm-tests`).
- Start-up: `src/core/install.rs` keeps the copy in `C:\Program Files\WinBlast0`; `trust::is_protected_program` decides what the task may start. Own builds need `WINBLAST_ALLOW_UNSIGNED_STARTUP=1` at compile time (debug builds allow it).
- Data folder: `trust::secure_data_dir` refuses a folder others could have prepared; `backend.rs` sets it aside and the window names the old history.
- Updater: `src/core/signature.rs` (`WinVerifyTrust`). `UPDATE_KEYS` holds a main and a spare key (made 2026-12-12, private halves outside the repository); every release needs `winblast0-update.json`, see DEVELOPMENT.md.
- VM run 2 (2026-12-12): everything passed, desktop part included. Run 1 had found that `signature::read` did not let Windows fetch a missing root certificate (PawnIO's on a clean Windows); fixed.
- Catalog: 226 tweaks (4 retired; their texts stay for the history).
- VirusTotal 1 / 67 (Gridinsoft, known false positive). The first real update from 1.9.1 through the program worked (2026-12-12): start-up copy installed, undo history kept.

## 1.9.1 (released 2026-12-12, tag v1.9.1 on 3204c96)
- Hardware-agnostic first: `HwProfile` + `SourcePlan` (step 1 of every sensor read), capability check per lever, 16 profile fixtures.
- Modes: Default (own settings) separate, Automatic never picks it; new Balanced between Cool and Performance; caps by base-clock tier; laptop on battery one step cooler; Calibrate.
- Engine: PawnIO 2.2.0 installer embedded (one click, consent), AMD ADL / Intel IGCL GPU sensors, read-only Super I/O board sensors (LpcIO).
- Host checks (Ryzen 5 7600, RTX 5070, IT8689E): all probes read; Calibrate gave 4000/4300/4700 MHz; heat bench Silent 48.1, Cool 56.9, Balanced 62.4, Performance 70.4, Max 94.9 °C; all settings restored.
- VM (Hyper-V, 2026-12-11, run 2): all suites pass (fan modes 10, lib 151, vm_aggressive 15, vm_wintune 6, desktop 1). The PawnIO setup installs (registry says 2.2.0.0) and uninstalls; the CPU levers report no effect in a VM; Balanced applies and Default restores exactly. The start-up test saw only winit's invisible helper window ("Winit Thread Event Target"); the test now ignores it (not re-run).
- Signed build (2026-12-12, laptop fans + themes + tray fixes): `target/signed-1.9.1/winblast0.exe`, 90,586,528 bytes, SHA-256 `9DE4ECC6…F8FEC1`. Passed VM run 3. VirusTotal 1/67 (2026-12-12): Gridinsoft `Trojan.Heur!.00014023`, the same heuristic as 1.9.0. The earlier build is in `previous/`.
- Real Automatic while hidden (host, 2026-12-12, the build before the timer fix): 2 s from load to Performance, 21 s back to Silent.
- Laptop fans (2026-12-12): `src/hardware/laptop_fans.rs`. Order after the sensor tools and ASUS/HP/Dell: Lenovo Other Mode (`GetFeatureValue` 0x0403000N, gated by `LENOVO_CAPABILITY_DATA_00`) or `LENOVO_FAN_METHOD`, MSI `MSI_ACPI.Get_Fan` (480000/reading), Acer `GetGamingSysInfo`, then ThinkPad EC 0x84/0x85 via `LpcACPIEC.bin` (PawnIO.Modules 0.2.12) under `Global\Access_EC`. `SourcePlan.laptop_ec` = laptop + PawnIO only. `wmi_lite` got `invoke` (byte-package, u64 and unnamed arguments). ACPI `_FST` left out: no user-mode path. Unit tests only, no real laptop.
- Themes, start-up, tray (2026-12-12):
  - One theme menu in the top bar (`theme_menu_for` in `shell.rs`, `ui/shell/dropdown.slint`), same list as the Settings gallery.
  - Tray watchdog in `bridge.rs` (`watch_tray`): `Shell_NotifyIconW(NIM_MODIFY)` tells whether the icon exists; Slint's own icon window is message-only and never gets `TaskbarCreated`.
  - `autostart::repair_path` moves the task to a newer copy (release builds, elevated).
  - Automatic: the step-down wait counts for the direction, not for one mode.
  - Desktop test on the sandbox backend: `cargo test --test tray_background -- --startup` (7 steps, passed on the host). Debug builds need `WGPU_VALIDATION=0` there: the D3D12 debug layer ends the process (0x87D) on window teardown; the test sets it.
- VM run 3 passed 2026-12-12 (signed build 9DE4ECC6): 194 tests plus the 7 tray steps, 0 failed; VM restored. New desktop tests `vm_autostart_desktop_*` (tray icon after a hidden start and after a real Explorer restart; the task moves from 1.9.0 to the newer copy) and `tray_background.exe --startup`.
- 591 tests pass, clippy clean. Still open: no check on a real laptop; README screenshots are still from 1.7.0.

## Details of 1.8.2 and 1.9.0 (released together as 1.9.0)
- **1.8.2** (commit `52aed6a`): header status pill instead of the blocking overlay, layout and animation fixes. The CHANGELOG lists a signed exe hash (`3EE80E75…`) that differs from `target/release/winblast0.exe.sha256` (`F0017E2D…`); check before releasing.
- **1.9.0** (themes):
  - 4 signature looks in `src/core/theme.rs` (`SignatureTheme`, `ThemePalette::signature`): Aurora, Neon Grid, Phosphor Terminal (green/amber), Paper & Ink.
  - Classic schemes get their own backdrop (`Backdrop`) and canvas gradient.
  - Backdrops in `ui/components/fx.slint` (`WbBackdrop`, `WbAuroraRibbons`, `WbNeonGrid`, `WbScanlineOverlay`, `WbThemeVeil`); textures in `ui/textures/`.
  - Settings theme gallery: `ui/components/theme_card.slint`, cards built in `src/ui_slint/shell.rs` (`theme_cards_for`).
  - Setting `signature_theme` (old files stay classic).
  - Tests: WCAG AA for every palette and both canvas ends; layout collision in 8 languages; 538 passed, clippy clean.
  - Renders: `docs/themes-1.9.0/renders/`; Stitch mockups kept locally (git-ignored).
- **1.9.0 CPU temperature + overheating** (uncommitted, 2026-12-08):
  - **Reader:** `src/hardware/cpu_temp.rs`.
    - Sources in order:
      - PawnIO driver (signed modules in `assets/pawnio`, LGPL-2.1)
      - HWiNFO / Core Temp / AIDA64 shared memory
      - LHM/OHM WMI
      - ACPI zone (last)
    - On the host, the ACPI zone is a fixed 16.9 °C.
  - **Heat guard:** `HeatGuard` in `thermal_modes.rs`, wired in `app.rs` `on_heat_guard_sample`. It steps the mode cooler at ≥ 88 °C and back after 30 s at ≤ 76 °C.
  - **New lever** `Lever::MinState`: minimum processor state set to 5 % in every non-Balanced mode.
  - The tweak `power_settings_pcie_usb_nvme_epb` lost its hidden min-state 100 % action.
  - Mode ladder from host measurements:
    - New `Lever::FreqCap` (PROCFREQMAX) caps boost at about 1.1× base clock in Cool and 1.2× in Performance (`freq_cap_mhz`); `cpu::base_mhz`.
    - Silent max state is now 85 %.
    - Sweep on the host (7600):
      - 4.2 GHz: 53 °C
      - 4.5 GHz: 59 °C
      - 4.8 GHz: 88 °C
      - no cap: 95 °C
    - Final 5-mode run with the new ladder (2026-12-09, 90 s full load, avg / max °C, work vs Balanced): Silent 46.9 / 47.1 (62 %), Cool 55.0 / 55.5 (82 %), Performance 68.2 / 69.0 (88 %), Balanced 94.3 / 95.4 (100 %, Windows' own settings), Max 94.4 / 95.4 (99 %). The bench does not run the heat guard; in the app it steps Balanced/Max down at 88 °C. All settings restored.
  - **Checks:** 552 passed, 0 failed, 40 ignored after the ladder; clippy `--all-targets --all-features -D warnings` clean.
  - **Benches:** `tests/mode_heat_bench.rs` (ignored; `WINBLAST_HEAT_BENCH=1`, `WINBLAST_HEAT_OUT`), tests `mode_heat_bench` and `freq_cap_sweep`. Old modes on the host: Silent/Cool/Balanced about 47 °C, Performance/Max about 94 °C (boost on/off cliff).
  - **Signed build (2026-12-08):** `target/signed-1.9.0/winblast0.exe`, 85,929,888 bytes, SHA-256 `93989ED2…025C6D`, cert 070A70E0…, DigiCert timestamp; standalone (static CRT, system DLLs only). Includes the fix for a minimized start stuck in the tray.
  - **Unfixed low-severity scan findings:** power_governor dead code, disks 0 instead of N/A, wmi_lite RPC_E_CHANGED_MODE, monitor stale sample, cpu.rs unaligned cast, AutoGovernor first flag, net_latency DPC.
  - **VM:** PawnIO installs and opens, and gives no reading in Hyper-V (correct).
  - **Host/VM probe:** `cargo test --lib cpu_temp::tests::probe -- --ignored --nocapture`, run elevated. PawnIO needs admin.

## Open
- Report the Gridinsoft false positive on 1.9.0 (user action).
- VM desktop part of the start-up test has never run.
- Real-hardware checks: sign-in start, NVIDIA fan/power control, laptops, Windows 11 VM.
- Paper & Ink uses the sans UI font; a serif heading font (e.g. Source Serif 4, OFL) would need a download.

## Rules that matter
- System-changing tests only in the Hyper-V VM, never on the host; only the user types the VM password.
- No invented readings: unread values show "—".
- Builds never use logical CPUs 0 and 1 (rustc wrapper in `~/.cargo/config.toml`).
- New Chinese/Japanese text must use characters in `ui/fonts/NotoSansSC-UI.ttf` (test `noto_sans_sc_covers_every_cjk_character_the_app_uses`).
