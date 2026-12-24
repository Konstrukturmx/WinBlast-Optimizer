<div align="center">

<img src="docs/screenshots/icon.png" alt="WinBlast Optimizer icon" width="96" />

# WinBlast Optimizer

**A Windows optimizer that measures before it changes anything, and can undo everything it changes.**

[![Latest release](https://img.shields.io/github/v/release/Konstrukturmx/WinBlast-Optimizer?style=for-the-badge&color=6366f1&label=release)](https://github.com/Konstrukturmx/WinBlast-Optimizer/releases/latest)
[![VirusTotal](https://img.shields.io/badge/VirusTotal%20(v2.0.0)-1%2F69%20(heuristic)-eab308?style=for-the-badge&logo=virustotal&logoColor=white)](https://www.virustotal.com/gui/file/ea6334259a4b86174b93c9a5d17eccac3e12c4406eaa155c649ad75b9682ffde)
[![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D6?style=for-the-badge&logo=windows&logoColor=white)](#-prerequisites)
[![Rust](https://img.shields.io/badge/Rust-Slint%201.19-DEA584?style=for-the-badge&logo=rust&logoColor=white)](#-build-from-source)
[![License: MIT](https://img.shields.io/badge/license-MIT-22c55e?style=for-the-badge)](LICENSE)

[**⬇ Download v2.0.0**](https://github.com/Konstrukturmx/WinBlast-Optimizer/releases/latest) &nbsp;·&nbsp; [What's new](#-whats-new-in-200) &nbsp;·&nbsp; [Prerequisites](#-prerequisites) &nbsp;·&nbsp; [Changelog](CHANGELOG.md) &nbsp;·&nbsp; [Security](SECURITY.md)

<br/>

<img src="docs/screenshots/dashboard.png" alt="WinBlast Optimizer 2.0 Home page: system health, live CPU and RAM, last changes, category breakdown and before/after impact" width="100%" />

<sub>Screenshots are from a real PC (Ryzen 5 7600, RTX 5070, Windows 11 build 26300). They show version 2.0.0. Nothing in them is simulated.</sub>

</div>

---

## ✨ Why WinBlast Optimizer

<table>
<tr>
<td width="33%" valign="top">

### ↩️ Undo you can trust
Every change is written to a local SQLite ledger **before** it is made, with the exact previous registry type and bytes. Undo restores *your* value, not a guess. A crash or power cut mid-apply is recovered at the next start.

</td>
<td width="33%" valign="top">

### 📏 Only real data
Temperatures, disk wear, TBW, latency and benchmarks come from the hardware and Windows APIs. When a value can't be read, WinBlast0 says **N/A** or **Requires admin**, never a made-up number.

</td>
<td width="33%" valign="top">

### 🎛️ 216 audited tweaks
Privacy, telemetry, gaming, latency, power, network, storage and UI tweaks. Each one shows its risk level, what it breaks and its current state before you apply it.

</td>
</tr>
<tr>
<td valign="top">

### 🔒 Locked down
The tweak catalog is built into the signed exe. Updates are HTTPS-only and install only with a manifest signed by a release key that names exactly that file. Windows tools run from System32 by full path.

</td>
<td valign="top">

### 💽 Disk health that works
NVMe SMART log page and a vendor-unit table for SATA SSDs give real health %, lifetime writes, power-on hours and temperature.

</td>
<td valign="top">

### 🌍 8 languages, 8 pages
English, Türkçe, Deutsch, Français, Español, Русский, 简体中文 and 日本語. 4 signature themes, 4 classic schemes with dark/light, 5 shape styles, zoom and a Reduced motion switch.

</td>
</tr>
</table>

---

## 📸 Tour

<table>
<tr>
<td width="50%"><img src="docs/screenshots/tweaks.png" alt="All tweaks: 216 tweaks with categories, risk filter and the state of each one" /><p align="center"><b>Tweaks</b>: 216 tweaks with risk, what each one breaks, live state and Inspect</p></td>
<td width="50%"><img src="docs/screenshots/privacy.png" alt="Privacy tab with the hosts file and telemetry service audit and the state of each privacy tweak" /><p align="center"><b>Tweaks → Privacy</b>: telemetry audit and hosts blocking</p></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/cooling.png" alt="Cooling page with modes, fan speeds, heat guard and what the last mode changed" /><p align="center"><b>Cooling</b>: modes, fan speeds, heat guard and what a mode changed</p></td>
<td width="50%"><img src="docs/screenshots/ram-cleaner.png" alt="RAM cleaner with six memory areas to choose from and the automatic mode switched off" /><p align="center"><b>Health → RAM cleaner</b>: you choose the memory areas; automatic cleaning is off by default</p></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/disk-health.png" alt="Disk health with an NVMe health percentage, lifetime writes, power-on hours and temperature" /><p align="center"><b>Health → Disk Health</b>: SMART wear, lifetime writes and power-on hours, or N/A</p></td>
<td width="50%"><img src="docs/screenshots/hardware.png" alt="Hardware tab with CPU cores, timers, power plans and firmware security" /><p align="center"><b>Health → Hardware</b>: CPU cores, timers, power plans, firmware and security</p></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/backup-undo.png" alt="History page with restore points and the list of recorded changes" /><p align="center"><b>History</b>: restore points and an undo entry for each change</p></td>
<td width="50%"><img src="docs/screenshots/settings.png" alt="Settings page with language, themes, shapes and zoom" /><p align="center"><b>Settings</b>: language, themes, shape, zoom and more</p></td>
</tr>
</table>

---

## 🆕 What's new in 2.0.0

- **Eight pages instead of the long sidebar**: Home, Tweaks, Apps, Gaming, Cooling, Health, History and Settings, with a search over pages, actions and tweaks (Ctrl+K). The program is now called **WinBlast Optimizer**; `winblast0.exe`, its data folders and your undo history stay the same.
- **First start**: on a PC without WinBlast settings, three questions suggest a set of tweaks and list every value that would change. Nothing changes before *Apply*, and *Skip* is always there. If you update and never changed a WinBlast setting, you may see it once too.
- **Undo is clearer**: *Off* puts back the value from before WinBlast changed it; *Reset to Windows defaults* is separate and can be undone too. Each tweak says beforehand whether it can be undone. After an update or another program puts old values back, Home tells you and offers *Restore*.
- **See it before, check it after**: the preview shows the value Windows has now next to the new one, each applied tweak is read back, and one that fails no longer stops the rest. **Prove it** measures timer latency, memory, running programs and start-up time before and after, and says "no measurable change" when there is none.
- **RAM cleaner** (replaces "Trim memory"): you choose the memory areas, and every result is measured before and after. The automatic mode is off by default.
- **Named profiles in the tray**, such as Work and Gaming. The window lists what a switch would change and asks before it changes any tweak.
- **CPU and GPU clocks** on the Cooling page. Automatic cooling uses them to notice load and heat throttling.
- **Install and uninstall from Settings**, or keep using the portable exe. There is also a **command line**: `winblast0 cli scan | apply | undo | export`.
- **Expert tweaks**: nine tweaks that weaken a Windows protection are hidden until you switch them on in Settings, and no preset picks them.
- **Smaller and lighter**: the program file is about 67 MB instead of 92 MB, and next to the clock it used about 90 MB of memory instead of about 260 MB on the test PC.
- **Removed**: the Goal Planner, FPS Benchmark, Game Overlay and Game Suitability pages, and 12 tweaks that did nothing on current Windows or repeated another one. Changes they made can still be undone from the history.
- More in the [changelog](CHANGELOG.md).

**Updating:** 1.9.4 updates itself. **1.9.2 and 1.9.3 can't update themselves** because of a fault in those versions: download 2.0.0 once by hand; it updates itself from then on.

**Tested:** on Windows 10 21H2 (build 19044, Hyper-V VM), 149 tweaks and 138 Windows settings were applied, read back and undone exactly, and the released 1.9.4 updated itself to this file. On Windows 11 26H2 (build 26300) only scanning, previews, sensors, the window and the tray were checked; **applying and undoing was not tested on Windows 11 for this version**. Not tested on a real laptop.

**Download check (v2.0.0):** `winblast0.exe` (67,152,800 bytes) — SHA-256 `EA6334259A4B86174B93C9A5D17ECCAC3E12C4406EAA155C649AD75B9682FFDE`, signed by CN=Konstrukturmx (thumbprint `070A70E017B5BB8F7A345688C82D8A578DAC404D`). [VirusTotal: 1 / 69 engines flag it](https://www.virustotal.com/gui/file/ea6334259a4b86174b93c9a5d17eccac3e12c4406eaa155c649ad75b9682ffde) (Gridinsoft, generic heuristic `Trojan.Heur!.00014023`, the same false positive as 1.9.0 to 1.9.4; the other 68 report it clean, 5 do not scan this file type; scanned 2026-12-24).

<details>
<summary><b>Older versions (1.7.0 to 1.9.4): what was new and download checks</b></summary>

### What's new in 1.9.4

- **In-app update works again**: since 1.9.2 every update was refused with "The downloaded file is WinBlast0 1.9.x, not newer than this one". Windows reported the running program's version for the newly copied file. The updater no longer reads the program's own version: it installs the latest release when its signed manifest matches the file and the signature is intact. **1.9.2 and 1.9.3 can't update themselves to 1.9.4** because the faulty check runs in the old program: download 1.9.4 once by hand; it updates itself from then on.
- **Reduced motion is on by default**: busy animations made WinBlast0 close on some old laptops and Windows 10 PCs. Reduced motion is now on for new users and is switched on once for everyone who updates. If you turn it off and WinBlast0 then crashes, closes by itself or shows no window within 15 seconds, the next start turns it back on and says why.
- **PawnIO installs itself**: the first time WinBlast0 runs as administrator and PawnIO is missing or older than 2.2.0, it installs the official setup that is built into the exe and tells you afterwards. If that fails, it downloads namazso's latest release from GitHub. Either setup runs only when Windows trusts its signature and the certificate is issued to namazso.eu. **Settings → PawnIO driver** turns this off and removes PawnIO.
- **CPU base clock on old PCs**: when Windows' usual source is empty, WinBlast0 now reads the clock Windows measures at boot, then the processor's own registers through PawnIO (Intel Nehalem and newer; AMD K10, Bulldozer, Jaguar and Zen), then WMI.
- **Sidebar scrolls on small screens**: the page list has a scrollbar you can drag, and the current page scrolls into view.
- **Undo and scanner fixes**: scheduled-task state is read correctly on every Windows language, a second Undo click no longer applies the old value again, failed service or task restores are reported, and an unreadable saved value stops undo with an error instead of setting a default. Old Intel CPUs no longer show temperatures based on an assumed 100 °C limit.
- More in the [changelog](CHANGELOG.md).

**Download check (v1.9.4):** `winblast0.exe` (91,675,552 bytes) — SHA-256 `5D73E5D25FFD14A35B63913E60A87B728FD16F5BB28F873C73BD318302FB6709`, signed by CN=Konstrukturmx (thumbprint `070A70E017B5BB8F7A345688C82D8A578DAC404D`), [VirusTotal: 1 / 67 engines flag it](https://www.virustotal.com/gui/file/5d73e5d25ffd14a35b63913e60a87b728fd16f5bb28f873c73bd318302fb6709) (Gridinsoft, generic heuristic `Trojan.Heur!.00014023`, the same false positive as 1.9.1 to 1.9.3; the other 66 report it clean, 6 do not scan this file type; scanned 2026-12-17).

### What's new in 1.9.3

- **Opens on older PCs**: on some Windows 10 PCs with an older graphics chip, WinBlast0 started and closed again without a window. PCs whose GPU cannot run the GPU renderer (no Direct3D 12 with resource binding tier 2, for example Intel HD 2000–5500), PCs with only Microsoft's display driver, and VMs now use the software renderer. If the GPU renderer still fails before the window appears, WinBlast0 starts once more with the software renderer.
- **Lighter on old PCs**: without the GPU renderer, shadows are off and busy animations update 12 times a second.
- **More reliable undo**: a change that fails half-way stays undoable, undo is recorded before it changes anything, and when the current state cannot be read WinBlast0 changes nothing instead of storing a guess.
- **UI**: *Restart PC now* asks for a second click, the sidebar and menus work with the keyboard, menus fit small windows, long texts no longer overlap.
- More in the [changelog](CHANGELOG.md).

**Download check (v1.9.3):** `winblast0.exe` (91,389,856 bytes) — SHA-256 `210227E600A296CFD3D833ACA4EDDC39927726D738C5D08A57F4964AFDF7B37A`, signed by CN=Konstrukturmx (thumbprint `070A70E017B5BB8F7A345688C82D8A578DAC404D`), [VirusTotal: 1 / 67 engines flag it](https://www.virustotal.com/gui/file/210227e600a296cfd3d833aca4eddc39927726d738c5d08a57f4964afdf7b37a) (Gridinsoft, generic heuristic `Trojan.Heur!.00014023`, the same false positive as 1.9.1 and 1.9.2; the other 66 report it clean, 6 do not scan this file type; scanned 2026-12-16).

### What's new in 1.9.1

- **Works out your hardware first**: at start-up WinBlast0 checks the processor, graphics cards and whether it runs on a desktop, laptop or virtual machine, then tries only the sensors that fit, with fallbacks. Controls your PC can't use say why instead of silently doing nothing.
- **Clearer modes**: **Default** keeps your own settings and Automatic never picks it. The new **Balanced** sits between Cool and Performance. On a Ryzen 5 7600 at full load: Silent 48 °C, Cool 57 °C, Balanced 62 °C, Performance 70 °C, Maximum 95 °C.
- **Calibrate** (Sensors → Temperatures) measures your own PC under load, picks the fastest clock limit that stays under each mode's temperature target, and puts every setting back.
- **PawnIO in one click**: the official signed installer is built in and runs only when you click Install.
- **More sensors**: AMD and Intel graphics cards next to NVIDIA, motherboard temperatures, fans and voltages, and laptop fan speeds (Lenovo, MSI, Acer and ThinkPad, next to ASUS, HP and Dell). All read-only. The new laptop fan readers have not been checked on a real laptop yet.
- **One theme menu** in the top bar with the same list as Settings.
- **Start-up and tray fixed**: the tray icon comes back when the taskbar was not ready or Explorer restarted, it shows the mode and CPU temperature, and the start-up task follows a newer WinBlast0.
- **Automatic fixed**: it could stay in a busier mode for good when the load wobbled around a threshold. It now also starts again after a crash of its monitor.
- More fixes are in the [changelog](CHANGELOG.md).

**Download check (v1.9.1):** `winblast0.exe` (90,586,528 bytes) — SHA-256 `9DE4ECC66BFD1F4C4AB68B36D6C631F6D3CF83D0937E1DBC7E5B7278AEF8FEC1`, signed by CN=Konstrukturmx (thumbprint `070A70E017B5BB8F7A345688C82D8A578DAC404D`), [VirusTotal: 1 / 67 engines flag it](https://www.virustotal.com/gui/file/9de4ecc66bfd1f4c4ab68b36d6c631f6d3cf83d0937e1dbc7e5b7278aef8fec1) (Gridinsoft, generic heuristic `Trojan.Heur!.00014023`, the same false positive as 1.9.0; the other 66 report it clean, 6 do not scan this file type; scanned 2026-12-12).

### What's new in 1.9.0

- **CPU temperature that is real** (Sensors): read straight from the processor through the signed [PawnIO](https://pawnio.eu) driver, on AMD (K8 to Zen 5, including each CCD) and Intel (package and hottest core). Without the driver it reads HWiNFO, Core Temp, AIDA64 or LibreHardwareMonitor when one of them runs. The fixed ACPI value many boards report (for example a constant 16.9 °C) is no longer shown as the CPU temperature.
- **Fixed: Balanced, Performance and Maximum let the CPU run at its temperature limit.** A **heat guard** steps any mode one level cooler at 88 °C and back after 30 s at 76 °C, a hidden "minimum CPU state 100 %" was removed from a tweak, and every mode except Balanced lets idle cores slow down (5 %).
- **Modes chosen by measurement**: on AMD, any maximum CPU state under 100 % turns boost off completely (47 °C vs 95 °C on a Ryzen 5 7600). Cool and Performance now limit the boost clock instead (about 1.1× and 1.2× the base clock), which on the test PC gave about 53 °C at 85 % of the speed instead of 95 °C.
- **Signature themes** (Settings → Theme): **Aurora** (northern-lights ribbons), **Neon Grid** (synthwave horizon grid), **Phosphor Terminal** (green or amber CRT) and **Paper & Ink** (warm paper, one vermilion accent), each with its own background, shapes and motion.
- **A theme gallery** with live previews; the four classic schemes each got their own atmosphere (glows, steel sheen, mint mist, sunset light) and keep their Dark/Light switch.
- **Smooth theme switching**, and every theme passes the WCAG AA contrast check. Moving backgrounds only run on the GPU renderer and stop with reduced motion.
- **From 1.8.2**: a small status pill in the header replaces the blocking progress overlay; layout, animation and translation fixes.
- **Fixed**: a WinBlast0 started minimized could get stuck in the tray; starting it again now brings the window back.

**Download check (v1.9.0):** `winblast0.exe` (85,929,888 bytes) — SHA-256 `93989ED2ACEA8CAC73D5AB5C4E8B6CF5868E2DA01C1BAC2EEFBE95399B025C6D`, signed by CN=Konstrukturmx (thumbprint `070A70E017B5BB8F7A345688C82D8A578DAC404D`), [VirusTotal: 1 / 67 engines flag it](https://www.virustotal.com/gui/file/93989ed2acea8cac73d5ab5c4e8b6cf5868e2da01c1bac2eefbe95399b025c6d) (Gridinsoft, generic heuristic `Trojan.Heur!.00014023`, a false positive; the other 66 report it clean, 6 do not scan this file type; scanned 2026-12-08).

### What's new in 1.8.1

- **Run at start-up** (Settings): WinBlast0 starts hidden next to the clock when you sign in, with administrator rights and without a UAC prompt. It uses a Task Scheduler task for your account, which the switch reads directly and deletes when you turn it off. The task follows the program file when you move it.
- **Big steps ask first**: removing AppX packages, OneDrive or Edge, disabling Windows features, batch-disabling start-up items, the telemetry buttons and clearing the changelog.
- **Keyboard and screen readers**: switches and chips work with Tab and Space/Enter and show a focus ring; check chips announce their state.
- **Small windows and long texts**: banners grow with their text, page headers scroll, fixed widths adapt to window size and zoom, and cut-off texts show a tooltip.
- **No guessed values**: sensor values that could not be read show "—" instead of an estimate, and undo never records a power value it could not read.
- **More than 15 bugs fixed**, among them a registry tree deleted without a complete backup, "Clean temp" trusting an unsafe TEMP folder, and one bad value resetting all settings; see the [changelog](CHANGELOG.md).

**Download check (v1.8.1):** `winblast0.exe` (81,377,184 bytes) — SHA-256 `ECF51E27D45121703DC2D0DBBE348431CE74F963F2613F2E3FFCBC574BEDD886`, signed by CN=Konstrukturmx (thumbprint `070A70E017B5BB8F7A345688C82D8A578DAC404D`), [VirusTotal: 0 / 68 engines flag it](https://www.virustotal.com/gui/file/ecf51e27d45121703dc2d0dbbe348431ce74f963f2613f2e3ffcbc574bedd886) (5 engines do not scan this file type; scanned 2026-12-02).

### What's new in 1.8.0

- **Windows settings**, a new page with choices instead of on/off tweaks: Windows Update (policy, pause, notifications, drivers), power values of the active plan, privacy and security, notifications, sound, gaming and performance, and 21 Windows services. Every choice shows its Windows default and the recommendation, is read back after writing and can be undone exactly. A setting that a policy controls is locked and says which policy. Anything that weakens protection asks first.
- **41 single switches** for visual effects, AI in Edge and Office, app permissions and accessibility shortcuts. The bundled tweaks stay.
- **Your own DNS servers** (IPv4 and IPv6), encrypted DNS on Windows 11, a check that names still resolve, and undo for every DNS change.
- **Instant Mode works without restarts.** Changes are passed to the running Windows, Explorer restarts by itself where needed, and tweaks that need a restart or sign-out are labelled and skipped (Normal Mode still changes them).
- **Profiles** carry the Windows settings; importing asks again for each risky one.
- **Fixed:** the WPBT tweak wrote a misspelled value, and the windowed-games tweak dropped the VRR and Auto HDR choices. Undo is refused when something else changed the same value later.
- **Fan speeds**: graphics card fans from the driver, chassis fans through HWiNFO, LibreHardwareMonitor or the ASUS, HP and Dell interfaces. Never estimated.
- **Tray**: optionally keeps running next to the clock, where only the automatic fan mode works.
- **Fan modes apply at once**, and **Automatic** follows the load of processor and graphics card within a few seconds; it cools when a trustworthy CPU sensor is hot.
- **More than 40 bugs fixed** in undo, sensors, security and repair tools; see the [changelog](CHANGELOG.md).

**Download check (v1.8.0):** `winblast0.exe` (80,109,472 bytes) — SHA-256 `149C22B9F0A5AD8BCDEE24B46B3F238C579D2F704CEB24A76A56666615B95C71`, signed by CN=Konstrukturmx (thumbprint `070A70E017B5BB8F7A345688C82D8A578DAC404D`), [VirusTotal: 0 / 68 engines flag it](https://www.virustotal.com/gui/file/149c22b9f0a5ad8bcdee24b46b3f238c579d2f704ceb24a76a56666615b95c71) (5 engines do not scan this file type; scanned 2026-12-01).

### What's new in 1.7.2

- **Cooling & fan modes** (Sensors → Temperatures): Silent, Cool, Balanced, Performance and Maximum, plus **Automatic**, which switches by CPU temperature (when a trustworthy sensor exists) or load. Without a signed kernel driver no app can set fan RPM directly, so the modes lower the heat the CPU and GPU make — turbo, max CPU state, Windows power mode, EPP, core parking, NVIDIA power limit, ASUS / Lenovo Legion fan modes — biggest effect first. Silent and Cool also switch off heat-adding tweaks. Everything is recorded and undoable.
- **Plain-language hover explanations** for every tweak and system action, in all 8 languages, with **heat / fan / speed dots** showing the estimated effect.
- **Fixed: reverting "Unpark All Cores" did nothing.** Undo now restores the exact earlier values in the power plan they came from, "Restore Stock Parking" restores Windows' own defaults, and the Cool / Silent modes let idle cores rest.

**Download check (v1.7.2):** `winblast0.exe` — SHA-256 `BC557EEFAB881456B929608CCB8079F9D315A51EEDCF23B9F9E3383B83F21959`, signed by CN=Konstrukturmx (thumbprint `070A70E017B5BB8F7A345688C82D8A578DAC404D`), [VirusTotal: 0 / 67 engines flag it](https://www.virustotal.com/gui/file/bc557eefab881456b929608ccb8079f9d315a51eedcf23b9f9e3383b83f21959) (5 engines do not scan this file type).

### What's new in 1.7.1

- **New text engine**: text stays sharp and on one straight line at 125 %/150 % display scaling, including on the card under the mouse (cards grow slightly on hover, and the old renderer broke words apart there). WinBlast0 now fits every letter to the pixel grid itself.
- **Settings → Text**: choose the font (Inter, Atkinson Hyperlegible, IBM Plex Sans, Noto Sans, Source Sans 3 or Segoe UI), the rendering (Sharp, Crisp, Smooth or Classic) and the contrast, with a live preview.
- **Chinese fixed**: the Chinese UI was missing characters (设置 showed as 置) and showed boxes for ⌄ ↩ ↺. It now uses a built-in Noto Sans SC.

Before/after pictures: [docs/text-engine](docs/text-engine/README.md).

### What's new in 1.7.0

- **Write-ahead undo ledger**: a change is recorded before it is made. In VM tests, 6 of 6 hard kills mid-apply recovered exactly, and 420 round trips with text, QWORD and binary values came back byte-for-byte.
- **Undo restores your previous values.** "Reset to Windows defaults" is a separate, confirmed button.
- **Security hardening**: built-in catalog only, signed-and-pinned updates, System32 tool paths, an atomic hosts file and a temp cleaner that no longer runs as SYSTEM.
- **Fake numbers removed**: no derived temperatures, fan RPM, fixed RAM latency, invented disk speeds or FPS tables. Pages show "Not scanned yet" until they have data.
- **NVMe SMART fixed**: the log-page query was wrong since the first version. A Kingston NVMe now shows 82 % / 37.6 TB written instead of 99 % / 0.10 TB.
- **26 pages → 17**, with tabs, a new Settings page and two-click confirmation on system-changing buttons.
- Slint 1.19 UI with embedded Inter and JetBrains Mono fonts, and a statically linked C runtime.

The full list is in the [changelog](CHANGELOG.md).

</details>

---

## 📋 Prerequisites

| | Requirement | Notes |
|---|---|---|
| 🪟 | **Windows 10 22H2 or Windows 11, 64-bit** | 2.0.0 was tested on Windows 10 build 19044 (Hyper-V VM); on Windows 11 build 26300 everything except applying and undoing. Tweaks that don't apply to your build are marked *N/A*. |
| 🛡️ | **Administrator account** | Needed to change system settings and to read SMART data. Without admin rights WinBlast0 opens in inspection mode and shows *Requires admin*. |
| 🎨 | **Any GPU with DirectX 12 / Vulkan** *(optional)* | Used for smooth rendering. It also runs without a GPU (VMs, Remote Desktop) using software rendering. |
| 🧩 | **Nothing else to install** | Single portable `.exe`; the C runtime is linked in. PowerShell 5.1, `powercfg`, `schtasks` and `curl` ship with Windows. |
| 🌡️ | **[PawnIO](https://pawnio.eu)** *(optional, recommended)* | Signed driver for the exact CPU temperature and the motherboard sensors. The official installer is built in. Since 1.9.4 WinBlast0 installs it by itself the first time it runs as administrator (it falls back to namazso's latest GitHub release, and either setup runs only with a trusted signature from namazso.eu); **Settings → PawnIO driver** turns this off and removes it. Without it, a running HWiNFO, Core Temp, AIDA64 or LibreHardwareMonitor is used; with none, the CPU temperature shows "—" and the heat guard waits. |
| 🌐 | **Internet** *(optional)* | Only for the update check, DNS ping tests and the WinGet installer tab (needs [WinGet](https://learn.microsoft.com/windows/package-manager/winget/)). |

> **About the signature.** `winblast0.exe` is Authenticode-signed with the project's own *self-signed* certificate (thumbprint `070A70E017B5BB8F7A345688C82D8A578DAC404D`) and a DigiCert timestamp. Windows SmartScreen may say *"Windows protected your PC / Unknown publisher"* the first time; choose **More info → Run anyway**. Always check the SHA-256 against the release page.

---

## 🚀 Getting started

1. Download **`winblast0.exe`** from the [latest release](https://github.com/Konstrukturmx/WinBlast-Optimizer/releases/latest).
2. Verify it (PowerShell):
   ```powershell
   (Get-FileHash .\winblast0.exe -Algorithm SHA256).Hash   # compare with winblast0.exe.sha256
   Get-AuthenticodeSignature .\winblast0.exe | Format-List SignerCertificate, TimeStamperCertificate
   ```
3. Run it. Accept the UAC prompt for full functionality.
4. Press **Scan System**. Nothing changes until you apply something; in *Normal* mode switches are staged until you press **Apply**.
5. Before larger changes, use **History → Create Restore Point**. Every applied tweak can be undone there or from its own row.

WinBlast0 keeps its data in `C:\ProgramData\WinBlast0` (undo ledger, update staging) and your settings in `%LOCALAPPDATA%\WinBlast0`. "Run at start-up" adds a copy in `C:\Program Files\WinBlast0`.

### Install or keep it portable (2.0)

The downloaded `winblast0.exe` runs as it is. To install it, open **Settings → Install on this PC** (needs administrator rights): it copies the program to `C:\Program Files\WinBlast0`, adds *WinBlast Optimizer* to the Start menu and to Windows' list of installed apps. Only a signed WinBlast0 release is installed. Your undo history and settings stay where they are.

To remove it, use **Settings → Uninstall** or *Uninstall* in Windows' Settings → Apps. It asks before it changes anything: whether to undo the changes WinBlast made first (it says how many it can and cannot undo), and whether to keep the undo history and settings (kept by default; keep them if you may install WinBlast again and want to undo its changes then). Then it removes the program, the shortcut, the Apps entry and the start-up task. The running program file is deleted by Windows at the next restart. `winblast0.exe uninstall /quiet` asks nothing, keeps your changes and the history.

A portable copy that was never installed is removed by turning "Run at start-up" off and deleting the exe and the folders above; undo your changes first if you want them reverted.

### Command line

The same `winblast0.exe` runs without a window when the first word is `cli`. Output goes to the terminal that started it, in the language you chose in Settings. `scan`, `export` and every `--dry-run` only read; `apply` and `undo` change Windows and must run in an administrator terminal (the command line never asks for UAC itself).

| Command | What it does |
|---|---|
| `winblast0 cli scan [--json]` | State of every tweak: applied, partly applied, not applied or not applicable, with its risk |
| `winblast0 cli apply <id>... [--dry-run] [--expert]` | Applies the tweaks as one batch and reads each back. `--dry-run` prints the value now and the value it would set for every action, and changes nothing. Tweaks that weaken a Windows protection (Expert) are refused without `--expert` |
| `winblast0 cli undo <id>... \| --all [--dry-run]` | Undoes tweaks from the undo history, newest change first; `--all` undoes every tweak with a recorded change |
| `winblast0 cli export --json [<file>]` | Writes the scan and the undo history (with Windows build, catalog version, batch and read-back of each change) as JSON |
| `winblast0 cli help` | Usage |

Exit codes: 0 done, 1 a tweak failed (the others still ran), 2 wrong usage, 3 needs administrator rights. `--json` output uses ids and English names only. Windows does not wait for a program of the window kind, so a shell may show its prompt before the output: use `start /wait winblast0.exe cli scan` in cmd or `Start-Process -Wait -NoNewWindow .\winblast0.exe 'cli scan'` in PowerShell when a script needs the result or the exit code. Changes made from the command line are in the undo history of the window, and the command line may run while the window is open. `undo` handles catalog tweaks only; thermal modes, DNS and Windows settings are undone in the window.

---

## 🛠️ Build from source

```powershell
# Requirements: Rust (stable, MSVC toolchain) + Visual Studio Build Tools with the Windows SDK
git clone https://github.com/Konstrukturmx/WinBlast-Optimizer.git
cd WinBlast-Optimizer
cargo build --release          # target\release\winblast0.exe
cargo test --workspace --all-targets   # 842 tests, none of them change your system
```

- Tests run against `SandboxEnv`, an in-memory Windows model. Tests that change a real system are behind `--features vm-tests` and run only in a disposable VM.
- `cargo clippy --workspace --all-targets -- -D warnings` must stay clean.
- Architecture, conventions and how to add a tweak: [DEVELOPMENT.md](DEVELOPMENT.md).

---

## 🔐 Security & privacy

- No telemetry, no accounts, no analytics. The only network calls are the ones listed under Prerequisites.
- Updates come only from this repository's releases, over HTTPS, and need a manifest signed with a release key that names exactly the downloaded file.
- Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md).

---

## 📜 License & credits

WinBlast Optimizer is released under the [MIT License](LICENSE).
UI built with [Slint](https://slint.dev) under the Slint Royalty-Free Desktop License. Fonts: [Inter](https://rsms.me/inter/) and [JetBrains Mono](https://www.jetbrains.com/lp/mono/) (SIL OFL 1.1, see `ui/fonts/`). SATA wear-attribute units follow the [smartmontools](https://www.smartmontools.org/) drive database. CPU temperature through [PawnIO](https://pawnio.eu) by namazso: its unmodified 2.2.0 installer ([driver source](https://github.com/namazso/PawnIO), [installer source](https://github.com/namazso/PawnIO.Setup)) is included under GPL-2.0 (`assets/pawnio/COPYING.GPL-2.0`) and runs by itself on the first start as administrator unless **Settings → PawnIO driver** is off; its signed modules in `assets/pawnio/` are from [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules) 0.2.12 under LGPL-2.1 (`assets/pawnio/COPYING.LGPL-2.1`).

<div align="center"><sub>Use at your own risk: back up and create a restore point before making system changes.</sub></div>
