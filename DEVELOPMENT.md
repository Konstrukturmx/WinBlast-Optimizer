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
| `ui/` | Slint markup: `shell/` (top bar, sidebar, status bar, search, first start), `views/` (one file per page or tab), `components/`, `stores/` (globals such as `nav.slint`), `tokens/` (theme), `fonts/` (embedded Inter and JetBrains Mono) |
| `src/ui_slint/` | The bridge between Slint and `AppState`: `bridge.rs` (UI tick, settings, screenshot tour), `shell.rs`, `views/<page>.rs` binders, `i18n.rs` |
| `src/app.rs` | `AppState`, navigation (`ActiveView`, 25 views on 8 pages; `src/app_pages.rs` says which view is a tab of which page, `src/app_first_start.rs` holds the questions of the first start) and worker events |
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
| `assets/catalog/*.toml` | The catalog (catalog 2.0): 216 tweak entries (`toggle`) and 176 Windows settings (`choice`, `power`), built into the exe; format below |
| `crates/winblast-text/` | The text engine: outlines and hinting (skrifa), exact-area rasterizer, contrast curve, pixel placement, atlas packer. `cargo test -p winblast-text` |
| `vendor/i-slint-renderer-femtovg/` | Slint 1.19 GPU renderer, patched in via `[patch.crates-io]`; `winblast_glyphs.rs` routes text through the engine. See `vendor/README.md` before updating Slint |
| `crates/winblast-core/src/text_render.rs` | UI font catalog and text settings (Settings → Text); Chinese always uses the embedded Noto Sans SC |

### Rules that keep it honest
- **No invented values.** If a sensor or API can't be read, show N/A or *Requires admin*. Never derive or hard-code a reading.
- **Write-ahead.** Every system change goes through `begin_change → change → commit_change` in the ledger, with the exact prior value (`RegValuePrior` for registry values).
- **One mutation at a time.** Changes take the global `MUTATION_LOCK` (`mutation_guard()`).
- **External tools** are started with `SilentCommand`, which resolves them in System32 and enforces a timeout.

### Agent and pipe (2.0 two processes, foundation)

Today the whole program runs elevated, and that stays the default. 2.0 splits it: the window runs with normal rights, and a small elevated part, the **agent**, makes the machine changes. The foundation is in `src/agent/` (engine layer; `tests/layering.rs` keeps it free of window code).

