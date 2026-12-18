//! RAM cleaner (2.0 M3): memory areas, exclusions, automatic mode, read-only checks and result
//! texts. Pure logic only; the Windows calls are in `tools::ram_cleaner`.
//!
//! Nothing here estimates: every number in a result comes from a reading taken before and after,
//! and a missing reading is shown as "not measured" with its reason, never as a figure.

use serde::{Deserialize, Serialize};

use crate::extra_i18n::trf;
use crate::i18n::Language;

/// One memory area the cleaner can empty. (Settings store [`MemoryArea::id`] instead, so an
/// unknown area never makes the settings file unreadable.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MemoryArea {
    /// `EmptyWorkingSet` per process (the only area that can leave single programs out).
    WorkingSet,
    /// `SetSystemFileCacheSize(-1, -1, 0)`.
    SystemFileCache,
    /// `MemoryFlushModifiedList`: writes pending pages to disk.
    ModifiedList,
    /// `MemoryPurgeLowPriorityStandbyList`.
    StandbyLowPriority,
    /// `MemoryPurgeStandbyList`.
    StandbyList,
    /// `SystemCombinePhysicalMemoryInformation`.
    CombinePages,
}

impl MemoryArea {
    /// Every area, in the order they run: trimmed working sets land on the modified and standby
    /// lists, flushed modified pages land on the standby list, so the standby purge comes last.
    pub const ALL: [MemoryArea; 6] = [
        MemoryArea::WorkingSet,
        MemoryArea::SystemFileCache,
        MemoryArea::ModifiedList,
        MemoryArea::CombinePages,
        MemoryArea::StandbyLowPriority,
        MemoryArea::StandbyList,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            MemoryArea::WorkingSet => "working_set",
            MemoryArea::SystemFileCache => "file_cache",
            MemoryArea::ModifiedList => "modified",
            MemoryArea::StandbyLowPriority => "standby_low",
            MemoryArea::StandbyList => "standby",
            MemoryArea::CombinePages => "combine",
        }
    }

    pub fn from_id(id: &str) -> Option<MemoryArea> {
        MemoryArea::ALL.into_iter().find(|a| a.id() == id)
    }

    /// Ticked in a fresh install: the two standby purges.
    pub const fn default_selected(self) -> bool {
        matches!(self, MemoryArea::StandbyList | MemoryArea::StandbyLowPriority)
    }

    /// Windows empties these for the whole system; one program's pages cannot be left out.
    pub const fn is_system_wide(self) -> bool {
        !matches!(self, MemoryArea::WorkingSet)
    }

    /// Text key of the area's name (extra catalog).
    pub const fn title_key(self) -> &'static str {
        match self {
            MemoryArea::WorkingSet => "RamAreaWorkingSet",
            MemoryArea::SystemFileCache => "RamAreaFileCache",
            MemoryArea::ModifiedList => "RamAreaModified",
            MemoryArea::StandbyLowPriority => "RamAreaStandbyLow",
            MemoryArea::StandbyList => "RamAreaStandby",
            MemoryArea::CombinePages => "RamAreaCombine",
        }
    }

    /// Text key of what cleaning the area costs.
    pub const fn cost_key(self) -> &'static str {
        match self {
            MemoryArea::WorkingSet => "RamAreaWorkingSetCost",
            MemoryArea::SystemFileCache => "RamAreaFileCacheCost",
            MemoryArea::ModifiedList => "RamAreaModifiedCost",
            MemoryArea::StandbyLowPriority => "RamAreaStandbyLowCost",
            MemoryArea::StandbyList => "RamAreaStandbyCost",
            MemoryArea::CombinePages => "RamAreaCombineCost",
        }
    }

    /// The list whose size shows what this area did, as read from a snapshot.
    pub fn list_size(self, s: &MemorySnapshot) -> Option<u64> {
        match self {
            MemoryArea::WorkingSet | MemoryArea::CombinePages => s.available,
            MemoryArea::SystemFileCache => s.file_cache,
            MemoryArea::ModifiedList => s.modified,
            MemoryArea::StandbyLowPriority => s.standby_low,
            MemoryArea::StandbyList => s.standby,
        }
    }
}

/// Default automatic limit: 1 GB ...
pub const DEFAULT_AUTO_LIMIT_MB: u32 = 1024;
/// ... or 10 % of RAM, whichever is lower.
pub const DEFAULT_AUTO_LIMIT_PCT: u8 = 10;
/// The automatic mode cleans at most once in this many seconds.
pub const AUTO_SPACING_SECS: u64 = 5 * 60;
/// The automatic mode reads available memory this often.
pub const AUTO_CHECK_SECS: u64 = 30;

