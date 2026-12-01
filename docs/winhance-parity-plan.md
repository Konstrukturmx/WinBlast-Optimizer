# Plan: close the Winhance Optimize gaps (proposed for v1.8.0)

Source: [winhance-gap-list.md](winhance-gap-list.md). Written 2026-11-30 against v1.7.2 (1c16d58).
Goal: all 116 missing settings (95 settings, 21 services) and all 29 partial items, plus the 3 structural gaps. Every ID below is one Winhance setting.

Sizes: S = under half a day, M = about 1 day, L = 2 to 4 days. Rough estimates.

---

## 1. Decisions

| # | Decision | Why |
|---|---|---|
| D1 | New **settings catalog** (`assets/wintune/*.toml`) beside the tweak catalog. All new items are settings, not tweaks. | Tweaks are on/off. Most gaps are choices or numbers, and personal preferences must not be picked up by Easy Mode or Select All. The 230 tweaks stay as they are. |
| D2 | Choosing an option builds a temporary `TweakDefinition` with id `setting:<id>` and runs it through `apply_tweak_with`. | Reuses write-ahead ledger, exact-type undo, mutation lock, partial-failure rollback and `SandboxEnv`. |
| D3 | If the live state matches no option, show **Custom**. Never guess. | AGENTS.md rule 2. |
| D4 | Power choices, ranges and units come from Windows (powrprof), not from hard-coded lists. Settings the PC does not have are hidden. | Correct per PC and localized by Windows. |
| D5 | The power editor never widens a setting's min/max and never leaves hidden settings unhidden. | `write_power_setting_index` does both today without a ledger row. |
| D6 | One switch to apply recommendations, per page. It skips anything marked `expert` or `security`. | Safe bulk action. |
| D7 | Use Microsoft's documented policy key where one exists; do not copy undocumented keys. | See section 2. |
| D8 | No automatic downgrade of security. UAC, Smart App Control, execution policy, update pause/disable and VBS need a confirm dialog naming the consequence. | Harm is easy to cause and hard to notice. |

## 2. Partials already resolved by checking Windows

Checked in `C:\Windows\PolicyDefinitions` on this PC (build 26300):

| IDs | Result | Action |
|---|---|---|
| P-PS8..P-PS12 Paint AI | `WindowsCopilot.admx` defines DisableCocreator and DisableImageCreator under `Software\Microsoft\Windows\CurrentVersion\Policies\Paint`, which is WinBlast's key, and also lists DisableGenerativeFill. DisableGenerativeErase and DisableRemoveBackground are not in it. | Keep WinBlast's key. Check all 5 in Paint on the VM; the last two may have no effect. |
| P-PS7 Copilot key | `WindowsCopilot.admx` defines it as a user policy under `SOFTWARE\Policies\Microsoft\Windows\CopilotKey`, as WinBlast does. | Keep. |
| P-PS2 Wi-Fi Sense | `wlansvc.admx` defines AutoConnectAllowedOEM, which WinBlast writes. Winhance writes MDM defaults under `PolicyManager\default`. | Keep; do not write `PolicyManager\default`. |
| P-PS1 WPBT | Fixed, uncommitted in the working tree with a test. | Phase 0. |

PS-6: Windows documents `DisableLockWorkstation` under `HKCU\...\Policies\System` (`CtrlAltDel.admx`), not Winhance's HKLM Winlogon key. Use the documented key.
PS-10: DisableGetStarted (`CloudContent.admx`) and GP-5: AllowAutomaticAppArchiving (`AppxPackageManager.admx`) are confirmed as documented.

---

**Gate for every phase:** all suites green, `cargo check --all-targets` and clippy `-D warnings` clean, `/graphify` synced, its own commit, nothing pushed.

## 3. Phase 0: clean baseline (S)

- [x] Review the uncommitted fixes: `disable_wpbt_execution` (P-PS1), `enable_windowed_game_optimizations`, two tests, CHANGELOG
- [x] Full suites, clippy `-D warnings`, then commit those alone
- [x] Commit the gap list and this plan

**Done when:** tree is clean and everything is green.

## 4. Phase 1: settings engine (L)

The code name is **wintune**, because `settings` already means WinBlast's own preferences. The page title users see is chosen in Phase 2.

New files: `src/core/wintune_catalog.rs` (schema, loader, validation), `src/scanner/wintune_scanner.rs` (state), `src/executor/wintune_engine.rs` (apply, undo), `tests/wintune_sandbox_e2e.rs`.

```toml
[[settings]]
id = "wu_metered_download"
title = "..."                   # English; 8 languages in Phase 2
text = "..."
page = "update"                 # update | power | privacy | notify | sound | gaming
group = "behavior"
kind = "choice"                 # choice | power
risk = "normal"                 # normal | expert | security (both need `warning`)
restart = "none"                # none | explorer | signout | reboot
requires = { builds = [{ min = 26100, max = 26100 }, { min = 26300 }] } # also editions, battery, lid, gpu
default = "off"
recommended = "off"
exclusive = false               # true: an option removes the values only other options set

[[settings.options]]
id = "off"
title = "Off"
[[settings.options.ops]]        # dword | text | absent | entry | bit | service | task
type = "dword"
key = "HKLM\\SOFTWARE\\Microsoft\\WindowsUpdate\\UX\\Settings"
name = "AllowAutoWindowsUpdateDownloadOverMeteredNetwork"
value = 0
flags = { absent_ok = true }    # also write_only, only_if_key_exists
```