- **Start.** `winblast0.exe agent` (routed in `src/main.rs` before the window; same signed exe). No window, no single-instance mutex. It refuses to run without administrator rights (exit code 2). It uses `RealBackend`, owns the undo ledger (`%ProgramData%\WinBlast0`) and runs every change through the same engine functions as the window: `apply_batch_with`, `undo_tweaks_by_id_with`, `undo_changes_by_id_with`, `reset_to_windows_default_with`, each under `mutation_guard()` and the ledger. It ends 60 s after the last window disconnected and no request came (`IDLE_EXIT`), or on a `Shutdown` request.
- **The window starts it** through UAC (`ShellExecuteExW`, verb `runas`, argument `agent`; `client::start_elevated`), **only from the installed copy** `C:\Program Files\WinBlast0\winblast0.exe` (`install::installed_exe`), only when only administrators can change that file (`trust::is_protected_program`) and only when the window itself is that copy (the agent serves only its own exe). A portable window in Downloads would otherwise hand the UAC prompt a file any program of the user could swap. Otherwise `AgentError::NotInstalled` before any prompt; the window says to turn on "Run at start-up" once (it installs the copy) and start WinBlast from there (`client::agent_exe`, tested with injected paths). A cancelled prompt is `AgentError::UacCancelled`, shown as a status text, not a crash. The window keeps one connection open while it runs (`client::with_agent`), so one prompt covers the session.
- **Pipe.** `\\.\pipe\WinBlast0-agent-<session id>`. First instance with `FILE_FLAG_FIRST_PIPE_INSTANCE` (a second agent, or anyone squatting the name first, makes the agent refuse to start); `PIPE_REJECT_REMOTE_CLIENTS`; byte mode. Security descriptor `D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x0012019b;;;<user SID>)S:(ML;;NW;;;ME)`: SYSTEM and Administrators full access; the session's user may read and write data but not create pipe instances; no Everyone or Authenticated Users; medium integrity label so the non-elevated window can write.
- **Messages.** 4-byte little-endian length, then JSON (`protocol.rs`, `PROTOCOL_VERSION` 2). The first message is read before the client is checked, so it must arrive within 5 s (`FIRST_MESSAGE_TIMEOUT`) and be at most 4 KiB (`MAX_FIRST_REQUEST`); later requests over 1 MiB are refused (`TooLarge`) and the connection closed; replies up to 8 MiB (a full scan is about 1/4 of that, checked by a test). The first message must be `Hello { protocol, program, language }`; protocol (`PROTOCOL_VERSION`) and program version (`CARGO_PKG_VERSION`) must match exactly, otherwise `VersionMismatch`. Requests: `Ping`, `Scan`, `ApplyTweaks { ids }`, `UndoTweaks { ids }`, `UndoChanges { ledger_ids }`, `ResetToDefault { ids }`, `Shutdown`. Replies: `Hello`, `Pong`, `ScanDone`, `Batch(BatchReport)`, `Undone { count, unrecorded }`, `ChangesUndone { count, skipped }`, `Reset { count }`, `Bye`, `Error { code, message }`. **Requests name things, never paths**: tweak ids must be in the embedded catalog (else `UnknownTweak`, nothing changed, not even the known ids of the same request), and the agent looks up the registry paths, services and tasks itself. At most 2048 ids per request. Engine errors come back in the window's language.
- **Who may connect** (`checks.rs`, decided on every connection before anything in it is acted on): `GetNamedPipeClientProcessId` → the process opened with `PROCESS_QUERY_LIMITED_INFORMATION` → `QueryFullProcessImageNameW` must be the agent's own exe (canonicalised, case-insensitive); `GetNamedPipeClientSessionId` must be the agent's session; the client token's user (read by `ImpersonateNamedPipeClient` at identification level, after the first message was read, as Windows requires) must be the session's user, and that token must carry the Administrators group (enabled or deny-only): a standard user who had an administrator type a password into the UAC prompt gets `NotAdministrator`, not the agent. If `RevertToSelf` after reading the token fails, the agent aborts (the thread would go on as the client). The session's user is the owner of the desktop shell (with Administrator Protection the agent runs under a separate hidden account, so its own token is not the user); without a shell the agent's own user. A refused client gets `NotAllowed` and is disconnected; the refusal is logged.
- **What the client check means: "same user, same session", not "our code".** Any program the user runs can start the installed exe, inject into a running window or attach a debugger to it, and then talk to the agent. So the agent must not do anything that the user's own programs could not be allowed to ask for. Hence: **the agent never changes an Expert tweak** (`SecurityImpact::Weakens`, `is_expert()`): `ApplyTweaks`, `ResetToDefault`, `UndoTweaks` with such an id, and `UndoChanges` of a history row of one, are refused with `ExpertTweak` and nothing in the request is changed (undo and reset are refused too, because a sequence of them can turn a protection off again). The window does not send them (`route.rs`) and tells the user to restart WinBlast as administrator, where the single elevated process makes them after its own UAC prompt.
- **The window checks the agent too** (`client.rs`, `checks::check_server`, before anything is sent): `GetNamedPipeServerSessionId` must be the window's session; the pipe's owner (`GetSecurityInfo`, the window opens the pipe with `READ_CONTROL`) must be Administrators or SYSTEM, or the server process's token must be elevated, which a program without administrator rights cannot fake; when the server's exe can be read it must be the window's own. Otherwise `NotTheAgent` ("another program holds the helper's connection"), nothing is sent and no new UAC prompt is shown. The window opens the pipe with `SECURITY_IDENTIFICATION`, so a squatting server cannot act as the user. Tests use `AgentClient::connect_to_test_server`, which leaves out only the administrator part (the test server runs unelevated); a test shows that the real `connect` refuses that same unelevated server.
- **No connection can hold the agent.** Both ends use overlapped I/O with deadlines (`win::timed_io`; a timed-out operation is cancelled with `CancelIoEx` and waited for). Unchecked connections: first message within 5 s, at most 4 KiB, then disconnected; they do not count as connected windows, so they neither use up the 8 pipe instances for long nor stop the idle exit. Every reply must be taken within 60 s (`WRITE_TIMEOUT`). There is no `FlushFileBuffers`: after a last reply (a refusal) the agent waits at most 2 s for the window to close its end, then disconnects. A checked window may wait between requests without limit (it keeps the agent while the window runs); that wait and the wait for new clients end when the agent stops.
- **Window switch.** Settings → "Run the window without administrator rights (test)" (`agent_window`, off by default). When it is on and the window is not elevated, `apply_selected` (apply and Off), undo of a history row and "Windows default" go through the agent; scans stay in the window (read-only). WinBlast's manifest still asks for administrator rights (`highestAvailable`), so to try it start the window with `set __COMPAT_LAYER=RunAsInvoker` before `winblast0.exe`.
- **Still single-process** (everything else, unchanged): Instant mode, thermal and fan modes, Calibrate, the cleaner, AppX, WinGet, startup items, repair, network, DNS, the settings catalog (wintune), restore points, profiles, the installer and the updater all run in the window process and need it elevated. The window reads the undo history from the shared ledger file directly.

