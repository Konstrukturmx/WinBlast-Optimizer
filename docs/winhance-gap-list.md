# Winhance Optimize vs WinBlast 1.7.2: missing settings

Compared 2026-11-30: all 6 Winhance Optimize pages (306 settings) against `assets/rules/*.toml` and `src/`, matched by registry path + value, service, scheduled task and power GUID.
Scope: the Optimize section only, not Winhance's Customize or Software & Apps sections.

Status 2026-12-01 (1.8.0): every item is built and ticked; the table counts the gaps of 1.7.2. `tests/winhance_parity.rs` checks every value named below. Different from Winhance on purpose, with reasons in `winhance-parity-plan.md`: Smart App Control is only shown, the update policy writes only documented values, clock change and voice activation use the keys Windows reads, voice activation and "last used" are one setting. GPU Priority, desktop composition, WebView2 in Search and two of the Paint AI values are offered, but probably do nothing or are undocumented; the WebView2, GPU Priority and composition rows say so.

| Area | Winhance | Missing | Partial / different |
|---|---|---|---|
| Windows Update | 12 | 8 | 1 |
| Power | 51 | 36 | 11 (fixed values only) |
| Privacy & Security | 97 | 14 | 12, incl. WPBT (bug) |
| Notifications | 17 | 13 | 0 |
| Sound | 7 | 5 | 1 |
| Gaming & Performance | 122 | 40 | 4 |
| **Total** | **306** | **116** | **29** |

Missing = no tweak or dedicated control. 21 of the 116 are services you can already change by hand in the Services tab (none is on its locked list), so 95 have no control at all. Partial counts exclude settings that WinBlast fully covers but bundles into one switch (section 8).

## 1. Windows Update

Missing. UX = `HKLM\SOFTWARE\Microsoft\WindowsUpdate\UX\Settings`, POL = `HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate`.

- [x] Update policy selector: Normal / Security only (defer features 365 d, quality 7 d) / Notify only / Paused long-term / Disabled. `POL\AU`: NoAutoUpdate, AUOptions, NoAUShutdownOption, AlwaysAutoRebootAtScheduledTime, AutoInstallMinorUpdates, UseWUServer. `UX`: BranchReadinessLevel, Defer*, Pause*, Paused*. WinBlast only raises FlightSettingsMaxPauseDays.
- [x] Get latest updates as soon as available: `UX` IsContinuousInnovationOptedIn
- [x] Updates for other Microsoft products: `UX` AllowMUUpdateService
- [x] Get me up to date (restart ASAP): `UX` IsExpedited
- [x] Update notification level: `POL` SetUpdateNotificationLevel, UpdateNotificationLevel, NoUpdateNotificationsDuringActiveHours
- [x] Restart-required notification: `UX` RestartNotificationsAllowed2
- [x] Download over metered connections: `UX` AllowAutoWindowsUpdateDownloadOverMeteredNetwork
- [x] Driver co-installers: `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Device Installer` DisableCoInstallers

Partial: Delivery Optimization is on/off only (Winhance: Default / LAN / LAN+Internet / Disabled).

## 2. Power

### Missing (value GUIDs are powercfg settings)

Display, disk, general
- [x] Turn off display after: 3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e
- [x] Turn off hard disk after: 6738e2c4-e8a5-4a42-b16a-e040e769756e
- [x] Desktop slideshow: 309dce9b-bef4-4119-9921-a851fb12f0f4
- [x] Wi-Fi adapter power saving: 12bbebe6-58d6-4636-95bb-3217ef867c1a
- [x] JavaScript timer frequency (IE legacy): 4c793e7d-a264-42e1-87d3-7a0d2f523ccd

Sleep
- [x] Sleep after: 29f6c1db-86da-48c5-9fdb-f2b67b1f44da
- [x] Hibernate after: 9d7815a6-7ee4-497e-8888-515a05f02364
- [x] Hybrid sleep: 94ac6d29-73ce-41a6-809f-6363ba21b47e
- [x] Wake timers: bd3b718a-0680-4d9d-8ab2-e1d2b4ac806d

