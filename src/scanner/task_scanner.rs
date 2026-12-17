//! Windows Task Scheduler inspector.
//!
//! Provides batch caching, Windows OEM codepage decoding, multi-language status
//! detection (all 8 WinBlast0 languages + European locales), COM `ITaskService`
//! lookup distinguishing AccessDenied vs NotFound, and Win11 24H2 `" Exp"` suffix resolution.

use std::collections::HashMap;

use crate::core::error::{Result, WinBlastError};

/// In-memory cache of scheduled tasks and their enabled states.
#[derive(Debug, Clone, Default)]
pub struct TaskCache {
    /// Normalized lowercase task path -> is_enabled.
    tasks: HashMap<String, bool>,
    loaded: bool,
    live_os: bool,
}

/// Normalize a task path (`/` -> `\`, trim quotes/leading backslashes, lowercase).
pub(crate) fn normalize_task_path(path: &str) -> String {
    let p = path.replace('/', "\\").to_lowercase();
    let trimmed = p.trim().trim_matches('"');
    trimmed.trim_start_matches('\\').to_string()
}

/// Normalize a task path preserving case with a single leading `\` for `schtasks` / COM.
pub(crate) fn canonical_task_path(path: &str) -> String {
    let p = path.replace('/', "\\");
    let trimmed = p.trim().trim_matches('"').trim_start_matches('\\');
    format!("\\{}", trimmed)
}

