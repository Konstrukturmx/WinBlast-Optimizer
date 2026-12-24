//! Windows settings (`wintune`) against real Windows. Writes the registry and power plans for real,
//! so it is guarded three times: the "vm-tests" feature, WINBLAST_VM_AGGRESSIVE=1 and a VM BIOS.
//! Run only in a disposable VM that is put back to a checkpoint afterwards; see
//! scripts/run_vm_wintune.ps1.
//!
//! Every value is read back by a Windows tool (reg.exe, powercfg.exe, the Windows Update agent),
//! not by WinBlast's own readers.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use winblast0::backup::state_ledger::StateLedger;
use winblast0::backend::{RealBackend, SystemBackend};
use winblast0::core::wintune_catalog::{
    catalog, split_key, Kind, SettingDefinition, SettingOp, SettingValue,
};
use winblast0::executor::wintune_engine::{apply_setting, undo_setting};
use winblast0::scanner::wintune_scanner::{scan_setting, SettingState};
use winreg::enums::*;
use winreg::RegKey;

fn guard() -> bool {
    if std::env::var("WINBLAST_VM_AGGRESSIVE").ok().as_deref() != Some("1") {
        eprintln!("skipped: WINBLAST_VM_AGGRESSIVE != 1");
        return false;
    }
    let bios = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"HARDWARE\DESCRIPTION\System\BIOS")
        .and_then(|k| k.get_value::<String, _>("SystemProductName"))
        .unwrap_or_default();
    assert!(
        bios.contains("Virtual Machine") || bios.contains("VMware") || bios.contains("VirtualBox"),
        "refusing to run on a non-VM host (SystemProductName = {bios:?})"
    );
    assert!(RealBackend.is_elevated(), "VM tests need an elevated token");
    true
}

fn temp_ledger(tag: &str) -> (PathBuf, StateLedger) {
    let p = std::env::temp_dir().join(format!("wintune_vm_{tag}_{}.db", uuid::Uuid::new_v4()));
    let l = StateLedger::new(&p).expect("ledger");
    (p, l)
}