Buttons, lid, Start power menu
- [x] Power button action: 7648efa3-dd9c-4e3e-b566-50f929386280
- [x] Sleep button action: 96996bc0-ad50-47ec-923b-6f41874dd9eb
- [x] Lid close action: 5ca83367-6e45-459f-a27b-476b1d01c936
- [x] Show Hibernate / Sleep / Lock (3 settings): `...\Explorer\FlyoutMenuSettings` ShowHibernateOption, ShowSleepOption, ShowLockOption

Processor and USB
- [x] Performance decrease policy: 40fbefc7-2e9d-4d25-a185-0cfd8574bac6
- [x] Performance increase threshold: 06cadf0e-64ed-448a-8927-ce7bf90eb35d
- [x] Performance decrease threshold: 12a0ab44-fe28-4fa9-b3bd-4b64f44960a6
- [x] USB hub selective suspend timeout: 0853a681-27c8-4100-a2fd-82013e970683

Graphics
- [x] Intel graphics power plan: 3619c3f2-afb2-4afc-b0e9-e7fef372de36
- [x] AMD power slider overlay: 7ec1751b-60ed-4588-afb5-9819d3d77d90
- [x] ATI PowerPlay: 191f65b5-d45c-4a4f-8aae-1ab8bfd980e6
- [x] Switchable graphics GPU preference: a1662ab2-9d34-4e53-ba8b-2639b9e20857

Multimedia
- [x] When sharing media: 03680956-93bc-4294-bba6-4e0f09bb717f
- [x] Video playback quality bias: 10778347-1370-4ee0-8bbd-33bdacaade49
- [x] When playing video: 34c7b99f-9a6d-4b3c-8dc7-b6693b78cef4

Battery and Energy Saver
- [x] Critical battery notification: 5dbb7c9f-38e9-40d2-9749-4f8a0e9f640f
- [x] Critical battery action: 637ea02f-bbcb-4015-8e2c-a1c7b9c0b546
- [x] Critical battery level: 9a66d8d7-4ff7-4ef9-b5a2-5a326ca2a469
- [x] Low battery notification: bcded951-187b-4d05-bccc-f7e51960c258
- [x] Low battery action: d8742dcb-3e6a-4b3c-b3fe-374623cdcf06
- [x] Low battery level: 8183ba9a-e910-48da-8769-14ae6dc1170a
- [x] Reserve battery level: f3c5027d-cd16-4930-aa6b-90db844a8f00
- [x] Energy Saver battery level: e69653ca-cf7f-4f05-aa73-cb833fa90ad4
- [x] Energy Saver brightness: 13d09884-f74e-474a-a852-b6bde8ad03a8
- [x] Energy Saver policy: 5c5bb349-ad29-4ee2-9d0b-2b25270f7a81

### Partial: WinBlast applies fixed values or presets, no free AC/DC editor

Min CPU state, max CPU state, cooling policy, boost mode, increase policy, EPP, core parking min, core parking max, PCIe ASPM, USB selective suspend, USB 3 link power.

Covered: plan selection, hibernation on/off, Fast Startup, Power Throttling.

## 3. Privacy & Security

Missing
- [x] UAC level: `HKLM\...\Policies\System` ConsentPromptBehaviorAdmin, PromptOnSecureDesktop
- [x] Smart App Control: `HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy` VerifiedAndReputablePolicyState
- [x] PowerShell execution policy: `...\PowerShell\1\ShellIds\Microsoft.PowerShell` ExecutionPolicy
- [x] Choose where to get apps: `HKLM\...\CurrentVersion\Explorer` AicEnabled
- [x] Automatic Maintenance: `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\Maintenance` MaintenanceDisabled
- [x] Workstation locking: `HKLM\...\Winlogon` DisableLockWorkstation (WinBlast has only NoLockScreen)
- [x] Notepad AI: `HKLM\SOFTWARE\Policies\WindowsNotepad` DisableAIFeatures
- [x] Store suggestions in search: `HKCU\...\SearchSettings` IsStoreSuggestionsEnabled
- [x] Suggested apps in Share: `HKCU\...\CurrentVersion\CDP` EnablePromotionalAppsForShare
- [x] Get Started app at sign-in: `...\Policies\Microsoft\Windows\CloudContent` DisableGetStarted
- [x] Settings Home page: `HKLM\...\Policies\Explorer` SettingsPageVisibility
- [x] Narrator online services: `HKCU\Software\Microsoft\Narrator\NoRoam` OnlineServicesEnabled
- [x] Narrator scripting: same key, ScriptingEnabled
- [x] Ads and suggestions master switch (Allow / Deny / Custom)

