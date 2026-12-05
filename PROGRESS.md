# WinBlast0 progress

Short summary of where the project stands. Details: [CHANGELOG.md](CHANGELOG.md).

## Released
| Version | Date | Highlights |
|---|---|---|
| 1.8.1 | 2026-12-02 | Run at start-up (Task Scheduler logon task), UI pass (confirmations, keyboard, small windows), no guessed sensor values |
| 1.8.0 | 2026-12-01 | Windows settings parity pass |

## Committed, not released
- **1.8.2** (commit `52aed6a`): header status pill instead of the blocking overlay, layout and animation fixes. The CHANGELOG lists a signed exe hash (`3EE80E75…`) that differs from `target/release/winblast0.exe.sha256` (`F0017E2D…`); check before releasing.
- **1.9.0** (themes):
  - 4 signature looks in `src/core/theme.rs` (`SignatureTheme`, `ThemePalette::signature`): Aurora, Neon Grid, Phosphor Terminal (green/amber), Paper & Ink.
  - Classic schemes get their own backdrop (`Backdrop`) and canvas gradient.
  - Backdrops in `ui/components/fx.slint` (`WbBackdrop`, `WbAuroraRibbons`, `WbNeonGrid`, `WbScanlineOverlay`, `WbThemeVeil`); textures in `ui/textures/`.
  - Settings theme gallery: `ui/components/theme_card.slint`, cards built in `src/ui_slint/shell.rs` (`theme_cards_for`).
  - Setting `signature_theme` (old files stay classic).
  - Tests: WCAG AA for every palette and both canvas ends; layout collision in 8 languages; 538 passed, clippy clean.
  - Renders: `docs/themes-1.9.0/renders/`; Stitch mockups kept locally (git-ignored).

## Open
- Release 1.8.2 / 1.9.0: sign, VirusTotal, GitHub release (only when asked).
- VM desktop part of the start-up test has never run.
- Real-hardware checks: sign-in start, NVIDIA fan/power control, laptops, Windows 11 VM.
- Paper & Ink uses the sans UI font; a serif heading font (e.g. Source Serif 4, OFL) would need a download.

## Rules that matter
- System-changing tests only in the Hyper-V VM, never on the host; only the user types the VM password.
- No invented readings: unread values show "—".
- Builds never use logical CPUs 0 and 1 (rustc wrapper in `~/.cargo/config.toml`).
- New Chinese/Japanese text must use characters in `ui/fonts/NotoSansSC-UI.ttf` (test `noto_sans_sc_covers_every_cjk_character_the_app_uses`).
