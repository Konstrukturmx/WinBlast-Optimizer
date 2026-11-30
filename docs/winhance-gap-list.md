# Winhance Optimize vs WinBlast 1.7.2: missing settings

Compared 2026-11-30: all 6 Winhance Optimize pages (306 settings) against `assets/rules/*.toml` and `src/`, matched by registry path + value, service, scheduled task and power GUID.
Scope: the Optimize section only, not Winhance's Customize or Software & Apps sections.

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

- [ ] Update policy selector: Normal / Security only (defer features 365 d, quality 7 d) / Notify only / Paused long-term / Disabled. `POL\AU`: NoAutoUpdate, AUOptions, NoAUShutdownOption, AlwaysAutoRebootAtScheduledTime, AutoInstallMinorUpdates, UseWUServer. `UX`: BranchReadinessLevel, Defer*, Pause*, Paused*. WinBlast only raises FlightSettingsMaxPauseDays.
- [ ] Get latest updates as soon as available: `UX` IsContinuousInnovationOptedIn
- [ ] Updates for other Microsoft products: `UX` AllowMUUpdateService
- [ ] Get me up to date (restart ASAP): `UX` IsExpedited
- [ ] Update notification level: `POL` SetUpdateNotificationLevel, UpdateNotificationLevel, NoUpdateNotificationsDuringActiveHours
- [ ] Restart-required notification: `UX` RestartNotificationsAllowed2
- [ ] Download over metered connections: `UX` AllowAutoWindowsUpdateDownloadOverMeteredNetwork
- [ ] Driver co-installers: `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Device Installer` DisableCoInstallers

Partial: Delivery Optimization is on/off only (Winhance: Default / LAN / LAN+Internet / Disabled).

## 2. Power

### Missing (value GUIDs are powercfg settings)

Display, disk, general
- [ ] Turn off display after: 3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e
- [ ] Turn off hard disk after: 6738e2c4-e8a5-4a42-b16a-e040e769756e
- [ ] Desktop slideshow: 309dce9b-bef4-4119-9921-a851fb12f0f4
- [ ] Wi-Fi adapter power saving: 12bbebe6-58d6-4636-95bb-3217ef867c1a
- [ ] JavaScript timer frequency (IE legacy): 4c793e7d-a264-42e1-87d3-7a0d2f523ccd

Sleep
- [ ] Sleep after: 29f6c1db-86da-48c5-9fdb-f2b67b1f44da
- [ ] Hibernate after: 9d7815a6-7ee4-497e-8888-515a05f02364
- [ ] Hybrid sleep: 94ac6d29-73ce-41a6-809f-6363ba21b47e
- [ ] Wake timers: bd3b718a-0680-4d9d-8ab2-e1d2b4ac806d

Buttons, lid, Start power menu
- [ ] Power button action: 7648efa3-dd9c-4e3e-b566-50f929386280
- [ ] Sleep button action: 96996bc0-ad50-47ec-923b-6f41874dd9eb
- [ ] Lid close action: 5ca83367-6e45-459f-a27b-476b1d01c936
- [ ] Show Hibernate / Sleep / Lock (3 settings): `...\Explorer\FlyoutMenuSettings` ShowHibernateOption, ShowSleepOption, ShowLockOption

Processor and USB
- [ ] Performance decrease policy: 40fbefc7-2e9d-4d25-a185-0cfd8574bac6
- [ ] Performance increase threshold: 06cadf0e-64ed-448a-8927-ce7bf90eb35d
- [ ] Performance decrease threshold: 12a0ab44-fe28-4fa9-b3bd-4b64f44960a6
- [ ] USB hub selective suspend timeout: 0853a681-27c8-4100-a2fd-82013e970683

Graphics
- [ ] Intel graphics power plan: 3619c3f2-afb2-4afc-b0e9-e7fef372de36
- [ ] AMD power slider overlay: 7ec1751b-60ed-4588-afb5-9819d3d77d90
- [ ] ATI PowerPlay: 191f65b5-d45c-4a4f-8aae-1ab8bfd980e6
- [ ] Switchable graphics GPU preference: a1662ab2-9d34-4e53-ba8b-2639b9e20857

Multimedia
- [ ] When sharing media: 03680956-93bc-4294-bba6-4e0f09bb717f
- [ ] Video playback quality bias: 10778347-1370-4ee0-8bbd-33bdacaade49
- [ ] When playing video: 34c7b99f-9a6d-4b3c-8dc7-b6693b78cef4

Battery and Energy Saver
- [ ] Critical battery notification: 5dbb7c9f-38e9-40d2-9749-4f8a0e9f640f
- [ ] Critical battery action: 637ea02f-bbcb-4015-8e2c-a1c7b9c0b546
- [ ] Critical battery level: 9a66d8d7-4ff7-4ef9-b5a2-5a326ca2a469
- [ ] Low battery notification: bcded951-187b-4d05-bccc-f7e51960c258
- [ ] Low battery action: d8742dcb-3e6a-4b3c-b3fe-374623cdcf06
- [ ] Low battery level: 8183ba9a-e910-48da-8769-14ae6dc1170a
- [ ] Reserve battery level: f3c5027d-cd16-4930-aa6b-90db844a8f00
- [ ] Energy Saver battery level: e69653ca-cf7f-4f05-aa73-cb833fa90ad4
- [ ] Energy Saver brightness: 13d09884-f74e-474a-a852-b6bde8ad03a8
- [ ] Energy Saver policy: 5c5bb349-ad29-4ee2-9d0b-2b25270f7a81