Partial / different
- [x] **WPBT: value name misspelled, see section 7**
- [x] Wi-Fi Sense: lacks `PolicyManager\default\WiFi\AllowWiFiHotSpotReporting` and `AllowAutoConnectToWiFiSenseHotspots`
- [x] CPSS consent mirrors (3 settings): `HKCU\...\CPSS\Store\` AdvertisingInfo, ImproveInkingAndTyping, InkingAndTypingPersonalization
- [x] Diagnostics: lacks `HKCU\...\Diagnostics\DiagTrack` ShowedToastAtLevel
- [x] Copilot key: Winhance also covers `HKLM\...\Explorer\CopilotKey`; WinBlast uses the HKCU policy key
- [x] Paint AI (5 settings): the two programs write different policy keys for the same values. Which one Paint reads is unverified.

## 4. Notifications

Missing. NS = `HKCU\...\CurrentVersion\Notifications\Settings`
- [x] All notifications: `HKCU\...\PushNotifications` ToastEnabled
- [x] Notification sounds: `NS` NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND
- [x] On the lock screen: `NS` NOC_GLOBAL_SETTING_ALLOW_TOASTS_ABOVE_LOCK, `PushNotifications` LockScreenToastEnabled
- [x] Reminders and VoIP on the lock screen: `NS` NOC_GLOBAL_SETTING_ALLOW_CRITICAL_TOASTS_ABOVE_LOCK
- [x] Bell icon: `HKCU\...\Explorer\Advanced` ShowNotificationIcon
- [x] Display time: `HKCU\Control Panel\Accessibility` MessageDuration (26300+)
- [x] USB connection: `HKCU\Software\Microsoft\Shell\USB` NotifyOnUsbErrors (26300+)
- [x] Capability access: `NS\Windows.SystemToast.CapabilityAccess` Enabled
- [x] Startup app: `NS\Windows.SystemToast.StartupApp` Enabled
- [x] Security and Maintenance: `NS\Windows.SystemToast.SecurityAndMaintenance` Enabled
- [x] Clock change: `HKCU\Control Panel\Desktop` DstNotification
- [x] App location requests: `...\ConsentStore\location` ShowGlobalPrompts
- [x] Windows Security: `...\Windows Defender Security Center\Notifications` DisableNotifications, DisableEnhancedNotifications

## 5. Sound

Missing
- [x] Narrator ducking: `HKCU\Software\Microsoft\Narrator\NoRoam` DuckAudio
- [x] Voice activation: `HKLM\...\SpeechOneCore\Settings` AgentActivationEnabled
- [x] Last used voice activation: same key, AgentActivationLastUsed
- [x] Accessibility activation sounds: `HKCU\Control Panel\Accessibility` Sound on Activation
- [x] Accessibility warning sounds: same key, Warning Sounds

Partial: startup sound lacks `HKLM\...\EditionOverrides` UserSetting_DisableStartupSound.

## 6. Gaming & Performance

General
- [x] Storage Sense options (4 settings), `HKCU\...\StorageSense\Parameters\StoragePolicy`: temporary files (04, 26300+), schedule (2048), Recycle Bin (08, 256), Downloads (32, 512). WinBlast can only turn Storage Sense off.
- [x] Archive apps: `HKLM\SOFTWARE\Policies\Microsoft\Windows\Appx` AllowAutomaticAppArchiving
- [x] Search entire file system: `HKCU\...\Explorer\Search\Preferences` WholeFileSystem
- [x] WebView2 in Windows Search: FeatureManagement override 1694661260
- [x] App tabs in Alt+Tab: `HKCU\...\Explorer\Advanced` MultiTaskingAltTabFilter
- [x] System Protection on/off (WinBlast creates restore points but has no on/off control)

Graphics
- [x] MMCSS Games GPU Priority: `...\SystemProfile\Tasks\Games` GPU Priority (mmcss_gpu_priority writes only Priority)
- [x] Auto HDR: DirectXUserGlobalSettings, AutoHDREnable
- [x] Desktop composition: CompositionPolicy
- [x] Automatic color management per monitor: `...\GraphicsDrivers\MonitorDataStore` AutoColorManagementEnabled

Visual effects and accessibility
- [x] Visual effects preset: `HKCU\...\Explorer\VisualEffects` VisualFXSetting
- [x] Save taskbar thumbnails: `HKCU\...\DWM` AlwaysHibernateThumbnails
- [x] Thumbnails instead of icons: `HKCU\...\Explorer\Advanced` IconsOnly
- [x] Window contents while dragging: `HKCU\Control Panel\Desktop` DragFullWindows
- [x] Font smoothing: `HKCU\Control Panel\Desktop` FontSmoothing
- [x] Always show scrollbars: `HKCU\Control Panel\Accessibility` DynamicScrollbars (26300+)

Services with no catalog tweak (all changeable by hand in the Services tab)
- [x] Print Spooler (Spooler)
- [x] Connected Devices Platform (CDPSvc; WinBlast handles only CDPUserSvc)
- [x] Program Compatibility Assistant (PcaSvc)
- [x] Windows Insider (wisvc)
- [x] Phone (PhoneSvc)
- [x] Mixed Reality OpenXR (MixedRealityOpenXRSvc)
- [x] Mobile Hotspot (icssvc)
- [x] SMS Router (SmsRouter)
- [x] Parental Controls (WpcMonSvc)
- [x] Payments and NFC (SEMgrSvc)
- [x] Spot Verifier (svsvc)
- [x] Remote Access Connection Manager (RasMan)
- [x] Remote Access Auto Connection (RasAuto)
- [x] Remote Desktop Services (TermService)
- [x] Remote Desktop Configuration (SessionEnv)
- [x] Remote Desktop port redirector (UmRdpService)
- [x] Biometric (WbioSrvc)
- [x] Touch Keyboard (TabletInputService / TextInputManagementService, plus IsInputAppPreloadEnabled)
- [x] Telephony (TapiSrv)
- [x] Sensor Monitoring (SensrSvc)
- [x] Sensor Data (SensorDataService)

Partial
- [x] DNS: no DNS over HTTPS, custom template, or IPv6
- [x] Smart Card: lacks ScDeviceEnum and SCPolicySvc
- [x] Recall tasks: Winhance uses `WindowsAI\RecallConfiguration` and `RecallPipeline`; WinBlast uses `WindowsAI\Recall\PolicyConfiguration` and `InitialConfiguration`. No WindowsAI tasks exist on the dev PC, so neither set is verified.
- [x] VBS / HVCI: Winhance also writes Locked and WasEnabledBy

## 7. WinBlast bugs found while comparing (confirmed in code; tweaks not run)

- [x] `disable_wpbt_execution` (system_deep_opt.toml:965) writes `DisableWpbExecution`. Windows reads `DisableWpbtExecution` (smss.exe contains only that spelling), so the tweak does nothing while showing as applied.
- [x] `enable_windowed_game_optimizations` (gaming_latency_ultra.toml) writes DWORD 1 to `DirectXUserGlobalSettings`, which Windows stores as text such as `SwapEffectUpgradeEnable=1;`. It overwrites the user's VRR / Auto HDR options and conflicts with `enable_directx_windowed_game_optimizations`, which handles it correctly. It is in Easy Mode.

## 8. Structural gaps

- [x] Multi-choice settings (dropdown or number). WinBlast tweaks are on/off, so it cannot express update policy, timeouts, UAC, hover time and similar.
- [x] Separate plugged-in / on-battery editor for power settings
- [x] Individual switches for bundled tweaks: visual effects, Edge AI, Office AI, camera / mic / account / diagnostics, accessibility hotkeys
