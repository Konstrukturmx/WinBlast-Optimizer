# WinBlast0 — Developer & Architecture Guide

How WinBlast0 is put together, how it is tested and how to add a tweak. For users, see [README.md](README.md).

---

## 🏛️ Architecture

```mermaid
graph TD
    UI[Slint 1.19 UI<br/>ui/*.slint] -->|callbacks| Bridge[ui_slint bridge + per-view binders]
    Bridge -->|act / sync| AppState[AppState]
    AppState -->|background work| Workers[Guarded worker threads]
    Workers -->|read| Scanner[Scanner]
    Workers -->|change / undo| Executor[Executor]
    Executor -->|write-ahead: begin, change, commit| Ledger[(SQLite undo ledger)]
    Scanner --> Backend[SystemBackend trait]
    Executor --> Backend
    Backend -->|production| Real[RealBackend: Registry, SCM, Task Scheduler, powercfg, IOCTLs]
    Backend -->|tests| Sandbox[SandboxEnv: in-memory Windows model]
```

| Path | What lives there |
|---|---|
| `ui/` | Slint markup: `shell/` (window, sidebar, header), `views/` (one file per page or tab), `components/`, `stores/` (globals such as `nav.slint`), `tokens/` (theme), `fonts/` (embedded Inter and JetBrains Mono) |
| `src/ui_slint/` | The bridge between Slint and `AppState`: `bridge.rs` (UI tick, settings, screenshot tour), `shell.rs`, `views/<page>.rs` binders, `i18n.rs` |
| `src/app.rs` | `AppState`, navigation (`ActiveView`, 28 views on 17 pages) and worker events |
| `src/backend.rs` | `SystemBackend` trait with `RealBackend` and `SandboxEnv` |
| `crates/winblast-core/` | Lowest layer, its own crate since 2.0 (re-exported as `winblast0::core`, so `crate::core::…` paths still work): `model.rs` (shared plain types and pure helpers), text keys and lookups (`i18n.rs` `TextKey`, `view_i18n.rs`, `extra_i18n.rs`, `status_i18n.rs`, `tweak_i18n`, `wintune_i18n.rs`, `tweak_explain.rs`) over the language files read by `lang_files.rs`, `process.rs` (`SilentCommand`/`TimedCommand` with timeouts, System32 resolution), `updater.rs` (signed updates), settings, elevation |
| `src/cli.rs` | The command line (`winblast0 cli scan\|apply\|undo\|export\|help`): one function `run(args, backend, ledger_path, lang, out, err) -> exit code`, so it is tested with `SandboxEnv` in `tests/cli.rs`. `main.rs` routes the first argument `cli` to it before the single-instance check and attaches to the parent console (`AttachConsole`), because the release exe has the Windows subsystem. Texts are `Cli…` keys in `[extra]` (8 languages); `--json` carries ids and English names only. Apply uses `apply_batch_with`, undo uses `undo_tweak_with` per tweak (newest change first), `--dry-run` reads with `scanner::evaluate_action_with` and never opens a ledger. Exit codes 0 / 1 failed / 2 usage / 3 needs administrator (`SystemBackend::is_elevated`, no UAC prompt) |
| `src/scanner/` | Reads current state for each tweak (registry, services, tasks, AppX, power) |
| `src/executor/` | `engine.rs` (apply, undo, write-ahead, mutation lock), `reg_mutator.rs`, service and power mutators |
| `src/backup/` | `state_ledger.rs` (SQLite ledger, schema v2, crash reconciliation), restore points, `.wb0` profile export, `named_profiles.rs` (named profiles file `winblast0_named_profiles.json` next to the ledger: profiles, active one, `owned` = tweak → ledger batch of the switch that applied it, switch log) |
| `src/app_profiles.rs` | `AppState` side of named profiles: save/rename/delete, `plan_profile_switch` (laptop rule, Expert refusal, retired ids), `request_profile_switch` (tray and window: mode at once, tweak changes wait for the confirmation in the diff modal), `confirm_profile_switch` (worker: `undo_tweaks_of_batches_with` then `apply_batch_with`). The tray's *Profiles* submenu is `bridge::tray_profile_items` |
| `src/hardware/` | CPU, GPU, thermal, disks (`disks.rs` SMART/NVMe, `tbw.rs` SATA unit table), drivers. Reads and sets hardware only; may not use the engine (`tests/layering.rs`) |
| `src/modes/` | Thermal and fan modes, heat guard (`thermal_modes.rs`) and Calibrate; they record changes in the undo ledger |
| `src/tools/` | Cleaner, AppX, WinGet, startup, repair, network, benchmarks, automation, Windows Setup file |
| `assets/rules/*.toml` | The tweak catalog (215 tweaks), built into the exe |
| `crates/winblast-text/` | The text engine: outlines and hinting (skrifa), exact-area rasterizer, contrast curve, pixel placement, atlas packer. `cargo test -p winblast-text` |
| `vendor/i-slint-renderer-femtovg/` | Slint 1.19 GPU renderer, patched in via `[patch.crates-io]`; `winblast_glyphs.rs` routes text through the engine. See `vendor/README.md` before updating Slint |
| `crates/winblast-core/src/text_render.rs` | UI font catalog and text settings (Settings → Text); Chinese always uses the embedded Noto Sans SC |