### Partial: WinBlast applies fixed values or presets, no free AC/DC editor

Min CPU state, max CPU state, cooling policy, boost mode, increase policy, EPP, core parking min, core parking max, PCIe ASPM, USB selective suspend, USB 3 link power.

Covered: plan selection, hibernation on/off, Fast Startup, Power Throttling.

## 3. Privacy & Security

Missing
- [ ] UAC level: `HKLM\...\Policies\System` ConsentPromptBehaviorAdmin, PromptOnSecureDesktop
- [ ] Smart App Control: `HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy` VerifiedAndReputablePolicyState
- [ ] PowerShell execution policy: `...\PowerShell\1\ShellIds\Microsoft.PowerShell` ExecutionPolicy
- [ ] Choose where to get apps: `HKLM\...\CurrentVersion\Explorer` AicEnabled
- [ ] Automatic Maintenance: `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\Maintenance` MaintenanceDisabled
- [ ] Workstation locking: `HKLM\...\Winlogon` DisableLockWorkstation (WinBlast has only NoLockScreen)
- [ ] Notepad AI: `HKLM\SOFTWARE\Policies\WindowsNotepad` DisableAIFeatures
- [ ] Store suggestions in search: `HKCU\...\SearchSettings` IsStoreSuggestionsEnabled
- [ ] Suggested apps in Share: `HKCU\...\CurrentVersion\CDP` EnablePromotionalAppsForShare
- [ ] Get Started app at sign-in: `...\Policies\Microsoft\Windows\CloudContent` DisableGetStarted
- [ ] Settings Home page: `HKLM\...\Policies\Explorer` SettingsPageVisibility
- [ ] Narrator online services: `HKCU\Software\Microsoft\Narrator\NoRoam` OnlineServicesEnabled
- [ ] Narrator scripting: same key, ScriptingEnabled
- [ ] Ads and suggestions master switch (Allow / Deny / Custom)