- [x] Schema, loader with `include_str!`, validation: unique ids; default and recommended exist; no two options indistinguishable; no HKCR; paths pass `validate_registry_mutation_path`
- [x] Option matcher: all checks match = that option; none = Custom; more than one = catalog error. Per-check `absent_ok` and `write_only` (written but not read)
- [x] `apply_setting(id, option | number | ac/dc)` and `undo_setting(id)`. Undo rolls back every open row, so several changes in a row return to the original
- [x] Build gates as a list of ranges, e.g. 26100, 26200, 26300+ (PS-8, PS-9). `OsRequirement` today has only one min and one max
- [x] `only_if_key_exists` on an action (CPSS mirrors P-PS3..5); no existing `TweakAction` can express it
- [x] Per-monitor placeholder in `reg_resolve_paths` (GP-13): only connected monitors, one ledger row each
- [x] Read back after every write; access denied or a silently reverted value is reported as failed, never shown as applied
- [x] `RegistryDelete` as a reset that leaves a missing value missing
- [x] **Shared target guard.** A setting and a tweak can touch the same value. Before undoing a row, look for a newer open row on the same target from another owner. If found, refuse and name it. Today rollback has no such check
- [x] **Policy awareness.** If a policy overrides the user value, show "Managed by policy" and which one
- [x] **Elevated as another user.** No check was found for this; HKCU would then be the admin's profile. Compare the process SID with the interactive session user; if different, disable HKCU settings with an explanation
- [x] Ledger titles and "Undo" rows for `setting:*` ids, including ids removed from a later catalog
- [x] Presets: carry `setting id -> option` in `parameter_overrides` of WBP1; old packages still load; unknown ids are listed, not dropped. Profiles likewise
- [x] Windows Setup file: `unattend_safe` per setting, default false

**As built (differs from the first draft):** operations have their own compact form instead of raw `TweakAction`s, so a typo in the catalog is an error. Kind "number" was dropped: every gap is a choice or a power value. The catalog holds two pilot settings (WU-7, PW-1); the app does not show settings yet, and profiles and presets can carry them but the buttons are wired in Phase 2. `P-PS3..5` use the new `only_if_key_exists` in Phase 5. Two monitors of the same model cannot be told apart by store name, so both stores are written. Service tab, thermal and parking rows are covered by the shared target guard only where they use the same ledger kinds; thermal and parking are handled in Phase 4.

**Tests:** every option of every setting in `SandboxEnv`: apply, scan shows that option, undo is byte-exact, including absent values and foreign types. Property test for any sequence of options then undo. Shared target guard. Failure halfway restores everything.

## 5. Phase 2: page, components, languages (L)

- [x] `ActiveView::WinTune` with tabs Update, Power, Privacy & Security, Notifications, Sound, Gaming & Performance: `ui/views/wintune.slint`, `ui/stores/wintune.slint`, `src/ui_slint/views/wintune.rs`. Update `ALL_VIEWS` (28 to 29), navigation, search and nav label tests
- [x] `WbSelect` (dropdown: keyboard, screen reader, popup kept on screen) and `WbNumber` (range, step, unit). Neither exists today
- [x] Row: title, plain explanation, control, current state, default, recommended, restart badge, risk badge, Undo, "show what is written"
- [x] Heat / fan / speed impact dots for power, graphics and service settings, as estimates like the tweaks; other settings show none. The missing-string test covers explanations, and a test requires dots for those three groups
- [x] Virtualized list, search, filters: changed by me / differs from recommended / needs restart
- [x] Confirm dialog for `security` and `expert`
- [x] Follow the layout rule; no glyphs missing from the embedded fonts
- [x] `assets/wintune/i18n.json`: title, explanation, option labels, warnings in 8 languages. A test fails on any missing string
- [x] Coverage tests for new glyphs and layout at narrow width

- [x] Profile export and import use `export_profile_with_settings` / `import_profile_with_settings`; `apply_imported` shows applied, failed and unknown ids
- [x] Preset packages carry settings (`set_settings` / `settings`); the dry run and the diff preview cover them (today they ignore settings)
- [x] Windows Setup tab includes `unattend_tweaks`
- [x] Localize the engine's messages (refused undo, managed by policy, other user, value not kept)

**As built:** the page is "Windows settings" in the Optimization group. Pilots: WU-7 (choice), PW-1 and PW-2 (time lists), PW-5 (list from Windows), PW-13 (number, expert, confirm dialog). Every row is a setting, so "kind number" is a power setting with a range. `WbNumber` writes nothing until Enter or Set. The list keeps its option models between refreshes, so an open dropdown is not closed by the page's own refresh. Bulk "Apply recommended" skips expert and security settings. An imported profile's settings wait for a decision on the page and name risky and unknown ones. Names of list entries, units and power plans come from Windows, in the Windows language. Impact dots are shown for power, graphics and service settings that have a recommendation. Preset packages are still not used by any screen (as before), but their dry run now covers settings. No shipped setting is `unattend_safe` yet, so the Setup file is unchanged until later phases mark some.

**Done when:** one pilot setting per kind (choice, number, power) works end to end.

## 6. Phase 3: Windows Update (M)

First (the engine today has risk per setting only):
- [x] Rebuild `NotoSansSC-UI.ttf` from the Noto Sans SC source (download needs the user's OK): the subset has only characters the app already used, so most new Chinese and Japanese texts fail the font test. Phase 2 worked around it by rewording; afterwards restore 従量制課金接続 (Windows' own term) in WU-7
- [x] `risk` and `warning` per option, with the setting's as the fallback; validation, translations, confirm dialog and row badge use them. Needed by WU-1 (Paused, Disabled), WU-5 (none), GP-4, GP-9: choosing "Normal" must not warn, "Disabled" must
- [x] Profile import applies normal values in bulk; each expert or security value goes through its own confirmation or is left for the user. Today one confirmation covers all of them

UX = `HKLM\SOFTWARE\Microsoft\WindowsUpdate\UX\Settings`, POL = `HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate`. "del" = remove the value.