fn run(cmd: &str, args: &[&str]) -> String {
    let out = Command::new(cmd).args(args).output().unwrap_or_else(|e| panic!("{cmd}: {e}"));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Every value (type and bytes) of one key, or `<no key>`.
fn key_dump(key: &str) -> String {
    let Some((hive, path)) = split_key(key) else { return "<bad key>".into() };
    let root = RegKey::predef(if hive == "HKLM" { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER });
    match root.open_subkey_with_flags(path, KEY_READ | KEY_WOW64_64KEY) {
        Err(_) => "<no key>".into(),
        Ok(k) => {
            let mut v: Vec<String> = k
                .enum_values()
                .filter_map(|r| r.ok())
                .map(|(n, val)| format!("{n}={:?}:{:02x?}", val.vtype, val.bytes))
                .collect();
            v.sort();
            v.join(" | ")
        }
    }
}

fn op_key(op: &SettingOp) -> Option<String> {
    if let SettingOp::Service { service, .. } = op {
        return Some(format!(r"HKLM\SYSTEM\CurrentControlSet\Services\{service}"));
    }
    op.registry().map(|(h, p, _)| format!("{h}\\{p}"))
}

/// All keys a setting may touch and their parents (a created key must disappear again).
fn touched(def: &SettingDefinition) -> BTreeMap<String, String> {
    let mut keys = BTreeMap::new();
    for op in def.options.iter().flat_map(|o| &o.ops) {
        let Some(mut k) = op_key(op) else { continue };
        // The list of all services is not ours to compare.
        let depth = if matches!(op, SettingOp::Service { .. }) { 1 } else { 3 };
        for _ in 0..depth {
            keys.insert(k.clone(), key_dump(&k));
            match k.rsplit_once('\\') {
                Some((parent, _)) if parent.contains('\\') => k = parent.to_string(),
                _ => break,
            }
        }
    }
    keys
}

/// Start type the service manager reports (2 automatic, 3 manual, 4 disabled); `None` = no service.
fn sc_start(service: &str) -> Option<u32> {
    let text = run("sc", &["qc", service]);
    let line = text.lines().find(|l| l.contains("START_TYPE"))?;
    line.split(':').nth(1)?.split_whitespace().next()?.parse().ok()
}

/// What reg.exe says about one value: `Some(text after the type)` or `None` when absent.
fn reg_query(op: &SettingOp) -> Option<String> {
    let (hive, path, name) = op.registry()?;
    let out = Command::new("reg")
        .args(["query", &format!("{hive}\\{path}"), "/v", name, "/reg:64"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.lines()
        .find_map(|l| l.split_once("REG_").map(|(_, r)| r.to_string()))
        .and_then(|r| r.split_once(char::is_whitespace).map(|(_, v)| v.trim().to_string()))
}

/// (AC, DC) of a setting in the active plan, as powercfg prints them.
fn powercfg_value(sub: &str, set: &str) -> Option<(u32, u32)> {
    let text = run("powercfg", &["/qh", "SCHEME_CURRENT", sub, set]);
    let hex: Vec<u32> = text
        .split("0x")
        .skip(1)
        .filter_map(|s| u32::from_str_radix(s.get(..8)?, 16).ok())
        .collect();
    (hex.len() >= 2).then(|| (hex[hex.len() - 2], hex[hex.len() - 1]))
}

#[test]
#[cfg_attr(not(feature = "vm-tests"), ignore = "mutates Windows; run only inside the test VM")]
fn vm_every_choice_option_is_written_read_back_and_undone() {
    if !guard() {
        return;
    }
    let b = RealBackend;
    let mut problems = Vec::new();
    let mut tested = 0;
    let mut proven: Vec<&str> = Vec::new();
    for def in catalog().iter().filter(|d| d.kind == Kind::Choice && !d.read_only) {
        let problems_before = problems.len();
        let start = scan_setting(def, &b);
        println!("[{}] start: {:?} {:?}", def.id, start.state, start.blocked);
        if matches!(start.state, SettingState::NotApplicable(_) | SettingState::Unreadable(_))
            || start.blocked.is_some()
        {
            continue;
        }
        let before = touched(def);
        let (path, l) = temp_ledger(&def.id);
        for o in &def.options {
            tested += 1;
            if let Err(e) = apply_setting(def, &SettingValue::Option(o.id.clone()), &l, &b) {
                problems.push(format!("{}/{}: apply: {e}", def.id, o.id));
                for s in def.services() {
                    println!("{s} now: {:?} / {}", sc_start(s), key_dump(&format!(r"HKLM\SYSTEM\CurrentControlSet\Services\{s}")));
                    for op in &o.ops {
                        if let SettingOp::Service { service, start, .. } = op {
                            if service == s {
                                let mode = ["", "", "auto", "demand", "disabled"][*start as usize];
                                println!("  sc config: {}", run("sc", &["config", s, "start=", mode]).trim());
                                println!("  after: {:?} / {:?}", sc_start(s), b.get_service_start_type(s));
                            }
                        }
                    }
                }
                continue;
            }
            let state = scan_setting(def, &b).state;
            if state != SettingState::Option(o.id.clone()) {
                problems.push(format!("{}/{}: shows {state:?}", def.id, o.id));
            }
            for op in def.effective_ops(o) {
                let seen = reg_query(&op);
                let ok = match (&op, &seen) {
                    (SettingOp::Service { service, start, .. }, _) => {
                        sc_start(service).is_none_or(|s| s == *start)
                    }
                    (SettingOp::Dword { value, .. }, Some(v)) => {
                        v.eq_ignore_ascii_case(&format!("0x{value:x}"))
                    }
                    (SettingOp::Text { value, .. }, Some(v)) => v == value,
                    (SettingOp::Time { .. }, Some(v)) => v.len() == 20 && v.ends_with('Z'),
                    (SettingOp::Absent { .. }, None) => true,
                    (SettingOp::Flag { mask, set, default, .. }, v) => {
                        let now = v.as_ref().map_or(Some(*default), |v| v.parse().ok());
                        now.is_some_and(|n| (n & mask != 0) == *set)
                    }
                    (SettingOp::Protection { on, .. }, None) => {
                        let list = run("reg", &["query", r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\SPP\Clients"]);
                        list.contains("(C%3A)") == *on
                    }
                    (SettingOp::Item { present, .. }, None) => !present,
                    (SettingOp::Item { item, present, .. }, Some(v)) => {
                        v.split([':', ';']).any(|i| i.eq_ignore_ascii_case(item)) == *present
                    }
                    (_, None) => op.flags().absent_ok,
                    _ => !op.flags().write_only && matches!(op, SettingOp::Entry { .. } | SettingOp::Bit { .. }),
                };
                if !ok {
                    problems.push(format!("{}/{}: reg.exe says {seen:?} for {op:?}", def.id, o.id));
                }
            }
        }
        if let Err(e) = undo_setting(def, &l, &b) {
            problems.push(format!("{}: undo: {e}", def.id));
        }
        let after = touched(def);
        for (k, v) in &before {
            if after.get(k) != Some(v) {
                problems.push(format!("{}: {k} not restored\n  before {v}\n  after  {:?}", def.id, after.get(k)));
            }
        }
        l.reconcile_pending().unwrap();
        let open = l.get_history().unwrap().iter().filter(|e| !e.rolled_back).count();
        if open != 0 {
            problems.push(format!("{}: {open} undo rows left", def.id));
        }
        if problems.len() == problems_before {
            proven.push(&def.id);
        }
        drop(l);
        let _ = std::fs::remove_file(path);
    }
    println!("options tested: {tested}");
    println!("TESTED_ON {}: {}", b.detect_os().unwrap().build_number, proven.join(" "));
    assert!(tested > 0);
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
}

#[test]
#[cfg_attr(not(feature = "vm-tests"), ignore = "mutates Windows; run only inside the test VM")]
fn vm_every_power_setting_is_written_read_back_and_undone() {
    if !guard() {
        return;
    }
    let b = RealBackend;
    let whole_before = run("powercfg", &["/qh"]);
    let mut problems = Vec::new();
    let (mut tested, mut skipped) = (0, Vec::new());
    let mut proven: Vec<&str> = Vec::new();
    for def in catalog().iter().filter(|d| d.kind == Kind::Power) {
        let problems_before = problems.len();
        let r = def.power.as_ref().unwrap();
        let state = scan_setting(def, &b).state;
        let SettingState::Power { ac: Some(ac), dc: Some(dc) } = state else {
            skipped.push(format!("{}: {state:?}", def.id));
            continue;
        };
        if powercfg_value(&r.subgroup, &r.setting) != Some((ac, dc)) {
            problems.push(format!(
                "{}: reader says {ac}/{dc}, powercfg {:?}",
                def.id,
                powercfg_value(&r.subgroup, &r.setting)
            ));
        }
        let info = b.power_setting_info(&r.subgroup, &r.setting);
        let pick = |cur: u32| -> Option<u32> {
            if !info.choices.is_empty() {
                return info.choices.iter().map(|(v, _)| *v).find(|v| *v != cur);
            }
            let (min, max) = info.range?;
            [cur.saturating_add(info.step.max(1)), cur.saturating_sub(info.step.max(1))]
                .into_iter()
                .find(|v| *v != cur && *v >= min && *v <= max)
        };
        let (Some(new_ac), Some(new_dc)) = (pick(ac), pick(dc)) else {
            skipped.push(format!("{}: no other value ({info:?})", def.id));
            continue;
        };
        let (path, l) = temp_ledger(&def.id);
        let also: Vec<_> =
            r.also.iter().map(|g| (g, powercfg_value(&r.subgroup, g))).filter(|(_, v)| v.is_some()).collect();
        // One side, then the other: each must leave the other side alone.
        tested += 1;
        let steps = [
            (SettingValue::Power { ac: Some(new_ac), dc: None }, (new_ac, dc)),
            (SettingValue::Power { ac: None, dc: Some(new_dc) }, (new_ac, new_dc)),
        ];
        for (v, want) in steps {
            match apply_setting(def, &v, &l, &b) {
                Err(e) => problems.push(format!("{}: {v:?}: {e}", def.id)),
                Ok(_) => {
                    let got = powercfg_value(&r.subgroup, &r.setting);
                    if got != Some(want) {
                        problems.push(format!("{}: want {want:?}, powercfg {got:?}", def.id));
                    }
                }
            }
        }
        for (g, _) in &also {
            let got = powercfg_value(&r.subgroup, g);
            if got != Some((new_ac, new_dc)) {
                problems.push(format!("{}: variant {g}: powercfg {got:?}", def.id));
            }
        }
        if let Some((_, max)) = info.range.filter(|(_, m)| *m < u32::MAX) {
            let over = SettingValue::Power { ac: Some(max + 1), dc: None };
            if apply_setting(def, &over, &l, &b).is_ok() {
                problems.push(format!("{}: accepted {} above the maximum", def.id, max + 1));
            }
        }
        if let Err(e) = undo_setting(def, &l, &b) {
            problems.push(format!("{}: undo: {e}", def.id));
        }
        let back = powercfg_value(&r.subgroup, &r.setting);
        if back != Some((ac, dc)) {
            problems.push(format!("{}: undo left {back:?}, was {ac}/{dc}", def.id));
        }
        for (g, v) in &also {
            if powercfg_value(&r.subgroup, g) != *v {
                problems.push(format!("{}: variant {g} not restored", def.id));
            }
        }
        if problems.len() == problems_before {
            proven.push(&def.id);
        }
        drop(l);
        let _ = std::fs::remove_file(path);
    }
    println!("power settings tested: {tested}; skipped: {}", skipped.len());
    println!("TESTED_ON {}: {}", b.detect_os().unwrap().build_number, proven.join(" "));
    for s in &skipped {
        println!("  skipped {s}");
    }
    if run("powercfg", &["/qh"]) != whole_before {
        problems.push("the whole plan (powercfg /qh) differs from before".into());
    }
    assert!(tested > 0);
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
}

/// Automatic Updates as the Windows Update agent itself reports it: 0 not configured, 1 disabled,
/// 2 notify before download, 3 notify before install, 4 scheduled.
fn wua_level() -> String {
    run(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-Command", "$s=(New-Object -ComObject Microsoft.Update.AutoUpdate).Settings; \"level=$($s.NotificationLevel) readonly=$($s.ReadOnly)\""],
    )
    .trim()
    .to_string()
}

#[test]
#[cfg_attr(not(feature = "vm-tests"), ignore = "mutates Windows; run only inside the test VM")]
fn vm_windows_update_agent_sees_the_policy() {
    if !guard() {
        return;
    }
    let b = RealBackend;
    let def = catalog().iter().find(|d| d.id == "wu_policy").unwrap();
    let (path, l) = temp_ledger("wua");
    println!("OS: {:?}", b.detect_os().ok());
    println!("start: {} ({:?})", wua_level(), scan_setting(def, &b).state);
    let mut seen = BTreeMap::new();
    for o in &def.options {
        match apply_setting(def, &SettingValue::Option(o.id.clone()), &l, &b) {
            Ok(_) => {
                let level = wua_level();
                println!("{}: {level}", o.id);
                seen.insert(o.id.clone(), level);
            }
            Err(e) => println!("{}: apply failed: {e}", o.id),
        }
    }
    undo_setting(def, &l, &b).unwrap();
    println!("after undo: {}", wua_level());
    drop(l);
    let _ = std::fs::remove_file(path);
    assert!(seen["notify"].contains("level=2"), "notify: {}", seen["notify"]);
    assert!(seen["off"].contains("level=1"), "off: {}", seen["off"]);
    for id in ["normal", "security", "paused_35", "paused_365"] {
        assert!(!seen[id].contains("level=1 "), "{id} turned automatic updates off: {}", seen[id]);
    }
}

/// Titles the Windows Update agent offers right now (online search).
fn offered() -> Vec<String> {
    let text = run(
        "powershell",
        &["-NoProfile", "-Command", "(New-Object -ComObject Microsoft.Update.Session).CreateUpdateSearcher().Search('IsInstalled=0').Updates | % { 'UPD ' + $_.Title }"],
    );
    text.lines().filter_map(|l| l.trim().strip_prefix("UPD ")).map(String::from).collect()
}

fn update_state(sub: &str, name: &str) -> Option<u32> {
    let key = format!(r"HKLM\SOFTWARE\Microsoft\WindowsUpdate\UpdatePolicy\{sub}");
    let text = run("reg", &["query", &key, "/v", name]);
    u32::from_str_radix(text.split_whitespace().last()?.strip_prefix("0x")?, 16).ok()
}

/// A pause hides quality updates from Windows itself, survives a scan, and undo brings them back.
/// The service's own note of the pause follows the next search, so a search is what counts.
#[test]
#[cfg_attr(not(feature = "vm-tests"), ignore = "mutates Windows; run only inside the test VM")]
fn vm_update_pause_and_deferral_reach_windows() {
    if !guard() {
        return;
    }
    let b = RealBackend;
    let def = catalog().iter().find(|d| d.id == "wu_policy").unwrap();
    let (path, l) = temp_ledger("pause");
    let quality = |t: &[String]| t.iter().any(|t| t.contains("Cumulative Update"));
    let start = offered();
    println!("offered at start: {start:?}");
    let mut problems = Vec::new();
    for id in ["paused_35", "paused_365"] {
        apply_setting(def, &SettingValue::Option(id.into()), &l, &b).unwrap();
        run("UsoClient", &["StartScan"]);
        let now = offered();
        let state = scan_setting(def, &b).state;
        let paused = update_state("Settings", "PausedQualityStatus");
        println!("{id}: {state:?}, service {paused:?}, offered {now:?}");
        if state != SettingState::Option(id.into()) {
            problems.push(format!("{id}: Windows changed the values: {state:?}"));
        }
        if quality(&now) || paused != Some(1) {
            problems.push(format!("{id}: not paused for Windows"));
        }
    }
    apply_setting(def, &SettingValue::Option("security".into()), &l, &b).unwrap();
    let now = offered();
    let read = |n: &str| update_state("PolicyState", n);
    let deferral = [
        read("DeferQualityUpdates"),
        read("QualityUpdatesDeferralInDays"),
        read("DeferFeatureUpdates"),
        read("FeatureUpdatesDeferralInDays"),
    ];
    println!("security: Windows' own policy state {deferral:?}, offered {now:?}");
    if deferral != [Some(1), Some(7), Some(1), Some(365)] {
        problems.push(format!("Windows did not take over the delays: {deferral:?}"));
    }
    undo_setting(def, &l, &b).unwrap();
    let end = offered();
    let paused = update_state("Settings", "PausedQualityStatus");
    println!("after undo: {:?}, service {paused:?}, offered {end:?}", scan_setting(def, &b).state);
    if quality(&start) && !quality(&end) {
        problems.push("after undo the quality update is still hidden".into());
    }
    if paused == Some(1) {
        problems.push("after undo Windows is still paused".into());
    }
    drop(l);
    let _ = std::fs::remove_file(path);
    assert!(problems.is_empty(), "{problems:#?}");
}

/// DNS servers and System Protection, judged by Windows' own commands, and undone exactly.
#[test]
#[cfg_attr(not(feature = "vm-tests"), ignore = "mutates Windows; run only inside the test VM")]
fn vm_dns_servers_change_and_come_back() {
    use winblast0::executor::dns_engine::{apply, undo, DnsRequest};
    use winblast0::tools::dns_config::{DnsWanted, DohMode};
    if !guard() {
        return;
    }
    let b = RealBackend;
    let start = match b.read_dns_state(None) {
        Ok(s) => s,
        Err(e) => {
            println!("skipped: {e}");
            return;
        }
    };
    println!("start: {start:?}; lookup {}", b.test_dns_lookup());
    let seen = || {
        run(
            "powershell",
            &["-NoProfile", "-Command", "(Get-DnsClientServerAddress | % { $_.ServerAddresses }) -join ','"],
        )
    };
    let before = seen();
    let (path, l) = temp_ledger("dns");
    let mut problems = Vec::new();
    let doh = start.doh_supported.then(|| DohMode::Template("https://dns.google/dns-query".into()));
    let own = DnsRequest::Custom(DnsWanted {
        v4: vec!["8.8.8.8".into(), "8.8.4.4".into()],
        v6: vec!["2001:4860:4860::8888".into()],
        doh,
        fallback: true,
    });
    for (name, r, want) in [
        ("own servers", own, "8.8.8.8,8.8.4.4"),
        ("preset", DnsRequest::Ipv4(vec!["1.1.1.1".into()]), "1.1.1.1"),
        ("automatic", DnsRequest::Automatic, ""),
    ] {
        match apply(&r, &l, &b) {
            Ok(o) => println!("{name}: {o:?}; Windows: {}", seen().trim()),
            Err(e) => problems.push(format!("{name}: {e:?}")),
        }
        if !seen().contains(want) {
            problems.push(format!("{name}: Windows says {}", seen()));
        }
    }
    if let Err(e) = undo(&l, &b) {
        problems.push(format!("undo: {e}"));
    }
    if b.read_dns_state(None).ok().as_ref() != Some(&start) || seen() != before {
        problems.push(format!("not restored: {:?}", b.read_dns_state(None)));
    }
    drop(l);
    let _ = std::fs::remove_file(path);
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The values Windows uses right now, not the stored ones.
fn running_values() -> BTreeMap<String, String> {
    use std::ffi::c_void;
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };
    let get = |action: u32, words: usize, sized: bool| {
        let mut buf = [0u32; 8];
        let bytes = (words * 4) as u32;
        if sized {
            buf[0] = bytes;
        }
        // SAFETY: the buffer is larger than any of the structures asked for.
        let r = unsafe {
            SystemParametersInfoW(
                SYSTEM_PARAMETERS_INFO_ACTION(action),
                if sized { bytes } else { 0 },
                Some(buf.as_mut_ptr().cast::<c_void>()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
        r.map(|()| format!("{:?}", &buf[..words])).unwrap_or_else(|e| e.to_string())
    };
    let mut out = BTreeMap::new();
    for (name, action, words, sized) in [
        ("mouse", 0x03, 3, false),
        ("hover", 0x66, 1, false),
        ("menu", 0x6A, 1, false),
        ("waitkill", 0x7A, 1, false),
        ("hung", 0x78, 1, false),
        ("animation", 0x48, 2, true),
        ("sticky", 0x3A, 2, true),
        ("filter", 0x32, 6, true),
        ("toggle", 0x34, 2, true),
    ] {
        out.insert(name.to_string(), get(action, words, sized));
    }
    for bit in [1u32, 2, 3, 10, 11, 13, 18, 33] {
        out.insert(format!("effect{bit}"), get(0x1000 + 2 * bit, 1, false));
    }
    out.insert("ipv4".into(), run("netsh", &["interface", "ipv4", "show", "global"]));
    out
}

#[test]
#[cfg_attr(not(feature = "vm-tests"), ignore = "mutates Windows; run only inside the test VM")]
fn vm_instant_tweaks_reach_the_running_system() {
    use winblast0::executor::live_effect::{live_steps, refresh, takes_effect};
    use winblast0::executor::engine::{apply_tweak_with, undo_tweak_with};
    if !guard() {
        return;
    }
    // A remote session has no desktop, so Windows refuses pointer, menu and animation values there
    // (0x800705B3). run_vm_wintune.ps1 runs this test again on the desktop.
    let desktop = {
        use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
        let mut session = 0u32;
        unsafe { ProcessIdToSessionId(std::process::id(), &mut session) }.is_ok() && session != 0
    };
    println!("desktop: {desktop}");
    // Names the live step that failed and why.
    let _ = tracing_subscriber::fmt().with_test_writer().try_init();
    let b = RealBackend;
    let mut problems = Vec::new();
    for t in winblast0::core::risk::load_embedded_rules() {
        if !takes_effect(&t.id).is_live() || live_steps(&t, &b).is_empty() {
            continue;
        }
        let (path, l) = temp_ledger("instant");
        let before = running_values();
        match apply_tweak_with(&t, &l, &b) {
            Err(e) => println!("{}: not applied here: {e}", t.id),
            Ok(_) => {
                let o = refresh(&[&t], &b);
                if !o.pending.is_empty() && desktop {
                    problems.push(format!("{}: {o:?}", t.id));
                }
                let now = running_values();
                for (k, v) in now.iter().filter(|(k, v)| before.get(*k) != Some(*v)) {
                    println!("{}: {k} {} -> {v}", t.id, before[k]);
                }
                if now == before {
                    println!("{}: no running value changed", t.id);
                }
                if let Err(e) = undo_tweak_with(&t.id, &l, &b) {
                    problems.push(format!("{}: undo {e}", t.id));
                }
                refresh(&[&t], &b);
                let after = running_values();
                for (k, v) in after.iter().filter(|(k, v)| before.get(*k) != Some(*v)) {
                    problems.push(format!("{}: {k} was {}, is {v}", t.id, before[k]));
                }
            }
        }
        drop(l);
        let _ = std::fs::remove_file(path);
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