Partial / different
- [ ] **WPBT: value name misspelled, see section 7**
- [ ] Wi-Fi Sense: lacks `PolicyManager\default\WiFi\AllowWiFiHotSpotReporting` and `AllowAutoConnectToWiFiSenseHotspots`
- [ ] CPSS consent mirrors (3 settings): `HKCU\...\CPSS\Store\` AdvertisingInfo, ImproveInkingAndTyping, InkingAndTypingPersonalization
- [ ] Diagnostics: lacks `HKCU\...\Diagnostics\DiagTrack` ShowedToastAtLevel
- [ ] Copilot key: Winhance also covers `HKLM\...\Explorer\CopilotKey`; WinBlast uses the HKCU policy key
- [ ] Paint AI (5 settings): the two programs write different policy keys for the same values. Which one Paint reads is unverified.

## 4. Notifications

Missing. NS = `HKCU\...\CurrentVersion\Notifications\Settings`
- [ ] All notifications: `HKCU\...\PushNotifications` ToastEnabled
- [ ] Notification sounds: `NS` NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND
- [ ] On the lock screen: `NS` NOC_GLOBAL_SETTING_ALLOW_TOASTS_ABOVE_LOCK, `PushNotifications` LockScreenToastEnabled
- [ ] Reminders and VoIP on the lock screen: `NS` NOC_GLOBAL_SETTING_ALLOW_CRITICAL_TOASTS_ABOVE_LOCK
- [ ] Bell icon: `HKCU\...\Explorer\Advanced` ShowNotificationIcon
- [ ] Display time: `HKCU\Control Panel\Accessibility` MessageDuration (26300+)
- [ ] USB connection: `HKCU\Software\Microsoft\Shell\USB` NotifyOnUsbErrors (26300+)
- [ ] Capability access: `NS\Windows.SystemToast.CapabilityAccess` Enabled
- [ ] Startup app: `NS\Windows.SystemToast.StartupApp` Enabled
- [ ] Security and Maintenance: `NS\Windows.SystemToast.SecurityAndMaintenance` Enabled
- [ ] Clock change: `HKCU\Control Panel\Desktop` DstNotification
- [ ] App location requests: `...\ConsentStore\location` ShowGlobalPrompts
- [ ] Windows Security: `...\Windows Defender Security Center\Notifications` DisableNotifications, DisableEnhancedNotifications

## 5. Sound

Missing
- [ ] Narrator ducking: `HKCU\Software\Microsoft\Narrator\NoRoam` DuckAudio
- [ ] Voice activation: `HKLM\...\SpeechOneCore\Settings` AgentActivationEnabled
- [ ] Last used voice activation: same key, AgentActivationLastUsed
- [ ] Accessibility activation sounds: `HKCU\Control Panel\Accessibility` Sound on Activation
- [ ] Accessibility warning sounds: same key, Warning Sounds

Partial: startup sound lacks `HKLM\...\EditionOverrides` UserSetting_DisableStartupSound.

## 6. Gaming & Performance

General
- [ ] Storage Sense options (4 settings), `HKCU\...\StorageSense\Parameters\StoragePolicy`: temporary files (04, 26300+), schedule (2048), Recycle Bin (08, 256), Downloads (32, 512). WinBlast can only turn Storage Sense off.
- [ ] Archive apps: `HKLM\SOFTWARE\Policies\Microsoft\Windows\Appx` AllowAutomaticAppArchiving
- [ ] Search entire file system: `HKCU\...\Explorer\Search\Preferences` WholeFileSystem
- [ ] WebView2 in Windows Search: FeatureManagement override 1694661260
- [ ] App tabs in Alt+Tab: `HKCU\...\Explorer\Advanced` MultiTaskingAltTabFilter
- [ ] System Protection on/off (WinBlast creates restore points but has no on/off control)

Graphics
- [ ] MMCSS Games GPU Priority: `...\SystemProfile\Tasks\Games` GPU Priority (mmcss_gpu_priority writes only Priority)
- [ ] Auto HDR: DirectXUserGlobalSettings, AutoHDREnable
- [ ] Desktop composition: CompositionPolicy
- [ ] Automatic color management per monitor: `...\GraphicsDrivers\MonitorDataStore` AutoColorManagementEnabled

Visual effects and accessibility
- [ ] Visual effects preset: `HKCU\...\Explorer\VisualEffects` VisualFXSetting
- [ ] Save taskbar thumbnails: `HKCU\...\DWM` AlwaysHibernateThumbnails
- [ ] Thumbnails instead of icons: `HKCU\...\Explorer\Advanced` IconsOnly
- [ ] Window contents while dragging: `HKCU\Control Panel\Desktop` DragFullWindows
- [ ] Font smoothing: `HKCU\Control Panel\Desktop` FontSmoothing
- [ ] Always show scrollbars: `HKCU\Control Panel\Accessibility` DynamicScrollbars (26300+)

Services with no catalog tweak (all changeable by hand in the Services tab)
- [ ] Print Spooler (Spooler)
- [ ] Connected Devices Platform (CDPSvc; WinBlast handles only CDPUserSvc)
- [ ] Program Compatibility Assistant (PcaSvc)
- [ ] Windows Insider (wisvc)
- [ ] Phone (PhoneSvc)
- [ ] Mixed Reality OpenXR (MixedRealityOpenXRSvc)
- [ ] Mobile Hotspot (icssvc)
- [ ] SMS Router (SmsRouter)
- [ ] Parental Controls (WpcMonSvc)
- [ ] Payments and NFC (SEMgrSvc)
- [ ] Spot Verifier (svsvc)
- [ ] Remote Access Connection Manager (RasMan)
- [ ] Remote Access Auto Connection (RasAuto)
- [ ] Remote Desktop Services (TermService)
- [ ] Remote Desktop Configuration (SessionEnv)
- [ ] Remote Desktop port redirector (UmRdpService)
- [ ] Biometric (WbioSrvc)
- [ ] Touch Keyboard (TabletInputService / TextInputManagementService, plus IsInputAppPreloadEnabled)
- [ ] Telephony (TapiSrv)
- [ ] Sensor Monitoring (SensrSvc)
- [ ] Sensor Data (SensorDataService)

Partial
- [ ] DNS: no DNS over HTTPS, custom template, or IPv6
- [ ] Smart Card: lacks ScDeviceEnum and SCPolicySvc
- [ ] Recall tasks: Winhance uses `WindowsAI\RecallConfiguration` and `RecallPipeline`; WinBlast uses `WindowsAI\Recall\PolicyConfiguration` and `InitialConfiguration`. No WindowsAI tasks exist on the dev PC, so neither set is verified.
- [ ] VBS / HVCI: Winhance also writes Locked and WasEnabledBy

## 7. WinBlast bugs found while comparing (confirmed in code; tweaks not run)

- [ ] `disable_wpbt_execution` (system_deep_opt.toml:965) writes `DisableWpbExecution`. Windows reads `DisableWpbtExecution` (smss.exe contains only that spelling), so the tweak does nothing while showing as applied.
- [ ] `enable_windowed_game_optimizations` (gaming_latency_ultra.toml) writes DWORD 1 to `DirectXUserGlobalSettings`, which Windows stores as text such as `SwapEffectUpgradeEnable=1;`. It overwrites the user's VRR / Auto HDR options and conflicts with `enable_directx_windowed_game_optimizations`, which handles it correctly. It is in Easy Mode.

## 8. Structural gaps

- [ ] Multi-choice settings (dropdown or number). WinBlast tweaks are on/off, so it cannot express update policy, timeouts, UAC, hover time and similar.
- [ ] Separate plugged-in / on-battery editor for power settings
- [ ] Individual switches for bundled tweaks: visual effects, Edge AI, Office AI, camera / mic / account / diagnostics, accessibility hotkeys