| ID | Setting | Values |
|---|---|---|
| WU-1 | Update policy | See below |
| WU-2 | Latest updates early | UX IsContinuousInnovationOptedIn: on 1 or absent (default), off 0 (rec.) |
| WU-3 | Other Microsoft products | UX AllowMUUpdateService: on 1, off 0 or absent (default, rec.) |
| WU-4 | Get me up to date | UX IsExpedited: on 1, off 0 or absent (default, rec.) |
| WU-5 | Update notifications | POL SetUpdateNotificationLevel / UpdateNotificationLevel: all = del (rec.); all but restart = 1/1; none = 1/2 (security confirm). Also NoUpdateNotificationsDuringActiveHours: del for all, 0 otherwise |
| WU-6 | Restart notification | UX RestartNotificationsAllowed2: on 1, off 0 or absent (default). Recommend on, unlike Winhance: hiding restarts surprises users |
| WU-7 | Metered downloads | UX AllowAutoWindowsUpdateDownloadOverMeteredNetwork: on 1, off 0 or absent (default, rec.) |
| WU-8 | Driver co-installers | `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Device Installer` DisableCoInstallers: on = del (default), off 1 (rec.) |
| P-WU1 | Delivery Optimization | `HKLM\...\Policies\...\DeliveryOptimization` DODownloadMode: del / 1 LAN / 3 LAN+Internet / 0 no peers / 99 simple. Link to the existing tweak |

WU-1, in POL\AU unless noted. Every option first removes the values of the others:
- **Normal:** all removed (default)
- **Security only (rec.):** AUOptions 2; POL DeferFeatureUpdates 1, DeferFeatureUpdatesPeriodInDays 365, DeferQualityUpdates 1, DeferQualityUpdatesPeriodInDays 7
- **Notify only:** AUOptions 2
- **Paused:** NoAutoUpdate 1, AUOptions 1, NoAUShutdownOption 1, AlwaysAutoRebootAtScheduledTime 0, AutoInstallMinorUpdates 0, UseWUServer 0; UX Pause* and Paused* dates, PausedFeatureStatus 1, PausedQualityStatus 1, FlightSettingsMaxPauseDays. Let the user choose the end date; start = now, not a fixed 2025 date
- **Disabled:** NoAutoUpdate 1, AUOptions 1, UseWUServer 0. Security confirm: no security fixes, and Store installs may not finish. Also inspect what Winhance scripts beyond the registry before finalizing

- [x] Detect a real WSUS/MDM setup (WUServer, enrollment) and make WU-1 read-only there
- [x] Defer values: `WindowsUpdate.admx` defines DeferFeatureUpdates, DeferQualityUpdates and their periods under POL, so write those. Winhance's page does not say which of its three keys each value goes to; this PC has UX copies. Read UX copies only to detect state; write them only if the VM shows POL is not enough. BranchReadinessLevel belongs to preview builds in the ADMX, so do not write it
- [x] PauseFeatureUpdatesStartTime / PauseQualityUpdatesStartTime are documented under POL; the remaining Pause* and Paused* values are Settings-app state under UX and need VM proof. VM proof 2026-12-01: after a scan the update service copied the pause to its own `UpdatePolicy\Settings` (PausedFeatureStatus = PausedQualityStatus = 1), for 35 and 365 days. Update searches in the VM: while paused Windows hides the cumulative update (Defender definitions still come); after undo the next search offers it again. The service's own PausedQualityStatus stays 1 until that search, which is only a note, not the pause
- [x] Leave the user's TargetReleaseVersion, ExcludeWUDriversInQualityUpdate and other POL values untouched; "Normal" removes only the values WU-1 owns
- [x] Split `harden_windows_update_ux_and_store` into four settings as well (tweak stays). Its FlightSettingsMaxPauseDays overlaps WU-1; covered by the shared target guard
- [x] VM (2026-12-01, Windows 10 21H2 Enterprise Eval, 19044): all 35 options of the choice settings that apply there written, read back by reg.exe, undone byte-exact; the update agent (COM NotificationLevel) reports notify = 2, off = 1, everything else 4; pauses survive a real scan; with "security" Windows' own policy state shows 7 and 365 days of delay (`tests/vm_wintune.rs`, `scripts/run_vm_wintune.ps1`)
- [ ] **Not verified:** does the Settings page show our pause and let the user end it; does the policy act on Home; what does an absent IsContinuousInnovationOptedIn mean; anything on Windows 11

**As built, different from Winhance on purpose (WU-1):**
- Security option: only the documented POL deferrals. Winhance also sets AUOptions 2, which makes Windows ask before downloading, so security fixes would wait for the user.
- Pause: only the Settings app's own UX dates, start = now, 35 / 90 / 365 days, so Windows can end it. Winhance also sets NoAutoUpdate, which would stay on after the pause ends. No PausedFeature/QualityStatus or dates. All three pauses ask for confirmation.
- Off: only NoAutoUpdate 1, which is what the documented policy "Disabled" writes. No AUOptions 1 (not a documented value) or UseWUServer 0.
- Values Winhance left under UX (as on the dev PC) show as Custom. Choosing an option sets the two UX deferral periods that are in use to 0.
- Extra settings from the bundle tweak: wu_auto_restart, wu_drivers, wu_store_updates. FlightSettingsMaxPauseDays belongs to the long pauses only.
- "Not set" is its own state where the meaning of a missing value is unknown (wu_latest_early).
- Managed PCs: WUServer or MDM update policies lock the policy settings. A GPO that only sets AU values shows as Custom.
- `scripts/add_cjk_glyphs.py` appends missing glyphs to the Chinese font; the source font is in `target/fonts/` (not in git).

## 7. Phase 4: Power (L)