### Rules that keep it honest
- **No invented values.** If a sensor or API can't be read, show N/A or *Requires admin*. Never derive or hard-code a reading.
- **Write-ahead.** Every system change goes through `begin_change → change → commit_change` in the ledger, with the exact prior value (`RegValuePrior` for registry values).
- **One mutation at a time.** Changes take the global `MUTATION_LOCK` (`mutation_guard()`).
- **External tools** are started with `SilentCommand`, which resolves them in System32 and enforces a timeout.

---

## 🧪 Testing

All default tests run against `SandboxEnv` or read-only APIs; **none of them change the machine they run on.**

```powershell
cargo test --workspace --all-targets          # app + text engine
cargo clippy --workspace --all-targets -- -D warnings     # must be clean
cargo clippy --workspace --all-targets --features vm-tests -- -D warnings
```

| Suite | Covers |
|---|---|
| `--lib` | Unit tests, including raw SMART hex-dump fixtures in `tests/fixtures/smart/` |
| `tweak_sandbox_e2e` | Apply → scan → re-apply → undo for all 215 tweaks, checked byte-for-byte |
| `fuzz_mutation_properties` | proptest reversibility and idempotence (`PROPTEST_CASES=400` for a deeper run) |
| `edge_cases_unorthodox`, `selection_automation_e2e` | Edge cases, selection and automation flows |
| `named_profiles` | Named profiles: save/rename/delete, switching A → B undoes only what switches applied, retired ids, Expert refused, laptop skip, newer file left alone |
| `ui_views`, `ui_parity`, `ui_layout_collision`, `nav_labels`, `ui_render_preview` | Headless UI: every view renders, every callback is wired, labels and layout |
| `font_coverage`, `glyph_coverage` | Every UI character exists in the embedded fonts |
| `i18n_files` | Language files `assets/i18n/*.toml`: no missing key in any language, no stale key, only known sections |
| `real_windows_env` | Read-only checks against the real Windows APIs |
| `vm_ram_cleaner` | **VM only** (`--features vm-tests`, `WINBLAST_VM_AGGRESSIVE=1`, elevated): every RAM cleaner area on real memory lists, one working set trimmed, csrss.exe refused, the old 1.x memory task removed through the undo history and put back by undo |
| `tray_background -- --startup`, `window_snapshot -- --desktop` | **Desktop, opt-in** (real window and tray icon on the sandbox backend): hidden start, Automatic in the tray, icon after an Explorer restart, the window destroyed in the tray and made again at its old place and page |
| `mem_profile -- --profile` (with `--release`) | **Desktop, opt-in**: private memory of every page and of three trips to the tray and back. `WINBLAST_TRAY_WINDOW=keep` keeps the window in the tray as 1.9.x did, to compare |
| `vm_aggressive` | **VM only** (`--features vm-tests`, `WINBLAST_VM_AGGRESSIVE=1`): real-registry byte-exact round trips, hard-kill crash recovery, concurrency stress, ledger corruption |
| `installer_sandbox` | Install and uninstall of WinBlast itself (`tools/installer.rs`) in the sandbox: uninstall entry, idempotence, exact removal, unsigned file refused, undo-all first, keep or delete data |
| `vm_installer` | **VM only**: the same against real Program Files, HKLM, the Start menu and Task Scheduler, and the installed copy uninstalling itself (`uninstall /quiet`) |

