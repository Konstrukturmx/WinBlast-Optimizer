# WinBlast0 progress

Short summary of where the project stands. Details: [CHANGELOG.md](CHANGELOG.md).

## Released
| Version | Date | Highlights |
|---|---|---|
| 1.9.0 | 2026-12-08 | Real CPU temperature (PawnIO + fallbacks), heat guard, boost-cap mode ladder, signature themes, 1.8.2 changes; VirusTotal 1/67 (Gridinsoft heuristic) |
| 1.8.1 | 2026-12-02 | Run at start-up (Task Scheduler logon task), UI pass (confirmations, keyboard, small windows), no guessed sensor values |
| 1.8.0 | 2026-12-01 | Windows settings parity pass |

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
    - Final 5-mode run with the new ladder still to do: the admin prompts timed out. Run `scratchpad\heat_bench2.ps1` elevated.
  - **Checks:** 552 passed, 0 failed, 40 ignored after the ladder; clippy `--all-targets --all-features -D warnings` clean.
  - **Benches:** `tests/mode_heat_bench.rs` (ignored; `WINBLAST_HEAT_BENCH=1`, `WINBLAST_HEAT_OUT`), tests `mode_heat_bench` and `freq_cap_sweep`. Old modes on the host: Silent/Cool/Balanced about 47 °C, Performance/Max about 94 °C (boost on/off cliff).
  - **Signed build (2026-12-08):** `target/signed-1.9.0/winblast0.exe`, 85,929,888 bytes, SHA-256 `93989ED2…025C6D`, cert 070A70E0…, DigiCert timestamp; standalone (static CRT, system DLLs only). Includes the fix for a minimized start stuck in the tray.
  - **Not done:** final 5-mode heat bench with the new ladder (needs UAC).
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