- [x] `read_power_setting_exact`: AC and DC as `Option`. Today a failed read copies the other side; the editor must not show an invented value
- [x] Enumerate with PowerEnumerate, PowerReadFriendlyName, PowerReadPossibleFriendlyName/Value, PowerReadValueMin/Max/Increment/UnitsSpecifier, PowerReadSettingAttributes. Catalog holds only GUID, group and recommended values
- [x] List settings: the stored value is the entry's index; the engine accepts only entries Windows lists, and refuses any value when Windows gives neither a list nor a range (done in Phase 2)
- [x] Gates: battery, lid and power buttons from system power capabilities; GPU settings only when the GUID exists
- [x] Editor with Plugged in and On battery columns (one column on desktops), for the active plan; shows the plan name
- [x] Hidden settings: read without unhiding; if a write needs unhiding, record Attributes in the ledger and restore on undo. Expert confirm
- [x] Plan factory value via PowerReadACDefaultIndex / DC; "Reset" hidden when Windows gives none
- [x] Sleep settings adapt to Modern Standby
- [x] Coordinate with Thermal modes, Parking and the Ultimate plan: when one of them owns a lever, show the owner and ask before overriding. Stop automatic mode from immediately undoing the user's choice

| IDs | Setting (GUID) |
|---|---|
| PW-1, PW-2 | Display off (3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e); hard disk off (6738e2c4-e8a5-4a42-b16a-e040e769756e) |
| PW-3, PW-4 | JavaScript timer (4c793e7d-a264-42e1-87d3-7a0d2f523ccd, only if present); slideshow (309dce9b-bef4-4119-9921-a851fb12f0f4) |
| PW-5 | Wi-Fi power saving (12bbebe6-58d6-4636-95bb-3217ef867c1a) |
| PW-6, PW-7 | Sleep after (29f6c1db-86da-48c5-9fdb-f2b67b1f44da); wake timers (bd3b718a-0680-4d9d-8ab2-e1d2b4ac806d) |
| PW-8, PW-9 | Hibernate after (9d7815a6-7ee4-497e-8888-515a05f02364); hybrid sleep (94ac6d29-73ce-41a6-809f-6363ba21b47e). Both need hibernation on |
| PW-10..12 | `HKLM\...\Explorer\FlyoutMenuSettings` ShowHibernateOption, ShowLockOption, ShowSleepOption (registry) |
| PW-13 | USB hub suspend timeout (0853a681-27c8-4100-a2fd-82013e970683, ms) |
| PW-14 | Intel graphics plan (3619c3f2-afb2-4afc-b0e9-e7fef372de36) |
| PW-15..17 | Power button (7648efa3-dd9c-4e3e-b566-50f929386280); sleep button (96996bc0-ad50-47ec-923b-6f41874dd9eb); lid (5ca83367-6e45-459f-a27b-476b1d01c936) |
| PW-18..20 | Decrease policy (40fbefc7-2e9d-4d25-a185-0cfd8574bac6); increase threshold (06cadf0e-64ed-448a-8927-ce7bf90eb35d); decrease threshold (12a0ab44-fe28-4fa9-b3bd-4b64f44960a6). Expert |
| PW-21..23 | Sharing media (03680956-93bc-4294-bba6-4e0f09bb717f); video bias (10778347-1370-4ee0-8bbd-33bdacaade49); playing video (34c7b99f-9a6d-4b3c-8dc7-b6693b78cef4) |
| PW-24..26 | Critical battery: notification (5dbb7c9f-38e9-40d2-9749-4f8a0e9f640f); action (637ea02f-bbcb-4015-8e2c-a1c7b9c0b546); level (9a66d8d7-4ff7-4ef9-b5a2-5a326ca2a469) |
| PW-27..29 | Low battery: notification (bcded951-187b-4d05-bccc-f7e51960c258); action (d8742dcb-3e6a-4b3c-b3fe-374623cdcf06); level (8183ba9a-e910-48da-8769-14ae6dc1170a) |
| PW-30 | Reserve level (f3c5027d-cd16-4930-aa6b-90db844a8f00). Validate critical <= reserve <= low |
| PW-31..33 | Energy Saver: level (e69653ca-cf7f-4f05-aa73-cb833fa90ad4); brightness (13d09884-f74e-474a-a852-b6bde8ad03a8); policy (5c5bb349-ad29-4ee2-9d0b-2b25270f7a81) |
| PW-34..36 | AMD slider (7ec1751b-60ed-4588-afb5-9819d3d77d90); ATI PowerPlay (191f65b5-d45c-4a4f-8aae-1ab8bfd980e6); switchable graphics (a1662ab2-9d34-4e53-ba8b-2639b9e20857) |
| P-PW1..11 | Same editor for min state, max state, cooling policy, boost mode, increase policy, EPP, parking min, parking max, PCIe ASPM, USB selective suspend, USB 3 link power |

Parking min/max in the editor call the existing `parking.rs` unit write, so P-core Class 1 stays in step.

**Tests:** sandbox with missing GUIDs, AC-only, out of range, plan switched between change and undo (undo targets the recorded scheme). VM: `powercfg /qh` read-back for each available setting.

**As built**
- All 47 (PW-1..36, P-PW1..11) are in `assets/wintune/power.toml`. On the dev PC 27 exist; the rest are gated or missing and hidden. Read values match `powercfg /qh`. VM (2026-12-01): 23 written on both sides, read back by `powercfg /qh`, undone, whole plan unchanged; 21 skipped (no sleep, battery, lid, button or vendor graphics there). **Not verified: those 21, hibernate and sleep menu entries, anything on a laptop, Intel/AMD/ATI graphics settings.**
- No unhiding: powrprof reads and writes hidden settings as they are, so nothing has to be recorded.
- No full enumeration: the catalog names the settings and Windows supplies names of entries, ranges, units and factory values. A value left in a plan for a setting Windows no longer describes counts as missing.
- Cooling modes: while a mode has recorded a lever on the active plan, the setting is locked with a note, instead of asking before overriding. Automatic mode therefore cannot fight the user. After Balanced it is free again. The modes may still undo tweaks below their levers.
- Core parking: class 0 and class 1 are written together as separate exact undo rows (not through the parking snapshot); processor settings do the same for their P-core variants. Parking-page, cooling and tweak rows are part of the shared target guard.
- "Also set by" names tweaks or pages that changed the same value. Factory values come from PowerReadAC/DCDefaultIndex with a "Use Windows default" button where known.
- Processor settings and the critical battery action ask for confirmation. Only Wi-Fi saving has a recommendation.