/// RAM cleaner settings (stored in the user settings).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RamSettings {
    /// Ticked area ids ([`MemoryArea::id`]). Kept as text so an unknown id from a newer version
    /// never makes the whole settings file unreadable.
    pub areas: Vec<String>,
    /// Excluded programs by full exe path (a name alone could be copied).
    pub excluded: Vec<String>,
    /// Automatic mode (off by default).
    pub auto: bool,
    pub auto_limit_mb: u32,
    pub auto_limit_pct: u8,
}

impl Default for RamSettings {
    fn default() -> Self {
        Self {
            areas: MemoryArea::ALL.iter().filter(|a| a.default_selected()).map(|a| a.id().to_string()).collect(),
            excluded: Vec::new(),
            auto: false,
            auto_limit_mb: DEFAULT_AUTO_LIMIT_MB,
            auto_limit_pct: DEFAULT_AUTO_LIMIT_PCT,
        }
    }
}

impl RamSettings {
    /// Known areas only, in run order, each once; paths normalized; limits in range.
    pub fn sanitized(mut self) -> Self {
        let ticked = self.selected();
        self.areas = ticked.iter().map(|a| a.id().to_string()).collect();
        let mut seen = std::collections::HashSet::new();
        self.excluded = self
            .excluded
            .iter()
            .filter_map(|p| normalize_path(p).map(|n| (n, p.trim().to_string())))
            .filter(|(n, _)| seen.insert(n.clone()))
            .map(|(_, p)| p)
            .collect();
        self.auto_limit_mb = self.auto_limit_mb.clamp(128, 64 * 1024);
        self.auto_limit_pct = self.auto_limit_pct.clamp(1, 50);
        self
    }

    /// Ticked areas in run order.
    pub fn selected(&self) -> Vec<MemoryArea> {
        MemoryArea::ALL.into_iter().filter(|a| self.areas.iter().any(|id| id == a.id())).collect()
    }

    pub fn is_selected(&self, area: MemoryArea) -> bool {
        self.areas.iter().any(|id| id == area.id())
    }

    /// Tick or untick one area.
    pub fn set_selected(&mut self, area: MemoryArea, on: bool) {
        self.areas.retain(|id| id != area.id());
        if on {
            self.areas.push(area.id().to_string());
        }
        self.areas = self.selected().iter().map(|a| a.id().to_string()).collect();
    }

    /// Areas the automatic mode runs: the ticked ones without the working set, ever.
    pub fn auto_areas(&self) -> Vec<MemoryArea> {
        self.selected().into_iter().filter(|a| *a != MemoryArea::WorkingSet).collect()
    }

    pub fn is_excluded_path(&self, exe_path: Option<&str>) -> bool {
        is_user_excluded(exe_path, &self.excluded)
    }

    /// Exclude (true) or include again (false) a program by its full path. A path that is not
    /// absolute is refused, because a bare name could match a copy elsewhere.
    pub fn set_excluded(&mut self, exe_path: &str, on: bool) -> bool {
        let Some(norm) = normalize_path(exe_path) else { return false };
        self.excluded.retain(|p| normalize_path(p).as_deref() != Some(norm.as_str()));
        if on {
            self.excluded.push(exe_path.trim().to_string());
        }
        true
    }

    /// Limit in bytes: the MB limit or the percentage of RAM, whichever is lower. Without a
    /// total, only the MB limit.
    pub fn auto_limit_bytes(&self, total: Option<u64>) -> u64 {
        let mb = u64::from(self.auto_limit_mb) * 1024 * 1024;
        match total {
            Some(t) if t > 0 => mb.min(t / 100 * u64::from(self.auto_limit_pct)),
            _ => mb,
        }
    }
}

/// Full exe path in a comparable form: `\\?\` dropped, `/` as `\`, lower case. `None` for
/// anything that is not an absolute drive or UNC path.
pub fn normalize_path(path: &str) -> Option<String> {
    let p = path.trim().replace('/', "\\");
    let p = p.strip_prefix("\\\\?\\").map(str::to_string).unwrap_or(p);
    let bytes = p.as_bytes();
    let drive = bytes.len() >= 4 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\';
    let unc = p.starts_with("\\\\") && p.len() > 2;
    if !(drive || unc) || p.contains("\\..\\") || p.ends_with('\\') {
        return None;
    }
    Some(p.to_lowercase())
}

/// Excluded only by its full path; a program with the same name elsewhere is not.
pub fn is_user_excluded(exe_path: Option<&str>, excluded: &[String]) -> bool {
    let Some(norm) = exe_path.and_then(normalize_path) else { return false };
    excluded.iter().any(|e| normalize_path(e).as_deref() == Some(norm.as_str()))
}