**Per-user writes and Administrator Protection.** With Windows' Administrator Protection (or when another administrator's password was typed into the prompt) the elevated agent runs under another account, so `HKCU` in the agent is that account's hive, not the signed-in user's. `TweakAction::write_scope()` / `TweakDefinition::write_scope()` and `per_user_only()` (core `risk.rs`) classify the catalog: **47 tweaks write only the user's settings (HKCU), 153 only the machine's, 15 both** (fallback actions counted; test `catalog_write_scopes_are_counted`). The agent's `Hello` reply says `same_profile` (its own token user = the session's user). Routing (`agent::route`, used by `app.rs` for apply, Off and "Windows default"):
1. Same profile (classic UAC, the usual case): everything but Expert tweaks goes to the agent; one protected `%ProgramData%` ledger, as before.
2. Another profile: machine-only tweaks go to the agent. Per-user-only tweaks are made by the window itself (it runs as the user, no elevation needed) through the same engine, recorded with the exact prior values in a per-user ledger `%LOCALAPPDATA%\WinBlast0\winblast0_user_ledger.db` (`data_dir::user_ledger_path`). A per-user row can only ever restore the user's own settings, so a ledger the user can write is safe for it; the agent never reads that file. **Mixed tweaks are refused** (window text `AgentErrOtherProfile`): neither process can write both halves to the right place; the user restarts WinBlast as administrator for them.
3. The agent enforces the same on its side: under another profile it refuses (`OtherProfile`) every per-user or mixed tweak, and every history row that is not a machine-only catalog tweak.
4. A request with any Expert id or refused mixed id changes nothing at all; the window names the tweaks.
Not done yet: the history view shows only the shared ledger, so per-user rows made under another profile are undone with "Off" on the tweak, not from the history list (merging both ledgers by time is the next step); splitting mixed tweaks per action. Neither path is tested on a machine with Administrator Protection on (the VM runs classic UAC).