## 8. Phase 5: Privacy & Security (M)

| ID | Setting | Values |
|---|---|---|
| PS-1 | UAC level | `HKLM\...\Policies\System` ConsentPromptBehaviorAdmin / PromptOnSecureDesktop: credentials 1/1; always 2/1; default 5/1 (rec.); no dim 5/0; never 0/0. Security |
| PS-2 | Smart App Control | `HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy` VerifiedAndReputablePolicyState: 0 off, 1 on, 2 evaluation. Security, no recommendation. Warn that turning it off may not be reversible on some builds; offer only moves the VM proves work, otherwise open the Windows Security page |
| PS-3 | PowerShell execution policy | ShellIds\Microsoft.PowerShell ExecutionPolicy, CurrentUser and LocalMachine separately: not set / Restricted / AllSigned / RemoteSigned (rec.) / Unrestricted / Bypass. Show Group Policy override |
| PS-4 | App install source | `HKLM\...\CurrentVersion\Explorer` AicEnabled: Anywhere / Recommendations / PreferStore / StoreOnly. Security |
| PS-5 | Automatic Maintenance | `HKLM\...\Schedule\Maintenance` MaintenanceDisabled: on 0 or absent (default, rec.), off 1. Expert; say that Defender scans and disk trim may run less often |
| PS-6 | Lock (Win+L) | `HKCU\...\Policies\System` DisableLockWorkstation: on = del (default, rec.), off 1 |
| PS-7 | Notepad AI | `HKLM\SOFTWARE\Policies\WindowsNotepad` DisableAIFeatures: on 0 or absent, off 1 (rec.) |
| PS-8 | Store suggestions in search | `HKCU\...\SearchSettings` IsStoreSuggestionsEnabled: 1 or absent / 0 (rec.) |
| PS-9 | Suggested apps in Share | `HKCU\...\CDP` EnablePromotionalAppsForShare: 1 or absent / 0 (rec.) |
| PS-10 | Get Started at sign-in | `HKLM\...\Policies\Microsoft\Windows\CloudContent` DisableGetStarted: del / 1 (rec.) |
| PS-11 | Settings Home page | SettingsPageVisibility: merge `hide:home` into an existing hide list; never replace an admin's `showonly:` list |
| PS-12, PS-13 | Narrator online services, scripting | `HKCU\Software\Microsoft\Narrator\NoRoam` OnlineServicesEnabled, ScriptingEnabled: del / 0 (rec.) |
| PS-14 | Ads master switch | Allow / Deny / Custom. Computed from the linked settings; stores nothing of its own. One undo group |
| P-PS1 | WPBT | Phase 0 |
| P-PS2 | Wi-Fi Sense | Section 2 |
| P-PS3..5 | CPSS mirrors | `HKCU\...\CPSS\Store\` AdvertisingInfo, ImproveInkingAndTyping, InkingAndTypingPersonalization: Value 0. Add to the existing tweaks, gated so a missing CPSS key is not created |
| P-PS6 | Diagnostics | `HKCU\...\Diagnostics\DiagTrack` ShowedToastAtLevel 1. Add to the existing tweak |
| P-PS7..12 | Copilot key, Paint AI | Section 2 |

PS-8 and PS-9 exist only on builds 26100.x, 26200.x and 26300+; check whether a UBR gate is needed.
Adding actions to existing tweaks makes PCs where they were applied show as "partially applied". Say so in the changelog and test re-apply plus undo.

**As built (2026-12-01):**
- [x] PS-1..PS-14 are 15 settings in `assets/wintune/privacy.toml` (PS-3 is two). The scan on the dev PC matches the registry values read beforehand.
- [x] PS-1: locked when UAC is off (EnableLUA 0) or Administrator protection is on (TypeOfAdminApprovalMode 2), because Windows ignores the values then. EnableLUA is never written. "Default" needs a confirmation, so the bulk action never lowers "always ask".
- [x] PS-2 is shown only, with a button to Windows Security. Microsoft documents changing the value offline from the recovery environment together with `CI\Protected` VerifiedAndReputablePolicyStateMinValueSeen and `Windows Defender` SacLearningModeSwitch; a live write of the one value Winhance uses is not documented to work. This answers question 2 for Smart App Control.
- [x] PS-3: absent = not set. RemoteSigned needs a confirmation too, since it allows more than Windows' default. Windows PowerShell 5.1 (64-bit) only.
- [x] PS-11: new operation kind `item` (one entry of a `hide:` list), undone per entry; a `showonly:` list is never edited.
- [x] PS-12, PS-13: what Windows does without the value is unknown, so absent is "not set".
- [x] PS-14: 19 values (Winhance's list of 16 without FeatureManagementEnabled, which is off by default), plus nothing stored.
- [x] P-PS3..6 added to the existing tweaks, only where the key exists. P-PS8..12: PaintUI.dll 11.2609 contains DisableCocreator, DisableImageCreator and DisableGenerativeFill but not DisableGenerativeErase and DisableRemoveBackground; both are still written, the texts no longer promise them.
- [x] Strings found in the Windows component that reads them: IsStoreSuggestionsEnabled (SearchUx), EnablePromotionalAppsForShare (SharePickerUI), AicEnabled (smartscreen.dll), DisableAIFeatures (Notepad.exe), MaintenanceDisabled (ubpm.dll), Narrator values (SRH.dll).
- [x] VM (2026-12-01, Windows 10 21H2 Enterprise Eval): the 9 settings that apply there (31 options) written, read back by reg.exe, undone byte-exact.
- [ ] **Not verified:** PS-2 and PS-7..PS-11 on any VM (Windows 11 only); the effect of any setting in Windows itself; whether PS-8 and PS-9 need a UBR gate; the "Open Windows Security" button on a real desktop; undo of UAC under group policy.

## 9. Phase 6: Notifications and Sound (M)

NS = `HKCU\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings`, PN = `...\PushNotifications`. Where not stated: on = 1 or absent, off = 0.

| ID | Setting | Values |
|---|---|---|
| NT-1 | All notifications | PN ToastEnabled |
| NT-2 | Sounds | NS NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND |
| NT-3 | On lock screen | NS NOC_GLOBAL_SETTING_ALLOW_TOASTS_ABOVE_LOCK and PN LockScreenToastEnabled |
| NT-4 | Reminders and VoIP on lock screen | NS NOC_GLOBAL_SETTING_ALLOW_CRITICAL_TOASTS_ABOVE_LOCK |
| NT-5 | Bell icon | `HKCU\...\Explorer\Advanced` ShowNotificationIcon |
| NT-6 | Display time | `HKCU\Control Panel\Accessibility` MessageDuration: 5, 7, 15, 30, 60, 300 s |
| NT-7 | USB problems | `HKCU\Software\Microsoft\Shell\USB` NotifyOnUsbErrors |
| NT-8..10 | Capability access, startup app, Security and Maintenance | NS\Windows.SystemToast.CapabilityAccess / StartupApp / SecurityAndMaintenance: Enabled. Recommend on for the last |
| NT-11 | Clock change | `HKCU\Control Panel\Desktop` DstNotification |
| NT-12 | Location requests | `HKCU\...\ConsentStore\location` ShowGlobalPrompts. Recommend on |
| NT-13 | Windows Security | `HKLM\SOFTWARE\Microsoft\Windows Defender Security Center\Notifications` DisableNotifications and policy DisableEnhancedNotifications: on 0 or absent (rec.), off 1. Security |
| SN-1 | Narrator ducking | `HKCU\Software\Microsoft\Narrator\NoRoam` DuckAudio |
| SN-2, SN-3 | Voice activation, last used | `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\SpeechOneCore\Settings` AgentActivationEnabled, AgentActivationLastUsed |
| SN-4, SN-5 | Accessibility activation / warning sounds | `HKCU\Control Panel\Accessibility` "Sound on Activation", "Warning Sounds" |
| P-SN1 | Startup sound | Add `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\EditionOverrides` UserSetting_DisableStartupSound 1 to the existing tweak |

Winhance gates NT-6 and NT-7 to build 26300+; MessageDuration is older, so test NT-6 on lower builds. Extend the ducking tweak with a 4-way setting (0 mute, 1 -80 %, 2 -50 %, 3 nothing).

**As built (2026-12-01):**
- [x] NT-1..NT-13 in `assets/wintune/notify.toml`, SN-1..SN-5 plus the ducking choice in `assets/wintune/sound.toml` (SN-2 and SN-3 are one setting). P-SN1 added to the tweak, only where the key exists.
- [x] NT-11 differs from the plan: timedate.cpl, the only component naming DstNotification, contains `Control Panel\TimeDate`, not `Control Panel\Desktop` (Winhance's key).
- [x] SN-2, SN-3 differ from the plan: no component contains `SpeechOneCore\Settings` (Winhance's key). agentactivationruntimewindows.dll and SettingsHandlers_SpeechPrivacy.dll contain `Speech_OneCore\Settings\VoiceActivation` and `UserPreferenceForAllApps`, so the values go to `HKCU\Software\Microsoft\Speech_OneCore\Settings\VoiceActivation\UserPreferenceForAllApps`. Absent is "not set"; LastUsed is written but does not decide the state.
- [x] NT-13 uses only the documented HKLM policy, with three choices (all, critical only, none). Hiding all asks first. Windows' own toggle under `Windows Defender Security Center` is left to Windows.
- [x] NT-6 and NT-7 have no build gate: the values are read by components of older builds too (MessageDuration is documented since Windows 8).
- [x] Recommendations only where it is not taste: security and maintenance on, location requests on, Windows Security all, voice activation off.
- [x] The scan on the dev PC matches the registry values read beforehand.
- [x] VM (2026-12-01, Windows 10 21H2 Enterprise Eval): 15 of 18 settings (37 options) written, read back by reg.exe, undone byte-exact. Skipped: bell icon, startup apps, location (Windows 11 only).
- [ ] **Not verified:** those three; the effect in Windows; whether sign-out is really needed where the row says so.

## 10. Phase 7: Gaming & Performance (L)

SP = `HKCU\Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy`.

| ID | Setting | Values |
|---|---|---|
| GP-1 | Storage Sense: temporary files | SP 04: 1 or absent / 0 |
| GP-2 | Schedule | SP 2048: 0 low space / 1 / 7 / 30 |
| GP-3 | Recycle Bin | SP 08 and 256: never 0/0; 1, 14, 30, 60 days = 1/n |
| GP-4 | Downloads | SP 32 and 512: never 0/0 (default); 1, 14, 30, 60 = 1/n. Security confirm: deletes the user's files |
| GP-5 | Archive apps | `HKLM\SOFTWARE\Policies\Microsoft\Windows\Appx` AllowAutomaticAppArchiving: del / 0 |
| GP-6 | Search whole file system | `HKCU\...\Explorer\Search\Preferences` WholeFileSystem: 1 / 0 or absent (rec.) |
| GP-7 | WebView2 in Search | FeatureManagement\Overrides\8\1694661260. Undocumented; expert. Ship only if the VM shows the effect and a clean undo |
| GP-8 | Alt+Tab tabs | `HKCU\...\Explorer\Advanced` MultiTaskingAltTabFilter: 0, 1, 2, 3 (rec. 3). Meaning of absent differs by Windows version |
| GP-9 | System Protection (C:) | Read real state; Enable-ComputerRestore / Disable-ComputerRestore. Turning it off removes existing restore points: security confirm, marked not undoable for the points |
| GP-10 | Games GPU Priority | `...\SystemProfile\Tasks\Games` "GPU Priority": 8 (default, rec.) / 2 |
| GP-11 | Auto HDR | CompositeStringKey AutoHDREnable: 1 / 0. Only with an HDR display |
| GP-12 | Desktop composition | `HKCU\...\DWM` CompositionPolicy: del / 0. Expert; check that it has any effect on Windows 10/11 |
| GP-13 | Automatic color management | Per monitor under `GraphicsDrivers\MonitorDataStore`. Uses the Phase 1 per-monitor placeholder |
| GP-14 | Visual effects preset | VisualFXSetting 0 / 1 / 2 / 3 plus linked children, one undo group |
| GP-15 | Save taskbar thumbnails | `HKCU\...\DWM` AlwaysHibernateThumbnails 1 / 0 |
| GP-16 | Thumbnails instead of icons | `HKCU\...\Explorer\Advanced` IconsOnly: 0 / 1 (inverted) |
| GP-17 | Contents while dragging | `HKCU\Control Panel\Desktop` DragFullWindows "1" / "0" |
| GP-18 | Font smoothing | `HKCU\Control Panel\Desktop` FontSmoothing "2" / "0" |
| GP-19 | Always show scrollbars | `HKCU\Control Panel\Accessibility` DynamicScrollbars: on 0, off 1 or absent; 26300+ |

Broadcast `WM_SETTINGCHANGE` / `SystemParametersInfo` where Windows needs it so changes show without sign-out.

**Services GP-20..40**, each Disabled / Manual / Automatic. Recommended and default are per service; default is taken from a documented table, else "unknown". Keep delayed start. Hidden when the service is missing.

| ID | Service | Note shown before disabling |
|---|---|---|
| GP-20 | Spooler | No printing |
| GP-21 | CDPSvc | Phone Link, Nearby Share; leave CDPUserSvc tweak linked |
| GP-22 | PcaSvc | No compatibility hints |
| GP-23 | wisvc | No Insider builds |
| GP-24 | PhoneSvc | Phone features |
| GP-25 | MixedRealityOpenXRSvc | VR headsets |
| GP-26 | icssvc | Mobile hotspot |
| GP-27 | SmsRouter | SMS |
| GP-28 | WpcMonSvc | Family controls; security |
| GP-29 | SEMgrSvc | NFC payments |
| GP-30 | svsvc | File system spot checks |
| GP-31, GP-32 | RasMan, RasAuto | VPN and dial-up |
| GP-33..35 | TermService, SessionEnv, UmRdpService | Block when running in a remote session (SM_REMOTESESSION): it would cut the user off |
| GP-36 | WbioSrvc | Windows Hello fingerprint and face |
| GP-37 | TabletInputService / TextInputManagementService, IsInputAppPreloadEnabled | Win11: typing in Start and Settings, emoji panel. Expert; recommend Automatic; unattend_safe false |
| GP-38 | TapiSrv | Depends on RasMan users |
| GP-39, GP-40 | SensrSvc, SensorDataService | Auto brightness, rotation |

- [x] Dependents: enabled services that declare the dependency are named on the row. Nothing is stopped at once (only the start type changes), so the row says it needs a restart
- [x] Keep `CRITICAL_CORE_SERVICES` in force (catalog validation rejects them)

Partials:
| ID | Work |
|---|---|
| P-GP1 | DNS: custom IPv4/IPv6 primary and secondary; DNS over HTTPS off / automatic / manual template; fallback switch (Windows 11 only). Use the Windows DNS client commands. Snapshot servers, DoH and DHCP state per adapter before writing. New `DnsConfig` ledger kind; test that a failed lookup offers undo |
| P-GP2 | Smart Card: add ScDeviceEnum and SCPolicySvc to the tweak, with an explicit warning about card sign-in |
| P-GP3 | Recall tasks: discover the tasks really present under `\Microsoft\Windows\WindowsAI\` (both name sets) instead of fixed names. Needs a Copilot+ PC or VM image that has them; until then label unverified |
| P-GP4 | VBS / HVCI: add Locked 0 and, for HVCI, WasEnabledBy 0. Detect UEFI lock and say it cannot be turned off from Windows. Security confirm |

**Part A as built (2026-12-01):** `assets/wintune/gaming.toml`, 36 settings (15 general, 21 services). The scan on the dev PC matches the values read beforehand.
- Added later (2026-12-01, requested): GP-7 `search_webview`, GP-10 `games_gpu_priority`, GP-12 `desktop_composition`, P-GP4 `vbs_locks`, P-PS2 `wifi_hotspot_defaults`, P-PS7 `copilot_key_pc` as settings of their own, and NoUpdateNotificationsDuringActiveHours in `wu_notifications` (was forgotten). Resetting never writes Locked 1. Not run on Windows 11. First decision, now replaced:
- Left out: GP-10, because Microsoft documents "GPU Priority" as not yet used; GP-12, because no system component names CompositionPolicy; GP-7, because the VM is Windows 10 and cannot show an effect (question 3).
- GP-11 has no HDR display check; the text says it needs HDR. GP-19 has no build gate.
- GP-14: SPI flags and defaults taken from `HKLM\...\Explorer\VisualEffects`. "Custom" is computed, not written. AlwaysHibernateThumbnails (GP-15) is offered by Windows' own dialog, but no component reading it was found.
- GP-1..4 are locked while a policy turns Storage Sense off. GP-2..4 and services have few recommendations on purpose.
- GP-33..35 are locked in a remote session. Services are never in the Setup file.
- P-GP2 and P-GP3 done (both Recall task name sets; still unverified without a Copilot+ PC). P-GP4: Locked and WasEnabledBy are **not** written: they do not release a UEFI lock, and their only known "default" (1) could lock the feature on a reset. The tweak now says a UEFI lock cannot be undone from Windows.
- Values are broadcast with WM_SETTINGCHANGE; mouse, font and animation flags are marked "needs sign-out" instead of calling SystemParametersInfo.

**Part B as built (2026-12-01):**
- [x] P-GP1: `src/tools/dns_config.rs`, `src/executor/dns_engine.rs`, panel on the network page. IPv4 and IPv6 servers, encryption (leave, off, Windows' address, own address), fallback. `DnsConfig` ledger row per adapter with servers and the encryption settings of the servers touched; read back; failed lookup is reported and Undo offered. The existing preset and reset buttons go through it too, so they can be undone now.
- [x] Encryption uses `*-DnsClientDohServerAddress` (per server, Windows 11). The per-adapter choice of Windows Settings (`DohInterfaceSettings`) is undocumented, so it is not written; where it exists the page says it wins.
- [x] GP-9: `protection` operation (drive C). State from the protected-volume list under `SPP\Clients`; without admin rights it is unknown and the row is hidden. Turning it off asks first; undo cannot bring restore points back, and says so.
- [x] VM (2026-12-01, Windows 10 21H2 Enterprise Eval): 200 options of all pages written, read back by reg.exe and sc.exe, undone byte-exact, including 20 services and System Protection. DNS servers (own, preset, automatic) judged by Get-DnsClientServerAddress, names still resolved, undone exactly. Found: Windows 10 itself puts TabletInputService back to manual, so GP-37 is offered on Windows 11 only.
- [ ] **Not verified:** encrypted DNS on Windows 11; undo of a server entry that had no template; effects in Windows

## 11. Phase 8: individual switches for bundled tweaks (M)

Same settings model with `member_of = "<tweak id>"`; the bundle tweak stays and shows "partial" when members differ.

- [x] Visual effects (13): UI effects, window, taskbar, Peek, menu, tooltip, menu item fade, pointer shadow, window shadow, selection, combo box, list scroll, icon label shadow
- [x] Edge AI (12), Office AI (6)
- [x] Permissions (4): camera, microphone, account info, app diagnostics
- [x] Accessibility hotkeys (6): Narrator, Sticky, Filter, Toggle, Mouse keys, High Contrast

These 41 were bundled, not missing, so they are extra to the 116 + 29. Uses the Phase 1 shared target guard; undo in either order must be tested.

**As built (2026-12-01):** `assets/wintune/members.toml`, 41 switches of 8 tweaks, each row names its tweak. New operation `flag` (one bit of a number kept as text) for the hotkeys, so other bits stay; the tweaks still write whole numbers. Every bundle is tested: the tweak turns its members off, a member changed later makes it partial and is protected, undo in both orders returns to the start. Blocking a permission asks first. The scan on the dev PC was read without errors.
- [x] VM (2026-12-01, Windows 10 21H2 Enterprise Eval): all 41 switches (83 options; 283 options over all pages) written, read back by reg.exe, undone byte-exact; on that PC every switch started at its declared Windows default.
- [ ] **Not verified:** effects in Windows, Edge and Office; whether the Copilot switches of Office are read by every Office version

## 12. Phase 9: verification and release (L)

- [x] `tests/winhance_parity.rs`: catalog parity test listing all 145 IDs so none can be dropped silently
- [x] 100 % of suites with `--no-fail-fast -j 4`; `cargo check --all-targets` and clippy `-D warnings` clean
- [ ] (Windows 10 done: 283 options, 23 power settings, DNS; Windows 11, laptop, Home open) VM (Windows 11, and Windows 10 if an image is available): every setting set, read back by a Windows tool, undone, byte-compared. Laptop, battery and lid items need a laptop: run or mark not verified
- [x] Screenshots of every tab in 8 languages at three widths (144 rendered, `WINBLAST_PREVIEW_ALL=1`; 18 of them looked at, at least one per tab, language and width; only the top of each tab)
- [x] Scan time and memory no worse than 1.7.2 by more than 10 % (release builds on the dev PC: scan 1275 ms against 1275 to 1287 ms, peak memory 18 MB both, headless UI 31 MB both; reading all 170 settings 52 ms, `tests/perf_scan.rs`)
- [x] README, CHANGELOG, About notes in 8 languages, `/graphify` (version 1.8.0; README download links still point to 1.7.2 until it is published)
- [ ] Sign last (a `vm-tests` build strips the signature), VirusTotal, checksum. **Publish only with explicit approval**

## 13. Order and size

| Phase | Size | Needs |
|---|---|---|
| 0 Baseline | S | none |
| 1 Engine | L | 0 |
| 2 UI and languages | L | 1 |
| 3 Windows Update | M | 2 |
| 4 Power | L | 2 |
| 5 Privacy & Security | M | 2 |
| 6 Notifications, Sound | M | 2 |
| 7 Gaming & Performance | L | 2 |
| 8 Bundled switches | M | 2, best after 7 |
| 9 Verify and release | L | all |

Phases 3 to 7 are independent in design but share the catalog index, languages and parity test, so run them one at a time or merge carefully. If it must ship in parts: 0 to 4 as v1.8.0, 5 to 9 as v1.9.0.

## 14. Main risks

| Risk | Answer |
|---|---|
| Windows ignores a value on some builds | VM read-back by the Windows feature, not only the registry; drop or gate what fails |
| Windows protects the key (Tamper Protection: NT-13, PS-2) | Read back, report the real failure, link to the Windows Security page |
| Setting and tweak fight over one value | Shared target guard, owner shown |
| User weakens security unknowingly | D8 confirms, no bulk apply |
| 8-language volume (about 180 settings) | Catalog JSON plus missing-string test; have a speaker spot check |
| UI gets crowded | Tabs, search, filters, hidden when not applicable |
| Data loss (Downloads, restore points) | Off by default, explicit confirm, marked not undoable |

## 15. Questions for you

1. Version: one v1.8.0, or split as in section 13? (Plan assumes one.)
2. Update **Disabled** and Smart App Control off: include with confirms (assumed), or leave out?
3. GP-7 WebView2 override is undocumented: try on the VM (assumed), or skip?