/// Windows processes that are never cleaned.
pub const CRITICAL_PROCESSES: &[&str] = &[
    "system",
    "registry",
    "memory compression",
    "secure system",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "lsaiso.exe",
    "svchost.exe",
    "fontdrvhost.exe",
    "dwm.exe",
    "audiodg.exe",
    "msmpeng.exe",
    "nissrv.exe",
    "securityhealthservice.exe",
    "sgrmbroker.exe",
    "wudfhost.exe",
];

/// Anti-cheat services and their helpers: never cleaned (they watch memory and may flag it).
pub const ANTI_CHEAT_PROCESSES: &[&str] = &[
    "easyanticheat.exe",
    "easyanticheat_eos.exe",
    "beservice.exe",
    "beservice_x64.exe",
    "vgc.exe",
    "vgtray.exe",
    "faceitservice.exe",
    "faceit.exe",
    "eaanticheat.gameservice.exe",
    "pnkbstra.exe",
    "pnkbstrb.exe",
    "gameguard.des",
    "gamemon.des",
    "xigncode.exe",
    "esportal.exe",
];

/// Why a program is left alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protection {
    /// May be cleaned.
    None,
    Critical,
    AntiCheat,
    WinBlast,
    Foreground,
    /// On the user's exclusion list (full path).
    Excluded,
}

impl Protection {
    pub const fn is_protected(self) -> bool {
        !matches!(self, Protection::None)
    }

    /// Text key shown next to the program.
    pub const fn text_key(self) -> Option<&'static str> {
        match self {
            Protection::None => None,
            Protection::Critical => Some("RamProtCritical"),
            Protection::AntiCheat => Some("RamProtAntiCheat"),
            Protection::WinBlast => Some("RamProtSelf"),
            Protection::Foreground => Some("RamProtForeground"),
            Protection::Excluded => Some("RamProtExcluded"),
        }
    }
}

/// One running program's memory, as read without admin rights.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessMemory {
    pub pid: u32,
    pub name: String,
    /// Full exe path; `None` when Windows did not give it (protected or exited).
    pub exe_path: Option<String>,
    pub private_bytes: u64,
    pub working_set: u64,
    /// Private part of the working set.
    pub private_working_set: Option<u64>,
}

impl ProcessMemory {
    /// Private bytes that are not in the working set: in the page file, compressed, or on the
    /// standby/modified lists.
    pub fn private_outside_ws(&self) -> Option<u64> {
        self.private_working_set.map(|p| self.private_bytes.saturating_sub(p))
    }
}

/// What the exclusion check needs besides the process.
pub struct ProtectionContext<'a> {
    pub own_pid: u32,
    pub foreground_pid: Option<u32>,
    pub excluded: &'a [String],
}

/// Is this program left alone, and why. The always-excluded kinds come first.
pub fn protection(p: &ProcessMemory, ctx: &ProtectionContext) -> Protection {
    let name = p.name.to_lowercase();
    if p.pid == 0 || p.pid == 4 || CRITICAL_PROCESSES.contains(&name.as_str()) {
        Protection::Critical
    } else if ANTI_CHEAT_PROCESSES.contains(&name.as_str()) {
        Protection::AntiCheat
    } else if p.pid == ctx.own_pid {
        Protection::WinBlast
    } else if ctx.foreground_pid == Some(p.pid) {
        Protection::Foreground
    } else if is_user_excluded(p.exe_path.as_deref(), ctx.excluded) {
        Protection::Excluded
    } else {
        Protection::None
    }
}

/// The first excluded program (by full path) that runs now.
pub fn running_excluded<'a>(procs: &'a [ProcessMemory], excluded: &[String]) -> Option<&'a ProcessMemory> {
    procs.iter().find(|p| is_user_excluded(p.exe_path.as_deref(), excluded))
}

/// Memory lists at one moment, in bytes. `None` = not readable (with the reason in `note`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemorySnapshot {
    pub total: Option<u64>,
    pub available: Option<u64>,
    pub standby: Option<u64>,
    /// Priority 0 of the standby list (what the low-priority purge empties).
    pub standby_low: Option<u64>,
    pub modified: Option<u64>,
    pub file_cache: Option<u64>,
    /// Why the lists could not be read, when they could not.
    pub lists_note: Option<String>,
}

/// What one area's Windows call did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AreaRun {
    Done { pages_combined: Option<u64> },
    Unsupported(String),
    NoPrivilege(String),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AreaOutcome {
    pub area: MemoryArea,
    pub run: AreaRun,
    pub before: MemorySnapshot,
    pub after: MemorySnapshot,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessOutcome {
    pub pid: u32,
    pub name: String,
    pub ws_before: Option<u64>,
    pub ws_after: Option<u64>,
    pub error: Option<String>,
}

/// One clean, as measured.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanReport {
    pub areas: Vec<AreaOutcome>,
    pub processes: Vec<ProcessOutcome>,
    pub before: MemorySnapshot,
    pub after: MemorySnapshot,
    pub duration_ms: u64,
    pub automatic: bool,
    /// Set when the clean could not start at all (worker stopped, nothing readable).
    pub error: Option<String>,
}