/// Extract the final task leaf name from a full or normalized task path.
fn task_leaf_name(path: &str) -> String {
    let trimmed = path.trim_end_matches(['\\', '/']);
    trimmed
        .rsplit(['\\', '/'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(path)
        .to_string()
}

/// Decode raw console output bytes using Windows active OEM codepage (`CP_OEMCP = 1`)
/// FIRST when `GetOEMCP() != 65001`, falling back to UTF-8 so localized status strings
/// never corrupt or suffer multi-byte CP850/CP1251 UTF-8 collisions.
pub fn decode_oem_bytes(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::{
            GetOEMCP, MultiByteToWideChar, CP_OEMCP, MB_PRECOMPOSED,
        };
        unsafe {
            if GetOEMCP() != 65001 {
                let needed = MultiByteToWideChar(CP_OEMCP, MB_PRECOMPOSED, bytes, None);
                if needed > 0 {
                    let mut wide = vec![0u16; needed as usize];
                    let written =
                        MultiByteToWideChar(CP_OEMCP, MB_PRECOMPOSED, bytes, Some(&mut wide));
                    if written > 0 {
                        return String::from_utf16_lossy(&wide[..written as usize]);
                    }
                }
            }
        }
    }
    if let Ok(utf8) = std::str::from_utf8(bytes) {
        return utf8.to_string();
    }
    String::from_utf8_lossy(bytes).into_owned()
}

/// Determine whether a raw localized status string indicates that the task is disabled.
pub fn is_disabled_status(s: &str) -> bool {
    let lower = s.trim().trim_matches('"').to_lowercase();
    lower == "disabled"
        || lower == "devre dışı"
        || lower == "devre dışı bırakıldı"
        || lower == "devre disi"
        || lower == "отключено"
        || lower == "отключена"
        || lower == "deaktiviert"
        || lower == "desactivado"
        || lower == "desactivada"
        || lower == "deshabilitado"
        || lower == "deshabilitada"
        || lower == "désactivé"
        || lower == "désactivée"
        || lower == "disabilitato"
        || lower == "disabilitata"
        || lower == "uitgeschakeld"
        || lower == "wyłączone"
        || lower == "wyłączony"
        || lower == "desativado"
        || lower == "desativada"
        || lower == "已禁用"
        || lower == "無効"
        || lower.contains("disable")
        || lower.contains("devre")
}

impl TaskCache {
    /// Construct an explicit cache (used by sandbox environments and unit tests).
    pub fn from_map(tasks: HashMap<String, bool>, loaded: bool) -> Self {
        let normalized = tasks
            .into_iter()
            .map(|(k, v)| (normalize_task_path(&k), v))
            .collect();
        Self {
            tasks: normalized,
            loaded,
            live_os: false,
        }
    }

    /// Presence in the full listing: `None` when the listing could not be loaded (unknown),
    /// `Some(None)` when the task (and its Win11 24H2 `" <suffix>"` variants) is absent,
    /// `Some(Some(enabled))` when it is there.
    pub fn lookup(&self, task_path: &str) -> Option<Option<bool>> {
        if !self.loaded {
            return None;
        }
        let norm = normalize_task_path(task_path);
        if let Some(&en) = self.tasks.get(&norm) {
            return Some(Some(en));
        }
        let space_variant = format!("{} ", norm);
        Some(
            self.tasks
                .iter()
                .filter(|(name, _)| name.starts_with(&space_variant))
                .min_by_key(|(n, _)| *n)
                .map(|(_, &en)| en),
        )
    }

    /// Iterate all cached normalized task paths and enabled states.
    pub fn all_entries(&self) -> impl Iterator<Item = (&String, &bool)> {
        self.tasks.iter()
    }

    /// Load all scheduled tasks on the system using a single fast `schtasks /Query /FO CSV /NH` call.
    pub fn load() -> Self {
        // Language independent first (C6 / F-19): Get-ScheduledTask reports State as an enum
        // number (1 = Disabled), unlike schtasks, whose Status column is translated.
        if let Some(tasks) = Self::load_via_powershell() {
            return Self {
                tasks,
                loaded: true,
                live_os: true,
            };
        }

        let mut tasks = HashMap::new();

        let output = crate::core::process::SilentCommand::new("schtasks")
            .args(["/Query", "/FO", "CSV", "/NH"])
            .output();

        let loaded = match output {
            Ok(out) if out.status.success() => {
                let stdout = decode_oem_bytes(&out.stdout);
                for line in stdout.lines() {
                    let line = line.trim();
                    if line.is_empty()
                        || line.starts_with("INFO:")
                        || line.starts_with("WARNING:")
                        || line.starts_with("Folder:")
                    {
                        continue;
                    }
                    let columns = parse_csv_line(line);
                    if columns.len() >= 3 {
                        let task_name = normalize_task_path(&columns[0]);
                        let status_col = &columns[columns.len() - 1];
                        let is_disabled = is_disabled_status(status_col);
                        tasks.insert(task_name, !is_disabled);
                    }
                }
                true
            }
            _ => false,
        };

        Self {
            tasks,
            loaded,
            live_os: true,
        }
    }

    fn load_via_powershell() -> Option<HashMap<String, bool>> {
        let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-ScheduledTask -ErrorAction Stop | ForEach-Object { '{0}{1}|{2}' -f $_.TaskPath, $_.TaskName, $_.State.value__ }";
        let out = crate::core::process::SilentCommand::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let tasks = parse_task_state_lines(&text);
        (!tasks.is_empty()).then_some(tasks)
    }

    /// Evaluate a scheduled task returning `(is_optimized, diagnostic_description, detail_kind)`.
    pub fn evaluate_task_with_kind(
        &self,
        task_path: &str,
        expected_enabled: bool,
    ) -> (bool, String, crate::scanner::ScanDetailKind) {
        use crate::scanner::ScanDetailKind;

        let norm = normalize_task_path(task_path);

        // 1. Exact path match. On a live OS a mismatch is confirmed with a direct query: in the
        // VM the batch listing reported Edge-update / Compatibility-Appraiser tasks as enabled
        // right after they were disabled, while the direct query (and Task Scheduler) said
        // disabled.
        if let Some(&cached_enabled) = self.tasks.get(&norm) {
            let enabled = if cached_enabled != expected_enabled && self.live_os {
                match query_single_task_detailed(task_path) {
                    Ok(Some((_, live))) => live,
                    _ => cached_enabled,
                }
            } else {
                cached_enabled
            };
            let is_opt = enabled == expected_enabled;
            let desc = if enabled {
                "Active (Running/Ready)"
            } else {
                "Disabled"
            };
            return (
                is_opt,
                format!("Task found: {}", desc),
                ScanDetailKind::TaskFound { active: enabled },
            );
        }

        // 2. Explicit Win11 24H2 suffix match (e.g. "<norm> Exp") — deterministic, avoids prefix collision
        let space_variant = format!("{} ", norm);
        // Only the first in order is used, so a single pass replaces sorting all of them.
        let first_variant = self.tasks.iter().filter(|(name, _)| name.starts_with(&space_variant)).min_by_key(|(n, _)| *n);

        if let Some((name, &enabled)) = first_variant {
            let is_opt = enabled == expected_enabled;
            let desc = if enabled {
                "Active (Running/Ready)"
            } else {
                "Disabled"
            };
            let leaf = task_leaf_name(name);
            return (
                is_opt,
                format!("Matched ({}): {}", name, desc),
                ScanDetailKind::TaskMatched {
                    leaf,
                    active: enabled,
                },
            );
        }

        // 3. Fallback single task query when batch cache failed OR on live OS (distinguishes AccessDenied vs NotFound)
        if !self.loaded || self.live_os {
            match query_single_task_detailed(task_path) {
                Ok(Some((actual_path, enabled))) => {
                    let is_opt = enabled == expected_enabled;
                    let desc = if enabled { "Active" } else { "Disabled" };
                    let leaf = task_leaf_name(&actual_path);
                    return (
                        is_opt,
                        format!("Direct query ({}): {}", actual_path, desc),
                        ScanDetailKind::TaskDirect {
                            leaf,
                            active: enabled,
                        },
                    );
                }
                Err(WinBlastError::ElevationRequired(_)) => {
                    return (
                        false,
                        "Task requires Administrator privileges to query".to_string(),
                        ScanDetailKind::TaskRequiresAdmin,
                    );
                }
                Err(e) => {
                    let err = e.to_string();
                    return (
                        false,
                        format!("Task query error: {}", err),
                        ScanDetailKind::TaskQueryError { err },
                    );
                }
                Ok(None) => {}
            }
        }

        // 4. Task genuinely absent from the system
        if !expected_enabled {
            (
                true,
                "Optimized (Task absent / not registered)".to_string(),
                ScanDetailKind::TaskAbsentOptimized,
            )
        } else {
            (
                false,
                "Task absent from system".to_string(),
                ScanDetailKind::TaskAbsentStock,
            )
        }
    }

    /// Evaluate a scheduled task returning `(is_optimized, diagnostic_description)`.
    pub fn evaluate_task(&self, task_path: &str, expected_enabled: bool) -> (bool, String) {
        let (is_opt, msg, _) = self.evaluate_task_with_kind(task_path, expected_enabled);
        (is_opt, msg)
    }

    /// Check if a scheduled task's state matches the expected state.
    #[allow(dead_code)]
    pub fn is_task_enabled(&self, task_path: &str, expected_enabled: bool) -> bool {
        self.evaluate_task(task_path, expected_enabled).0
    }
}

struct ComGuard(bool);

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

fn query_task_via_com(canonical_path: &str) -> Option<Result<Option<(String, bool)>>> {
    use windows::core::BSTR;
    use windows::Win32::Foundation::{E_ACCESSDENIED, RPC_E_CHANGED_MODE, S_FALSE, S_OK};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };
    use windows::Win32::System::TaskScheduler::{ITaskService, TaskScheduler};
    use windows::Win32::System::Variant::VARIANT;

    const HRESULT_FILE_NOT_FOUND: i32 = 0x8007_0002u32 as i32;
    const HRESULT_PATH_NOT_FOUND: i32 = 0x8007_0003u32 as i32;

    let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let should_uninit = hr == S_OK || hr == S_FALSE;
    if hr != S_OK && hr != S_FALSE && hr != RPC_E_CHANGED_MODE {
        return None;
    }
    let _guard = ComGuard(should_uninit);

    let service: ITaskService =
        match unsafe { CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER) } {
            Ok(s) => s,
            Err(_) => return None,
        };
    if unsafe {
        service.Connect(
            &VARIANT::default(),
            &VARIANT::default(),
            &VARIANT::default(),
            &VARIANT::default(),
        )
    }
    .is_err()
    {
        return None;
    }

    let root_folder = match unsafe { service.GetFolder(&BSTR::from("\\")) } {
        Ok(f) => f,
        Err(e) => {
            return Some(Err(WinBlastError::ScheduledTask(format!(
                "Task Scheduler root folder error: {}",
                e
            ))));
        }
    };

    let try_get = |p: &str| -> std::result::Result<Option<(String, bool)>, windows::core::Error> {
        match unsafe { root_folder.GetTask(&BSTR::from(p)) } {
            Ok(task) => {
                // Unreadable is not "enabled": the error reaches the caller as unknown.
                let enabled = unsafe { task.Enabled() }?.as_bool();
                Ok(Some((p.to_string(), enabled)))
            }
            Err(e)
                if e.code().0 == HRESULT_FILE_NOT_FOUND || e.code().0 == HRESULT_PATH_NOT_FOUND =>
            {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    };

    match try_get(canonical_path) {
        Ok(Some(hit)) => return Some(Ok(Some(hit))),
        Err(e) if e.code() == E_ACCESSDENIED => {
            return Some(Err(WinBlastError::ElevationRequired(format!(
                "Access denied querying scheduled task '{}'",
                canonical_path
            ))));
        }
        Err(e) => {
            return Some(Err(WinBlastError::ScheduledTask(format!(
                "Task query failed for '{}': {}",
                canonical_path, e
            ))));
        }
        Ok(None) => {}
    }

    // Check Win11 24H2 `" Exp"` suffix variant and space-suffixed task names in same folder
    let exp_variant = format!("{} Exp", canonical_path);
    match try_get(&exp_variant) {
        Ok(Some(hit)) => return Some(Ok(Some(hit))),
        Err(e) if e.code() == E_ACCESSDENIED => {
            return Some(Err(WinBlastError::ElevationRequired(format!(
                "Access denied querying scheduled task '{}'",
                exp_variant
            ))));
        }
        Err(e) => {
            return Some(Err(WinBlastError::ScheduledTask(format!(
                "Task query failed for '{}': {}",
                exp_variant, e
            ))));
        }
        Ok(None) => {}
    }

    if let Some((parent, leaf)) = canonical_path.rsplit_once('\\') {
        let folder_path = if parent.is_empty() { "\\" } else { parent };
        if let Ok(folder) = unsafe { service.GetFolder(&BSTR::from(folder_path)) } {
            if let Ok(collection) = unsafe { folder.GetTasks(1) } {
                let count = unsafe { collection.Count() }.unwrap_or(0);
                let space_prefix = format!("{} ", leaf.to_ascii_lowercase());
                let mut candidates: Vec<(String, bool)> = Vec::new();
                for idx in 1..=count {
                    if let Ok(t) = unsafe { collection.get_Item(&VARIANT::from(idx)) } {
                        if let Ok(name_bstr) = unsafe { t.Name() } {
                            let t_name = name_bstr.to_string();
                            if t_name.to_ascii_lowercase().starts_with(&space_prefix) {
                                let t_path = unsafe { t.Path() }
                                    .map(|b| b.to_string())
                                    .unwrap_or_else(|_| {
                                        if folder_path == "\\" {
                                            format!("\\{}", t_name)
                                        } else {
                                            format!("{}\\{}", folder_path, t_name)
                                        }
                                    });
                                let enabled = match unsafe { t.Enabled() } {
                                    Ok(v) => v.as_bool(),
                                    Err(e) => {
                                        return Some(Err(WinBlastError::ScheduledTask(format!(
                                            "Task query failed for '{}': {}",
                                            t_path, e
                                        ))));
                                    }
                                };
                                candidates.push((t_path, enabled));
                            }
                        }
                    }
                }
                if let Some(first) = candidates.into_iter().min_by(|a, b| a.0.cmp(&b.0)) {
                    return Some(Ok(Some(first)));
                }
            }
        }
    }

    Some(Ok(None))
}

fn query_task_via_schtasks(canonical_path: &str) -> Result<Option<(String, bool)>> {
    let query_one = |tn: &str| -> Result<Option<(String, bool)>> {
        // The task's own XML is language-neutral; the CSV Status column is translated, so a
        // word list missed disabled tasks on other Windows languages (and the ledger then
        // recorded "enabled" as the prior).
        let output = crate::core::process::SilentCommand::new("schtasks")
            .args(["/Query", "/TN", tn, "/XML"])
            .output()
            .map_err(|e| {
                WinBlastError::ScheduledTask(format!("Failed to invoke schtasks: {}", e))
            })?;

        if output.status.success() {
            let xml = decode_task_xml(&output.stdout);
            return match task_xml_enabled(&xml) {
                Some(enabled) => Ok(Some((tn.to_string(), enabled))),
                None => Err(WinBlastError::ScheduledTask(format!(
                    "The settings of scheduled task '{}' could not be read",
                    tn
                ))),
            };
        }

        // The error text is localized, so it is never inspected. Existence is decided from the
        // task path column of the CSV listing of all tasks instead.
        let stderr = decode_oem_bytes(&output.stderr);
        let listing = crate::core::process::SilentCommand::new("schtasks")
            .args(["/Query", "/FO", "CSV", "/NH"])
            .output()
            .map_err(|e| {
                WinBlastError::ScheduledTask(format!("Failed to invoke schtasks: {}", e))
            })?;
        if listing.status.success() {
            let text = decode_oem_bytes(&listing.stdout);
            // Listed but not readable by name: the state is unknown, so it is an error below.
            if find_task_in_csv_listing(&text, tn).is_none() {
                return Ok(None);
            }
        }
        Err(WinBlastError::ScheduledTask(format!(
            "schtasks query failed for '{}' (exit {:?}): {}",
            tn,
            output.status.code(),
            stderr.trim()
        )))
    };

    if let Some(hit) = query_one(canonical_path)? {
        return Ok(Some(hit));
    }
    let exp_variant = format!("{} Exp", canonical_path);
    query_one(&exp_variant)
}

/// Find a task in `schtasks /Query /FO CSV /NH` output by path (language-neutral: only the
/// first column, the task path, is matched). Returns its enabled state when present.
pub(crate) fn find_task_in_csv_listing(text: &str, task_path: &str) -> Option<bool> {
    let wanted = normalize_task_path(task_path);
    text.lines().find_map(|line| {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        let cols = parse_csv_line(line);
        if cols.len() >= 3 && normalize_task_path(&cols[0]) == wanted {
            Some(!is_disabled_status(&cols[cols.len() - 1]))
        } else {
            None
        }
    })
}

/// Decode `schtasks /Query /XML` output: UTF-16LE (with or without BOM), UTF-8 with BOM, or
/// the console code page.
pub(crate) fn decode_task_xml(bytes: &[u8]) -> String {
    let utf16 = |b: &[u8]| {
        let units: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        String::from_utf16_lossy(&units)
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest);
    }
    if bytes.len() >= 2 && bytes[1] == 0 && bytes[0] != 0 {
        return utf16(bytes);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    decode_oem_bytes(bytes)
}

/// Enabled state from a task's XML definition: the `<Enabled>` child of `<Settings>` (the
/// trigger-level `<Enabled>` elements are not it). Absent means enabled (the schema default).
/// `None` when the XML has no readable `<Settings>` block or the value is not a boolean.
pub fn task_xml_enabled(xml: &str) -> Option<bool> {
    // -1: outside <Settings>; 0: directly inside it; deeper: inside one of its children.
    let mut depth: i32 = -1;
    let mut rest = xml;
    while let Some(lt) = rest.find('<') {
        let after = &rest[lt + 1..];
        if let Some(comment) = after.strip_prefix("!--") {
            rest = &comment[comment.find("-->")? + 3..];
            continue;
        }
        let gt = after.find('>')?;
        let tag = &after[..gt];
        let next = &after[gt + 1..];
        rest = next;
        if tag.starts_with('?') || tag.starts_with('!') {
            continue;
        }
        let closing = tag.starts_with('/');
        let self_closing = tag.ends_with('/');
        let name = tag
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        if depth < 0 {
            if !closing && name == "Settings" {
                if self_closing {
                    return Some(true);
                }
                depth = 0;
            }
            continue;
        }
        if closing {
            if depth == 0 {
                return Some(true); // </Settings> without <Enabled>: enabled
            }
            depth -= 1;
        } else if depth == 0 && name == "Enabled" {
            if self_closing {
                return None;
            }
            let text = &next[..next.find('<')?];
            return match text.trim() {
                "true" | "1" => Some(true),
                "false" | "0" => Some(false),
                _ => None,
            };
        } else if !self_closing {
            depth += 1;
        }
    }
    None
}

/// Query a single scheduled task distinguishing `NotFound` (`Ok(None)`), `AccessDenied` (`Err(ElevationRequired)`),
/// other errors (`Err(ScheduledTask)`), and resolving Win11 24H2 `" Exp"` task path variants (`Ok(Some((actual_path, enabled)))`).
pub fn query_single_task_detailed(task_path: &str) -> Result<Option<(String, bool)>> {
    let canonical = canonical_task_path(task_path);
    if canonical == "\\" {
        return Err(WinBlastError::ScheduledTask(format!(
            "Invalid scheduled task path '{}'",
            task_path
        )));
    }
    if let Some(com_res) = query_task_via_com(&canonical) {
        return com_res;
    }
    query_task_via_schtasks(&canonical)
}

/// Query the enabled state of a single scheduled task directly (returning `None` on absent OR error).
pub fn get_task_enabled(task_path: &str) -> Option<bool> {
    query_single_task_detailed(task_path)
        .ok()
        .flatten()
        .map(|(_, en)| en)
}

/// Parse `<full task path>|<state number>` lines; state 1 = Disabled (MSFT_ScheduledTask).
pub fn parse_task_state_lines(text: &str) -> HashMap<String, bool> {
    text.lines()
        .filter_map(|l| l.trim().rsplit_once('|'))
        .filter_map(|(path, state)| state.trim().parse::<u32>().ok().map(|s| (normalize_task_path(path), s != 1)))
        .collect()
}

/// Parse a CSV line handling standard double quotes.
pub fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    for c in line.chars() {
        match c {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                fields.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(c),
        }
    }
    fields.push(current.trim().to_string());
    fields
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_listing_lookup_is_language_neutral() {
        let csv = concat!(
            r#""\Microsoft\Windows\Foo\Bar","N/A","Devre Dışı""#, "\n",
            r#""\Baz","12/1/2026","Ready""#, "\n\n"
        );
        assert_eq!(find_task_in_csv_listing(csv, r"\Microsoft\Windows\Foo\Bar"), Some(false));
        assert_eq!(find_task_in_csv_listing(csv, "/baz"), Some(true));
        assert_eq!(find_task_in_csv_listing(csv, r"\Nope"), None);
        assert_eq!(find_task_in_csv_listing("", r"\Baz"), None);
    }

    #[test]
    fn task_state_lines_are_language_independent() {
        let m = parse_task_state_lines("\\Microsoft\\Windows\\Foo\\Bar|1\r\n\\Baz|3\nbad line\n");
        assert_eq!(m.get(&normalize_task_path("\\Microsoft\\Windows\\Foo\\Bar")), Some(&false));
        assert_eq!(m.get(&normalize_task_path("\\Baz")), Some(&true));
        assert_eq!(m.len(), 2);
    }

    #[test]
    fn test_multilingual_disabled_statuses() {
        assert!(is_disabled_status("Disabled"));
        assert!(is_disabled_status("Devre Dışı"));
        assert!(is_disabled_status("Отключено"));
        assert!(is_disabled_status("Deaktiviert"));
        assert!(is_disabled_status("Deshabilitado"));
        assert!(is_disabled_status("Deshabilitada"));
        assert!(is_disabled_status("Désactivé"));
        assert!(is_disabled_status("已禁用"));
        assert!(is_disabled_status("無効"));
        assert!(!is_disabled_status("Ready"));
        assert!(!is_disabled_status("Hazır"));
    }

    #[test]
    fn test_query_single_task_distinguishes_absent_vs_access_denied() {
        let missing = query_single_task_detailed("\\WinBlast0_Definitely_Absent_Task_12345");
        assert!(
            matches!(missing, Ok(None) | Err(WinBlastError::ElevationRequired(_))),
            "Expected Ok(None) when elevated or Err(ElevationRequired) when un-elevated, got: {missing:?}"
        );
    }

    #[test]
    fn test_task_cache_loaded_does_not_cross_match_prefixes() {
        let mut map = HashMap::new();
        map.insert("\\Microsoft\\Foo".to_string(), true);
        map.insert("\\Microsoft\\FooBar".to_string(), false);
        let cache = TaskCache::from_map(map, true);

        // "\Microsoft\Foo" matches exact, never "\Microsoft\FooBar"
        assert!(!cache.is_task_enabled("\\Microsoft\\Foo", false));
        // Unregistered task "\Microsoft\Fo" does not false-match "\Microsoft\Foo"
        assert!(cache.is_task_enabled("\\Microsoft\\Fo", false));
    }

    #[test]
    fn test_evaluate_task_with_kind_all_cache_and_error_branches() {
        use crate::scanner::ScanDetailKind;

        let mut map = HashMap::new();
        map.insert("\\Microsoft\\Windows\\ExactTask".to_string(), false);
        map.insert("\\Microsoft\\Windows\\SuffixTask Exp".to_string(), true);
        let cache = TaskCache::from_map(map, true);

        assert_eq!(
            cache.evaluate_task_with_kind("\\Microsoft\\Windows\\ExactTask", false),
            (
                true,
                "Task found: Disabled".to_string(),
                ScanDetailKind::TaskFound { active: false },
            )
        );
        assert_eq!(
            cache.evaluate_task_with_kind("\\Microsoft\\Windows\\SuffixTask", false),
            (
                false,
                "Matched (microsoft\\windows\\suffixtask exp): Active (Running/Ready)".to_string(),
                ScanDetailKind::TaskMatched {
                    leaf: "suffixtask exp".to_string(),
                    active: true,
                },
            )
        );
        assert_eq!(
            cache.evaluate_task_with_kind("\\Microsoft\\Windows\\MissingTask", false),
            (
                true,
                "Optimized (Task absent / not registered)".to_string(),
                ScanDetailKind::TaskAbsentOptimized,
            )
        );
        assert_eq!(
            cache.evaluate_task_with_kind("\\Microsoft\\Windows\\MissingTask", true),
            (
                false,
                "Task absent from system".to_string(),
                ScanDetailKind::TaskAbsentStock,
            )
        );

        let unloaded = TaskCache::from_map(HashMap::new(), false);
        let (is_opt, msg, kind) = unloaded.evaluate_task_with_kind("\\", false);
        assert!(!is_opt);
        assert!(msg.starts_with("Task query error: "));
        assert!(matches!(kind, ScanDetailKind::TaskQueryError { .. }));
    }

    const TASK_XML: &str = r#"<?xml version="1.0" encoding="UTF-16"?>
<!-- <Settings><Enabled>true</Enabled></Settings> -->
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers>
    <TimeTrigger>
      <StartBoundary>2020-01-01T00:00:00</StartBoundary>
      <Enabled>true</Enabled>
    </TimeTrigger>
  </Triggers>
  <Settings>
    <IdleSettings>
      <StopOnIdleEnd>true</StopOnIdleEnd>
    </IdleSettings>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    ENABLED_LINE
    <Hidden>false</Hidden>
  </Settings>
</Task>"#;

    /// Finding: the state came from the translated CSV Status column; an unlisted language read
    /// a disabled task as enabled. The XML `<Settings><Enabled>` is the same in every language.
    #[test]
    fn task_xml_enabled_reads_settings_not_triggers() {
        let xml = |line: &str| TASK_XML.replace("ENABLED_LINE", line);
        assert_eq!(task_xml_enabled(&xml("<Enabled>false</Enabled>")), Some(false));
        assert_eq!(task_xml_enabled(&xml("<Enabled> true </Enabled>")), Some(true));
        // Absent: the schema default (enabled), even though a trigger says true/false.
        assert_eq!(task_xml_enabled(&xml("")), Some(true));
        assert_eq!(
            task_xml_enabled(&xml("").replace("<Enabled>true</Enabled>", "<Enabled>false</Enabled>")),
            Some(true)
        );
        // Unknown is not "enabled".
        assert_eq!(task_xml_enabled(&xml("<Enabled>vielleicht</Enabled>")), None);
        assert_eq!(task_xml_enabled("Fehler: Zugriff verweigert"), None);
        assert_eq!(task_xml_enabled("<Task><Settings><Hidden>true</Hidden>"), None);
    }

    #[test]
    fn decode_task_xml_handles_utf16_and_utf8() {
        let xml = TASK_XML.replace("ENABLED_LINE", "<Enabled>false</Enabled>");
        let mut le: Vec<u8> = vec![0xFF, 0xFE];
        le.extend(xml.encode_utf16().flat_map(|u| u.to_le_bytes()));
        assert_eq!(task_xml_enabled(&decode_task_xml(&le)), Some(false));
        assert_eq!(task_xml_enabled(&decode_task_xml(&le[2..])), Some(false));
        let mut bom8 = vec![0xEF, 0xBB, 0xBF];
        bom8.extend(xml.as_bytes());
        assert_eq!(task_xml_enabled(&decode_task_xml(&bom8)), Some(false));
        assert_eq!(task_xml_enabled(&decode_task_xml(xml.as_bytes())), Some(false));
    }

    #[test]
    fn task_cache_lookup_separates_absent_from_unknown() {
        let mut map = HashMap::new();
        map.insert(r"\Microsoft\Windows\A\Task Exp".to_string(), false);
        map.insert(r"\Microsoft\Windows\B".to_string(), true);
        let cache = TaskCache::from_map(map.clone(), true);
        assert_eq!(cache.lookup(r"\Microsoft\Windows\B"), Some(Some(true)));
        assert_eq!(cache.lookup(r"\Microsoft\Windows\A\Task"), Some(Some(false)));
        assert_eq!(cache.lookup(r"\Microsoft\Windows\C"), Some(None));
        assert_eq!(TaskCache::from_map(map, false).lookup(r"\Microsoft\Windows\C"), None);
    }
}