Tests: `tests/agent_pipe.rs` (server on a test pipe name with `SandboxEnv`, client in the test: handshake, version mismatch, missing hello, oversized messages and an oversized first message, unknown ids, apply → read back → undo byte for byte, undo by history row, reset, the mutation lock serialising requests and two concurrent windows, refusal of another exe, session or user, one agent per name, Shutdown and idle exit, idle unchecked connections not keeping the agent, eight silent or half-sent connections dropped while a real window still gets in, Expert tweaks refused, the real `connect` refusing an unelevated server, per-user tweaks under another profile made by the window in its own ledger and undone byte for byte, scan reply size), unit tests in `src/agent/*` (client and server decisions, the Administrators check, deadlines and stop on reads and waits, the thread no longer impersonating after reading the client token, an abort on a failed `RevertToSelf`, the installed-copy rule, routing), and `tests/vm_agent.rs` (`--features vm-tests`, VM only: the real agent elevated, a window with the user's normal UAC token applying and undoing a tweak through it and having an Expert tweak refused, a copy of the exe under another name refused, a pipe name taken by an unelevated program not trusted by the window, the agent refusing to start without admin rights).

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
| `catalog_2` | Catalog 2.0: every `assets/catalog` file parses strictly and is compiled in; every tweak and setting equals its 1.x copy in `tests/fixtures/catalog_1x` field by field; a broken real file is rejected with file and line; prints the source coverage (`-- --nocapture`) |
| `tweak_sandbox_e2e` | Apply → scan → re-apply → undo for all 216 tweaks, checked byte-for-byte |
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
| `first_start` | The questions of the first start: shown once, nothing changes before Apply, exactly the previewed tweaks are applied |
| `keyboard_path` | Scan, choose, preview, apply and undo with key events only; every focused control has a ring and a name for screen readers |
| `installer_sandbox` | Install and uninstall of WinBlast itself (`tools/installer.rs`) in the sandbox: uninstall entry, idempotence, exact removal, unsigned file refused, undo-all first, keep or delete data |
| `vm_installer` | **VM only**: the same against real Program Files, HKLM, the Start menu and Task Scheduler, and the installed copy uninstalling itself (`uninstall /quiet`) |

`scripts/run_vm_wintune.ps1` runs every program in `target\vm` in the VM. `winblast0.exe` there must be the **release** build, and signed for `vm_autostart_desktop_newer_copy_takes_the_task` (unsigned: that test is left out and the log says so); `winblast0_old.exe` is an older release. `scripts/run_vm_update.ps1` tests the in-app update in the VM: the last release (`-Old`, a folder) downloads and installs the new signed one (`-New`, exe plus manifest) through its own buttons, from a release server that exists only inside the VM. Run it before every release; never together with the other script. `vm_agent` runs in the desktop part because it needs the signed-in user's token. The `TESTED_ON <build>: <ids>` lines list the entries the run applied, read back and undid; only those may get the build in `tested_on`.

### Screenshots
`WINBLAST_SCREENSHOT_DIR=<dir>` makes the app open each view, wait for its read-only data and save it as a BMP, then quit. `WINBLAST_SCREENSHOT_VIEWS=dashboard,matrix,…` picks views; `WINBLAST_SCREENSHOT_WAIT=8` sets the wait in seconds. `WINBLAST_SCREENSHOT_HOVER=x,y` parks the pointer (logical px) to capture hover states; `WINBLAST_TEXT_RENDER=sharp|crisp|smooth|classic`, `WINBLAST_UI_FONT=<family>` and `WINBLAST_SETTINGS_PATH=<file>` change the text settings, font or language for one run without touching the saved settings. The tour only navigates and moves the pointer; it never presses a button.

The pictures in `docs/screenshots/` are from the signed 2.0.0 exe (2026-12-24), scaled to 1600 px wide. **Run as administrator, a release build does its normal launch work during the tour:** if "Run at start-up" is on and its copy in Program Files is older, that copy is replaced by the running version. `render_all_views` in `tests/ui_render_preview.rs` draws every view with sandbox data for a quick look (not for the README: its numbers are made up).

---

## 📦 Making a release

1. `cargo build --release`, then `scripts/sign_binary.ps1 -Thumbprint … -Target …`.
2. After signing (it changes the file): `cargo run --example update_manifest -- sign <private key file> <winblast0.exe> <version> <output folder>`. From 1.9.2 on, WinBlast0 installs an update only with this `winblast0-update.json`.
3. Check both together: `WINBLAST_SIGNED_EXE=<exe> cargo test --workspace --lib -- the_built_release_passes --ignored`. It must say `1 passed`: the test is in the core crate, so without `--workspace` nothing runs and it still looks green.
4. Attach exactly one `.exe` (1.9.1 and older install the first one they find), `winblast0-update.json`, the source zip and the `.sha256` files.
5. Download `winblast0.exe` and `winblast0-update.json` from `releases/latest/download/` into one folder and run step 3 on that copy.

The updater is priority 1: a broken updater strands users on the broken version. Any change to `crates/winblast-core/src/updater.rs` must pass `cargo test --test update_swap`, which runs the real install step over a running exe. The install needs only the signed manifest (hash, size, version = tag) and an intact signature; the program's own version resource is not read (doing so broke updates in 1.9.2 to 1.9.4).

The private keys belong to the public keys in `updater::UPDATE_KEYS`; they never go into the repository.

The installer (2.0) is part of `winblast0.exe`; there is no separate setup file to build. It installs only a file signed with `updater::RELEASE_SIGNER_THUMBPRINT` whose version resource matches the program's version, so sign the release (step 1) before testing *Install*. The installed copy updates itself like the portable one (the updater swaps the running file); at its next start it writes the new version and size into the uninstall entry. Any change to `tools/installer.rs` or `core/install.rs` runs `cargo test --test installer_sandbox --test update_swap`, and `vm_installer` in the VM.

Install and uninstall are system changes outside the undo ledger: Install adds the copy, the Start menu shortcut and `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\WinBlast0`; Uninstall removes exactly these, plus every account's start-up task. Files in use are moved to TEMP and deleted at the next restart (`MoveFileExW(MOVEFILE_DELAY_UNTIL_REBOOT)`); Install refuses while the program folder itself waits for that restart.

---

## ➕ The catalog: tweaks and Windows settings

Every tweak and every Windows setting is an `[[entry]]` in a TOML file under `assets/catalog/` (catalog 2.0, loader `crates/winblast-core/src/catalog.rs`). The files are compiled into the exe; the loader maps each entry onto the types the program uses (`TweakDefinition` for a toggle, `SettingDefinition` for a choice or power setting), so the scanner, executor, undo history and window do not see the file format. Tweak files keep their 1.x names (`privacy.toml`, `system_deep_opt.toml`, ...); the Windows settings pages are `settings_<page>.toml`, and `settings_members.toml` holds the single switches of bundled tweaks.

An entry has three kinds:

| `kind` | Is | Fields of its own |
|---|---|---|
| `toggle` | a tweak: on writes the optimized values, off the Windows defaults | `category`, `sub_category`, `easy_mode_included`, `gpu_vendor`, `prerequisites`, `conflicts_with`, `fallbacks`, `[entry.os_req]`, `[entry.valuation]`, `[[entry.actions]]` |
| `choice` | a Windows setting with two or more options | `page`, `group`, `default`, `recommended`, `risk`, `warning`, `restart`, `requires`, `exclusive`, `read_only`, `local_only`, `open`, `member_of`, `policies`, `impact`, `[[entry.options]]` with `[[entry.options.ops]]` |
| `power` | a power plan value (plugged in / on battery) | as `choice`, but `[entry.power]` instead of options and no `default` |

Fields every entry has:

- `id`: unique across the whole catalog and never changed or reused (the undo history and the language files refer to it).
- `kind`, `title`, `description` (English; the other languages are in `assets/i18n`), `unattend_safe` (may be left out: false).
- `source`: where the keys and values are documented: `https://` links, `.admx` file names, or `docs/*.md` documents. **Never invent a link**: leave it `[]` when nothing names one. `cargo test --test catalog_2 -- --nocapture` prints how many entries have none.
- `tested_on`: Windows builds on which apply, check and undo were run on a real Windows (rising, each once). `[]` means only the sandbox has run it; the window then says "Not tested on a real Windows yet". Add a build only when a VM run that applied and undid this entry is recorded in `CHANGELOG.md`.
- `security`: `"None"`, or `"Weakens"` when it turns off or weakens a protection. A `Weakens` toggle is an Expert tweak: never in presets, Easy mode, "select all" or Auto-Tune, and listed only with the Expert area on. A setting is `Weakens` exactly when it or one of its options has `risk = "security"` (the loader checks both agree): such a choice needs a confirm dialog and bulk actions skip it.

The Windows default is always written out. A toggle's actions carry it (`default_value`, `default_start_type`, `default_ac`/`default_dc`, ...; `"__ABSENT__"` with `absent_is_default` for a string value Windows does not have). A choice names it in `default`: the option Windows uses, or `"unknown"`. A power setting's default comes from Windows itself. Stability is `valuation.stability_risk` (toggle) or `risk` (setting), apart from `security`; whether and how it is undone is `valuation.reversibility` (toggle) or `restart` (setting); what it breaks is `valuation.broken_features` (toggle) or `warning` (setting).

```toml
[[entry]]
id = "custom_tweak_identifier"
kind = "toggle"
source = ["docs/winhance-parity-plan.md"]
tested_on = []
security = "None"
title = "Disable Unwanted Feature"
category = "OS Settings"
description = "Disables background data indexing to reduce idle CPU cycles."
easy_mode_included = false

[entry.os_req]
min_build = 19041
editions = ["Home", "Pro", "Enterprise", "Education"]

[entry.valuation]
stability_risk = "Safe"          # Safe, Low, Moderate, High, Extreme
performance_gain = 1             # 0-5
privacy_gain = 0
reversibility = "Instant"        # Instant, RequiresLogoff, RequiresReboot, RequiresPackageReinstall
broken_features = []

[[entry.actions]]
type = "RegistryDword"
hive = "HKLM"
path = "SOFTWARE\\Policies\\Microsoft\\Windows\\Example"
name = "DisableFeature"
optimized_value = 1
default_value = 0
```

```toml
[[entry]]
id = "custom_choice"
kind = "choice"
default = "on"                   # the option Windows uses, or "unknown"
source = []
tested_on = []
security = "None"
title = "Example choice"
description = "What the setting does."
page = "privacy"                 # update, power, privacy, notify, sound, gaming
group = "example"

[[entry.options]]
id = "on"
title = "On"
[[entry.options.ops]]
type = "dword"
key = 'HKCU\Software\Example'
name = "Value"
value = 1

[[entry.options]]
id = "off"
title = "Off"
[[entry.options.ops]]
type = "dword"
key = 'HKCU\Software\Example'
name = "Value"
value = 0
```

**Strict.** Unknown fields, a field of the wrong kind, a missing required field or a value of the wrong type reject the file. `cargo build` checks the TOML syntax of every catalog file (`build.rs`) and stops at the file and line; the catalog tests (`cargo test --test catalog_2`, also `-p winblast-core catalog`) check everything else and name the file and line too. `tests/fixtures/catalog_1x/` keeps the 1.x files (`assets/rules`, `assets/wintune`) as they were before the move; `catalog_2` compares every tweak and setting field by field with them, so a conversion mistake cannot change what the program writes.

### Checklist for adding or changing a tweak
1. **Catalog Integrity**: `id` is unique in the whole catalog, snake_case, and never reused. A retired tweak keeps its texts for the undo history.
2. **Build Guards**: Specify `min_build` or `max_build` if the tweak is exclusive to Windows 10 or Windows 11.
3. **Vendor Guards**: For GPU tweaks, specify `gpu_vendor = "NVIDIA"` (or `"AMD"`, `"Intel"`).
4. **Ratings**: honest `valuation` (stability, gains, reversibility, broken features) and `security`; `source` only from a real document, `tested_on` only from a recorded VM run.
5. **Localization**: The English title, description and `broken_features` are in the entry itself. In each of the other seven language files (`assets/i18n/tr.toml`, `de`, `fr`, `es`, `ru`, `zh`, `ja`) add the tweak id under `[tweak_title]`, `[tweak_desc]` and, if it breaks features, `[tweak_broken]` (a list, same length as in the entry); add its plain explanation to `[explain]` in all eight files including `en.toml`, and its heat/fan/speed estimate to `assets/explain/impact.json`. No Rust code changes. `cargo test --test i18n_files` lists every missing or stale key.
6. **Validation**: Run `cargo test --test catalog_2 --test tweak_sandbox_e2e` (parse, then apply, scan, re-apply and undo byte for byte in the sandbox).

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