impl CleanReport {
    /// Nothing was asked for, or every area that ran found its list already empty.
    pub fn nothing_to_clean(&self) -> bool {
        if self.error.is_some() {
            return false;
        }
        if self.areas.is_empty() && self.processes.is_empty() {
            return true;
        }
        self.processes.is_empty()
            && self.areas.iter().all(|a| {
                matches!(a.run, AreaRun::Done { pages_combined: None | Some(0) })
                    && a.area != MemoryArea::WorkingSet
                    && a.area.list_size(&a.before) == Some(0)
            })
    }

    pub fn any_failed(&self) -> bool {
        self.error.is_some() || self.areas.iter().any(|a| !matches!(a.run, AreaRun::Done { .. }))
    }
}

// ───────────────────────────── Automatic mode ─────────────────────────────

/// What the automatic mode decides on one reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutoDecision {
    Off,
    /// Only the working set is ticked, which never runs automatically.
    NothingTicked,
    /// Available memory could not be read: nothing is done on a guess.
    NotMeasured,
    /// Enough memory available.
    Enough,
    /// Cleaned less than 5 minutes ago.
    TooSoon { wait_secs: u64 },
    /// An excluded program runs.
    Paused(String),
    Run(Vec<MemoryArea>),
}

/// One reading for the automatic mode. Times are seconds on a monotonic clock.
#[derive(Debug, Clone)]
pub struct AutoInput<'a> {
    pub now_secs: u64,
    pub last_clean_secs: Option<u64>,
    pub available: Option<u64>,
    pub total: Option<u64>,
    /// Name of a running excluded program, if any.
    pub excluded_running: Option<&'a str>,
}

pub fn auto_decide(cfg: &RamSettings, input: &AutoInput) -> AutoDecision {
    if !cfg.auto {
        return AutoDecision::Off;
    }
    let areas = cfg.auto_areas();
    if areas.is_empty() {
        return AutoDecision::NothingTicked;
    }
    let Some(available) = input.available else { return AutoDecision::NotMeasured };
    if available >= cfg.auto_limit_bytes(input.total) {
        return AutoDecision::Enough;
    }
    if let Some(last) = input.last_clean_secs {
        let since = input.now_secs.saturating_sub(last);
        if since < AUTO_SPACING_SECS {
            return AutoDecision::TooSoon { wait_secs: AUTO_SPACING_SECS - since };
        }
    }
    if let Some(name) = input.excluded_running {
        return AutoDecision::Paused(name.to_string());
    }
    AutoDecision::Run(areas)
}