### Screenshots
`WINBLAST_SCREENSHOT_DIR=<dir>` makes the app open each view, wait for its read-only data and save it as a BMP, then quit. `WINBLAST_SCREENSHOT_VIEWS=dashboard,matrix,…` picks views; `WINBLAST_SCREENSHOT_WAIT=8` sets the wait in seconds. `WINBLAST_SCREENSHOT_HOVER=x,y` parks the pointer (logical px) to capture hover states; `WINBLAST_TEXT_RENDER=sharp|crisp|smooth|classic`, `WINBLAST_UI_FONT=<family>` and `WINBLAST_SETTINGS_PATH=<file>` change the text settings, font or language for one run without touching the saved settings. The tour only navigates and moves the pointer; it never presses a button.

---

## 📦 Making a release

1. `cargo build --release`, then `scripts/sign_binary.ps1 -Thumbprint … -Target …`.
2. After signing (it changes the file): `cargo run --example update_manifest -- sign <private key file> <winblast0.exe> <version> <output folder>`. From 1.9.2 on, WinBlast0 installs an update only with this `winblast0-update.json`.
3. Check both together: `WINBLAST_SIGNED_EXE=<exe> cargo test --lib -- the_built_release_passes --ignored`.
4. Attach exactly one `.exe` (1.9.1 and older install the first one they find), `winblast0-update.json`, the source zip and the `.sha256` files.
5. Download `winblast0.exe` and `winblast0-update.json` from `releases/latest/download/` into one folder and run step 3 on that copy.

The updater is priority 1: a broken updater strands users on the broken version. Any change to `crates/winblast-core/src/updater.rs` must pass `cargo test --test update_swap`, which runs the real install step over a running exe. The install needs only the signed manifest (hash, size, version = tag) and an intact signature; the program's own version resource is not read (doing so broke updates in 1.9.2 to 1.9.4).

The private keys belong to the public keys in `updater::UPDATE_KEYS`; they never go into the repository.

The installer (2.0) is part of `winblast0.exe`; there is no separate setup file to build. It installs only a file signed with `updater::RELEASE_SIGNER_THUMBPRINT` whose version resource matches the program's version, so sign the release (step 1) before testing *Install*. The installed copy updates itself like the portable one (the updater swaps the running file); at its next start it writes the new version and size into the uninstall entry. Any change to `tools/installer.rs` or `core/install.rs` runs `cargo test --test installer_sandbox --test update_swap`, and `vm_installer` in the VM.

Install and uninstall are system changes outside the undo ledger: Install adds the copy, the Start menu shortcut and `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\WinBlast0`; Uninstall removes exactly these, plus every account's start-up task. Files in use are moved to TEMP and deleted at the next restart (`MoveFileExW(MOVEFILE_DELAY_UNTIL_REBOOT)`); Install refuses while the program folder itself waits for that restart.

---

## ➕ Adding a New Declarative Tweak

All tweaks are defined declaratively in TOML files under `assets/rules/`. A tweak definition requires:

```toml
[[tweaks]]
id = "custom_tweak_identifier"
title = "Disable Unwanted Feature"
category = "OS Settings"
description = "Disables background data indexing to reduce idle CPU cycles."
easy_mode_included = false

[tweaks.os_req]
min_build = 19041
editions = ["Home", "Pro", "Enterprise", "Education"]

[tweaks.valuation]
stability_risk = "Safe"          # Safe, Low, Moderate, High, Extreme
performance_gain = 1             # 0-5
privacy_gain = 0
reversibility = "Instant"        # Instant, RequiresLogoff, RequiresReboot
broken_features = []

[[tweaks.actions]]
type = "RegistryDword"
hive = "HKLM"
path = "SOFTWARE\\Policies\\Microsoft\\Windows\\Example"
name = "DisableFeature"
optimized_value = 1
default_value = 0
```

### Checklist for Adding Tweaks:
1. **Catalog Integrity**: Ensure `id` is unique and matches UUID format or snake_case format.
2. **Build Guards**: Specify `min_build` or `max_build` if the tweak is exclusive to Windows 10 or Windows 11.
3. **Vendor Guards**: For GPU tweaks, specify `gpu_vendor = "NVIDIA"` (or `"AMD"`, `"Intel"`).
4. **Localization**: The English title, description and `broken_features` are in the rule itself. In each of the other seven language files (`assets/i18n/tr.toml`, `de`, `fr`, `es`, `ru`, `zh`, `ja`) add the tweak id under `[tweak_title]`, `[tweak_desc]` and, if it breaks features, `[tweak_broken]` (a list, same length as in the rule); add its plain explanation to `[explain]` in all eight files including `en.toml`, and its heat/fan/speed estimate to `assets/explain/impact.json`. No Rust code changes. `cargo test --test i18n_files` lists every missing or stale key.
5. **Validation**: Run `cargo test --test tweak_sandbox_e2e` to verify parsing and execution in the sandbox.

### Texts and languages

All translated texts are in one TOML file per language: `assets/i18n/en.toml`, `tr`, `de`, `fr`, `es`, `ru`, `zh`, `ja`. `en.toml` lists the sections at its top (`[ui]`, `[view]`, `[extra]`, `[status]`, `[scan_detail]`, the tweak, category and Windows settings sections, `[explain]`, ...). The files are embedded with `include_str!` and each is parsed on first use (`crates/winblast-core/src/lang_files.rs`); a key a language lacks is shown in English. The Rust code keeps only the keys: the `TextKey` and `ViewTextKey` enums (looked up by variant name), the `extra` key strings, and the section/key pairs in `status_i18n.rs`. Translators edit only the `.toml` files; keep `{0}` / `{}` placeholders as they are. `cargo test --test i18n_files` fails on a key a language misses and on a key no code knows; `font_coverage` and `glyph_coverage` scan the files for characters the embedded fonts lack. A retired tweak keeps its texts (the undo history names it) and is listed in `tweak_i18n::RETIRED_TWEAK_IDS`.

---

## 🛡️ Coding & Safety Guidelines

- **No Console Flashing**: Never spawn naked `std::process::Command` calls. Always use `SilentCommand` with `CREATE_NO_WINDOW` (`0x08000000`).
- **Command Injection Prevention**: Always escape and quote parameters passed to PowerShell or shell commands. Never interpolate unvalidated user or network inputs into execution strings; parse network targets with `std::net::IpAddr` before dispatching.
- **Strict Pointer Provenance & Safe Win32 FFI**: Use `MaybeUninit::zeroed()` for C structs; avoid uninitialized field mutations or unsound enum transmutes. Always wrap OS handles (`HANDLE`, `SC_HANDLE`, COM pointers) with RAII drop guards.
- **Graceful UAC Cancellation**: When calling `ShellExecuteW(..., "runas", ...)`, verify return codes (> 32); never terminate the application abruptly if the user cancels UAC consent.
- **Transactional Rollback**: Ensure every action implements a valid revert path recorded in `StateLedger`.
- **Windows bindings**: Keep `windows = "0.62"`; upgrading it is a task of its own, since many signatures change between releases.
- **String Hygiene**: Avoid hardcoding UI strings. Use `TextKey` and `s.tr()` or `s.tweak_title()`.
- **Thread Safety**: Never block the Slint UI thread with heavy I/O or network calls. Dispatch via `spawn_guarded_worker`.