// ───────────────────────────── Read-only checks ─────────────────────────────

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryModule {
    /// `Win32_PhysicalMemory.Speed` (rated), MT/s.
    pub rated_mts: Option<u32>,
    /// `Win32_PhysicalMemory.ConfiguredClockSpeed`, MT/s.
    pub configured_mts: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageFile {
    pub name: String,
    /// `Win32_PageFileUsage.AllocatedBaseSize`, MB.
    pub allocated_mb: u64,
}

/// Facts the checks read. `None` = could not be read (with the reason where there is one).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RamFacts {
    pub modules: Option<Vec<MemoryModule>>,
    pub slots: Option<u32>,
    /// `Some(empty)` = no page file.
    pub page_files: Option<Vec<PageFile>>,
    pub total_ram_mb: Option<u64>,
    pub compression: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    Good,
    Advice,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RamCheck {
    pub id: &'static str,
    pub state: CheckState,
    pub text: String,
}

/// A page file smaller than this is "very small".
pub const SMALL_PAGE_FILE_MB: u64 = 1024;

pub fn ram_checks(f: &RamFacts, lang: Language) -> Vec<RamCheck> {
    let mut out = Vec::new();
    let check = |id, state, key: &str, args: &[&str]| RamCheck { id, state, text: trf(lang, key, args) };

    // Speed: the slowest module that reports both values.
    let speeds: Vec<(u32, u32)> = f
        .modules
        .iter()
        .flatten()
        .filter_map(|m| Some((m.rated_mts.filter(|v| *v > 0)?, m.configured_mts.filter(|v| *v > 0)?)))
        .collect();
    out.push(match speeds.iter().find(|(rated, cfg)| cfg < rated) {
        Some((rated, cfg)) => check("speed", CheckState::Advice, "RamCheckSpeedLow", &[&cfg.to_string(), &rated.to_string()]),
        None => match speeds.iter().map(|(_, c)| *c).min() {
            Some(c) => check("speed", CheckState::Good, "RamCheckSpeedOk", &[&c.to_string()]),
            None => check("speed", CheckState::Unknown, "RamCheckSpeedUnknown", &[]),
        },
    });

    out.push(match (f.modules.as_ref().map(Vec::len), f.slots) {
        (Some(1), Some(slots)) if slots >= 2 => check("channels", CheckState::Advice, "RamCheckOneModule", &[&slots.to_string()]),
        (Some(n), Some(slots)) if n > 0 => {
            check("channels", CheckState::Good, "RamCheckModulesOk", &[&n.to_string(), &slots.max(n as u32).to_string()])
        }
        _ => check("channels", CheckState::Unknown, "RamCheckModulesUnknown", &[]),
    });

    out.push(match &f.page_files {
        Some(files) if files.is_empty() => check("pagefile", CheckState::Advice, "RamCheckPageOff", &[]),
        Some(files) => {
            let mb: u64 = files.iter().map(|p| p.allocated_mb).sum();
            let size = fmt_bytes(mb * 1024 * 1024, lang);
            if mb < SMALL_PAGE_FILE_MB {
                check("pagefile", CheckState::Advice, "RamCheckPageSmall", &[&size])
            } else {
                check("pagefile", CheckState::Good, "RamCheckPageOk", &[&size])
            }
        }
        None => check("pagefile", CheckState::Unknown, "RamCheckPageUnknown", &[]),
    });

    out.push(match f.compression {
        Some(true) => check("compression", CheckState::Good, "RamCheckCompOn", &[]),
        Some(false) => check("compression", CheckState::Advice, "RamCheckCompOff", &[]),
        None => check("compression", CheckState::Unknown, "RamCheckCompUnknown", &[]),
    });
    out
}

// ───────────────────────────── Result texts ─────────────────────────────

/// Bytes as "512 MB" / "3.2 GB" / "800 KB", with the unit names of `lang` (Russian МБ, French Mo).
pub fn fmt_bytes(b: u64, lang: Language) -> String {
    const KB: f64 = 1024.0;
    let f = b as f64;
    let (num, key) = if f >= KB * KB * KB {
        (format!("{:.1}", f / (KB * KB * KB)), "RamUnitGb")
    } else if f >= KB * KB {
        (format!("{:.0}", f / (KB * KB)), "RamUnitMb")
    } else if f >= KB {
        (format!("{:.0}", f / KB), "RamUnitKb")
    } else {
        (b.to_string(), "RamUnitB")
    };
    trf(lang, key, &[&num])
}

/// Signed change as "+300 MB" / "-1.2 GB".
pub fn fmt_delta(before: u64, after: u64, lang: Language) -> String {
    if after >= before {
        format!("+{}", fmt_bytes(after - before, lang))
    } else {
        format!("-{}", fmt_bytes(before - after, lang))
    }
}

/// "before → after" only when both were measured; never a number from one side alone.
pub fn measured_change(before: Option<u64>, after: Option<u64>, lang: Language) -> Option<(String, String)> {
    Some((fmt_bytes(before?, lang), fmt_bytes(after?, lang)))
}

fn secs(ms: u64, lang: Language) -> String {
    trf(lang, "RamUnitSec", &[&format!("{:.1}", ms as f64 / 1000.0)])
}

/// The result as lines of text. Unmeasured values say so; no line holds a guessed number.
pub fn report_lines(r: &CleanReport, lang: Language) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(e) = &r.error {
        lines.push(trf(lang, "RamResError", &[e]));
        return lines;
    }
    if r.areas.is_empty() && r.processes.is_empty() {
        lines.push(trf(lang, "RamResNothingTicked", &[]));
        return lines;
    }
    if r.nothing_to_clean() {
        lines.push(trf(lang, "RamResNothing", &[]));
    }
    let avail = trf(lang, "RamAvailableLabel", &[]);
    match (r.before.available, r.after.available) {
        (Some(b), Some(a)) => lines.push(trf(lang, "RamResAvailable", &[&avail, &fmt_bytes(b, lang), &fmt_bytes(a, lang), &fmt_delta(b, a, lang)])),
        _ => lines.push(trf(lang, "RamResNotMeasured", &[&avail, &trf(lang, "RamWhyNoReading", &[])])),
    }
    for a in &r.areas {
        let name = trf(lang, a.area.title_key(), &[]);
        let took = secs(a.duration_ms, lang);
        lines.push(match &a.run {
            AreaRun::Done { pages_combined: Some(n) } => trf(lang, "RamResCombined", &[&name, &n.to_string(), &took]),
            AreaRun::Done { .. } => match measured_change(a.area.list_size(&a.before), a.area.list_size(&a.after), lang) {
                Some((b, af)) => trf(lang, "RamResArea", &[&name, &b, &af, &took]),
                None => {
                    let why = a.after.lists_note.clone().unwrap_or_else(|| trf(lang, "RamWhyNoReading", &[]));
                    trf(lang, "RamResAreaDone", &[&name, &why])
                }
            },
            AreaRun::Unsupported(why) => trf(lang, "RamResUnsupported", &[&name, why]),
            AreaRun::NoPrivilege(_) => trf(lang, "RamResNoPrivilege", &[&name]),
            AreaRun::Failed(why) => trf(lang, "RamResFailed", &[&name, why]),
        });
    }
    for p in &r.processes {
        lines.push(match (&p.error, measured_change(p.ws_before, p.ws_after, lang)) {
            (Some(e), _) => trf(lang, "RamResProcessFailed", &[&p.name, e]),
            (None, Some((b, a))) => trf(lang, "RamResProcess", &[&p.name, &b, &a]),
            (None, None) => trf(lang, "RamResNotMeasured", &[&p.name, &trf(lang, "RamWhyNoReading", &[])]),
        });
    }
    lines.push(trf(lang, "RamResTook", &[&secs(r.duration_ms, lang)]));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc(pid: u32, name: &str, path: Option<&str>) -> ProcessMemory {
        ProcessMemory {
            pid,
            name: name.into(),
            exe_path: path.map(str::to_string),
            private_bytes: 100,
            working_set: 80,
            private_working_set: Some(60),
        }
    }

    #[test]
    fn defaults_tick_only_the_two_standby_purges_and_auto_is_off() {
        let s = RamSettings::default();
        assert_eq!(s.selected(), vec![MemoryArea::StandbyLowPriority, MemoryArea::StandbyList]);
        assert!(!s.auto);
        assert_eq!((s.auto_limit_mb, s.auto_limit_pct), (1024, 10));
    }

    #[test]
    fn area_selection_keeps_run_order_and_drops_unknown_ids() {
        let mut s = RamSettings { areas: vec!["standby".into(), "bogus".into(), "working_set".into(), "standby".into()], ..Default::default() };
        s = s.sanitized();
        assert_eq!(s.areas, vec!["working_set", "standby"]);
        s.set_selected(MemoryArea::ModifiedList, true);
        assert_eq!(s.selected(), vec![MemoryArea::WorkingSet, MemoryArea::ModifiedList, MemoryArea::StandbyList]);
        s.set_selected(MemoryArea::WorkingSet, false);
        assert!(!s.is_selected(MemoryArea::WorkingSet));
        for a in MemoryArea::ALL {
            assert_eq!(MemoryArea::from_id(a.id()), Some(a));
        }
        // The standby purge runs after everything that fills the standby list.
        let pos = |a| MemoryArea::ALL.iter().position(|x| *x == a).unwrap();
        assert!(pos(MemoryArea::StandbyList) > pos(MemoryArea::ModifiedList));
        assert!(pos(MemoryArea::StandbyList) > pos(MemoryArea::WorkingSet));
    }

    #[test]
    fn exclusion_is_by_full_path_and_a_copy_elsewhere_is_not_excluded() {
        let mut s = RamSettings::default();
        assert!(s.set_excluded(r"C:\Games\Foo\foo.exe", true));
        assert!(!s.set_excluded("foo.exe", true), "a bare name is refused");
        assert!(s.is_excluded_path(Some(r"c:\games\foo\FOO.EXE")));
        assert!(s.is_excluded_path(Some(r"\\?\C:\Games\Foo\foo.exe")));
        assert!(s.is_excluded_path(Some("C:/Games/Foo/foo.exe")));
        assert!(!s.is_excluded_path(Some(r"C:\Users\x\Downloads\foo.exe")), "same name, other folder");
        assert!(!s.is_excluded_path(None), "no path, no match");
        assert!(!s.is_excluded_path(Some("foo.exe")));
        // Twice is kept once; including again removes it.
        assert!(s.set_excluded(r"C:\GAMES\foo\foo.exe", true));
        assert_eq!(s.excluded.len(), 1);
        assert!(s.set_excluded(r"c:\games\foo\foo.exe", false));
        assert!(s.excluded.is_empty());
        assert!(normalize_path(r"C:\a\..\b.exe").is_none());
    }

    #[test]
    fn always_excluded_programs_come_before_the_user_list() {
        let excluded = vec![r"C:\Games\game.exe".to_string()];
        let ctx = ProtectionContext { own_pid: 50, foreground_pid: Some(60), excluded: &excluded };
        assert_eq!(protection(&proc(4, "System", None), &ctx), Protection::Critical);
        assert_eq!(protection(&proc(700, "lsass.exe", Some(r"C:\Windows\System32\lsass.exe")), &ctx), Protection::Critical);
        assert_eq!(protection(&proc(701, "EasyAntiCheat.exe", None), &ctx), Protection::AntiCheat);
        assert_eq!(protection(&proc(50, "winblast0.exe", None), &ctx), Protection::WinBlast);
        assert_eq!(protection(&proc(60, "notepad.exe", None), &ctx), Protection::Foreground);
        assert_eq!(protection(&proc(61, "game.exe", Some(r"C:\Games\game.exe")), &ctx), Protection::Excluded);
        assert_eq!(protection(&proc(62, "game.exe", Some(r"D:\Copy\game.exe")), &ctx), Protection::None);
        assert!(!Protection::None.is_protected());
        assert!(Protection::Foreground.text_key().is_some());
    }

    fn auto_cfg() -> RamSettings {
        RamSettings { auto: true, ..Default::default() }
    }

    fn input(avail_mb: u64) -> AutoInput<'static> {
        AutoInput { now_secs: 10_000, last_clean_secs: None, available: Some(avail_mb << 20), total: Some(16 << 30), excluded_running: None }
    }

    #[test]
    fn automatic_mode_limits_spacing_and_pause() {
        let cfg = auto_cfg();
        // 16 GB: 10 % is 1.6 GB, so the 1 GB limit is the lower one.
        assert_eq!(cfg.auto_limit_bytes(Some(16 << 30)), 1 << 30);
        // 4 GB: 10 % = ~410 MB is lower than 1 GB.
        assert_eq!(cfg.auto_limit_bytes(Some(4 << 30)), (4u64 << 30) / 100 * 10);
        assert_eq!(cfg.auto_limit_bytes(None), 1 << 30);

        assert_eq!(auto_decide(&RamSettings::default(), &input(10)), AutoDecision::Off);
        assert_eq!(auto_decide(&cfg, &input(2048)), AutoDecision::Enough);
        assert_eq!(auto_decide(&cfg, &AutoInput { available: None, ..input(10) }), AutoDecision::NotMeasured);
        assert_eq!(auto_decide(&cfg, &input(500)), AutoDecision::Run(vec![MemoryArea::StandbyLowPriority, MemoryArea::StandbyList]));

        // At most once every 5 minutes.
        let soon = AutoInput { last_clean_secs: Some(10_000 - 299), ..input(500) };
        assert_eq!(auto_decide(&cfg, &soon), AutoDecision::TooSoon { wait_secs: 1 });
        let later = AutoInput { last_clean_secs: Some(10_000 - 300), ..input(500) };
        assert!(matches!(auto_decide(&cfg, &later), AutoDecision::Run(_)));

        // Paused while an excluded program runs.
        let paused = AutoInput { excluded_running: Some("game.exe"), ..input(500) };
        assert_eq!(auto_decide(&cfg, &paused), AutoDecision::Paused("game.exe".into()));
    }

    #[test]
    fn automatic_mode_never_cleans_working_sets() {
        let mut cfg = auto_cfg();
        cfg.areas = vec!["working_set".into()];
        assert_eq!(auto_decide(&cfg, &input(10)), AutoDecision::NothingTicked);
        cfg.set_selected(MemoryArea::ModifiedList, true);
        assert_eq!(auto_decide(&cfg, &input(10)), AutoDecision::Run(vec![MemoryArea::ModifiedList]));
    }

    #[test]
    fn running_excluded_finds_only_full_path_matches() {
        let excluded = vec![r"C:\Games\game.exe".to_string()];
        let procs = vec![proc(1, "game.exe", Some(r"D:\game.exe")), proc(2, "game.exe", Some(r"C:\Games\game.exe"))];
        assert_eq!(running_excluded(&procs, &excluded).map(|p| p.pid), Some(2));
        assert!(running_excluded(&procs[..1], &excluded).is_none());
    }

    fn snap(avail: Option<u64>, standby: Option<u64>) -> MemorySnapshot {
        MemorySnapshot { total: Some(8 << 30), available: avail, standby, ..Default::default() }
    }

    #[test]
    fn result_text_refuses_unmeasured_numbers() {
        assert_eq!(measured_change(Some(1 << 20), None, Language::English), None);
        assert_eq!(measured_change(None, Some(1 << 20), Language::English), None);
        let r = CleanReport {
            areas: vec![AreaOutcome {
                area: MemoryArea::StandbyList,
                run: AreaRun::Done { pages_combined: None },
                before: snap(None, None),
                after: MemorySnapshot { lists_note: Some("needs admin".into()), ..snap(None, None) },
                duration_ms: 5,
            }],
            before: snap(Some(3 << 30), None),
            after: snap(None, None),
            duration_ms: 1234,
            ..Default::default()
        };
        let lines = report_lines(&r, Language::English);
        let joined = lines.join("\n");
        assert!(!joined.contains("GB") && !joined.contains("MB"), "no figure from one side alone: {joined}");
        assert!(joined.contains("needs admin"), "{joined}");
        assert!(joined.contains("1.2 s"), "time taken is measured: {joined}");
    }

    #[test]
    fn result_text_shows_measured_before_and_after() {
        let r = CleanReport {
            areas: vec![
                AreaOutcome {
                    area: MemoryArea::StandbyList,
                    run: AreaRun::Done { pages_combined: None },
                    before: snap(Some(1 << 30), Some(2 << 30)),
                    after: snap(Some(3 << 30), Some(0)),
                    duration_ms: 300,
                },
                AreaOutcome {
                    area: MemoryArea::CombinePages,
                    run: AreaRun::Unsupported("old Windows".into()),
                    before: snap(None, None),
                    after: snap(None, None),
                    duration_ms: 0,
                },
            ],
            processes: vec![ProcessOutcome { pid: 9, name: "big.exe".into(), ws_before: Some(512 << 20), ws_after: Some(40 << 20), error: None }],
            before: snap(Some(1 << 30), Some(2 << 30)),
            after: snap(Some(3 << 30), Some(0)),
            duration_ms: 400,
            ..Default::default()
        };
        let joined = report_lines(&r, Language::English).join("\n");
        assert!(joined.contains("1.0 GB") && joined.contains("3.0 GB") && joined.contains("+2.0 GB"), "{joined}");
        assert!(joined.contains("2.0 GB") && joined.contains("0 B"), "{joined}");
        assert!(joined.contains("old Windows"), "{joined}");
        assert!(joined.contains("big.exe") && joined.contains("512 MB") && joined.contains("40 MB"), "{joined}");
        assert!(!r.nothing_to_clean());
    }

    #[test]
    fn nothing_to_clean_is_a_valid_result() {
        let empty = CleanReport::default();
        assert!(empty.nothing_to_clean());
        assert!(!report_lines(&empty, Language::German).is_empty());
        let already = CleanReport {
            areas: vec![AreaOutcome {
                area: MemoryArea::StandbyList,
                run: AreaRun::Done { pages_combined: None },
                before: snap(Some(1 << 30), Some(0)),
                after: snap(Some(1 << 30), Some(0)),
                duration_ms: 1,
            }],
            ..Default::default()
        };
        assert!(already.nothing_to_clean());
        assert!(!already.any_failed());
    }

    #[test]
    fn checks_give_advice_only_from_readings() {
        let all_unknown = ram_checks(&RamFacts::default(), Language::English);
        assert_eq!(all_unknown.len(), 4);
        assert!(all_unknown.iter().all(|c| c.state == CheckState::Unknown));

        let facts = RamFacts {
            modules: Some(vec![MemoryModule { rated_mts: Some(3200), configured_mts: Some(2133) }]),
            slots: Some(4),
            page_files: Some(vec![]),
            total_ram_mb: Some(16384),
            compression: Some(true),
        };
        let c = ram_checks(&facts, Language::English);
        assert_eq!(c[0].state, CheckState::Advice);
        assert!(c[0].text.contains("2133") && c[0].text.contains("3200"));
        assert_eq!(c[1].state, CheckState::Advice, "one module in four slots");
        assert_eq!(c[2].state, CheckState::Advice, "page file off");
        assert_eq!(c[3].state, CheckState::Good);

        let good = RamFacts {
            modules: Some(vec![MemoryModule { rated_mts: Some(3200), configured_mts: Some(3200) }; 2]),
            slots: Some(2),
            page_files: Some(vec![PageFile { name: r"C:\pagefile.sys".into(), allocated_mb: 4096 }]),
            total_ram_mb: Some(16384),
            compression: Some(false),
        };
        let c = ram_checks(&good, Language::English);
        assert_eq!([c[0].state, c[1].state, c[2].state], [CheckState::Good; 3]);
        assert!(c[2].text.contains("4.0 GB"));
        let small = RamFacts { page_files: Some(vec![PageFile { name: "x".into(), allocated_mb: 256 }]), ..good };
        assert_eq!(ram_checks(&small, Language::English)[2].state, CheckState::Advice);
    }

    #[test]
    fn every_text_key_exists_in_the_catalog() {
        for a in MemoryArea::ALL {
            assert!(crate::extra_i18n::is_extra_key(a.title_key()), "{}", a.title_key());
            assert!(crate::extra_i18n::is_extra_key(a.cost_key()), "{}", a.cost_key());
        }
        for p in [Protection::Critical, Protection::AntiCheat, Protection::WinBlast, Protection::Foreground, Protection::Excluded] {
            assert!(crate::extra_i18n::is_extra_key(p.text_key().unwrap()));
        }
    }
}
