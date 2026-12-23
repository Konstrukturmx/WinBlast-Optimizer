//! The 8 pages of the window (2.0) and the views each one holds as tabs. This is the only place
//! that says which view belongs where: the sidebar, the tab strip, the search (Ctrl+K) and the
//! page title all read it.

use super::{ActiveView, AppState};

/// A page of the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Home,
    Tweaks,
    Apps,
    Gaming,
    Cooling,
    Health,
    History,
    Settings,
}

impl Page {
    pub const ALL: [Page; 8] = [
        Page::Home,
        Page::Tweaks,
        Page::Apps,
        Page::Gaming,
        Page::Cooling,
        Page::Health,
        Page::History,
        Page::Settings,
    ];

    /// Id of the page; also the name of its icon in `ui/components/icon.slint`.
    pub fn id(self) -> &'static str {
        match self {
            Page::Home => "home",
            Page::Tweaks => "tweaks",
            Page::Apps => "apps",
            Page::Gaming => "gaming",
            Page::Cooling => "cooling",
            Page::Health => "health",
            Page::History => "history",
            Page::Settings => "settings",
        }
    }

    pub fn from_id(id: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.id() == id)
    }

    /// Text key of the page's name.
    pub fn label_key(self) -> &'static str {
        match self {
            Page::Home => "PageHome",
            Page::Tweaks => "PageTweaks",
            Page::Apps => "PageApps",
            Page::Gaming => "NavGaming",
            Page::Cooling => "PageCooling",
            Page::Health => "PageHealth",
            Page::History => "PageHistory",
            Page::Settings => "NavSettings",
        }
    }

    /// The views of the page, in tab order. The first one opens on the first visit.
    pub fn tabs(self) -> &'static [ActiveView] {
        match self {
            Page::Home => &[ActiveView::EasyDashboard],
            Page::Tweaks => &[
                ActiveView::AdvancedMatrix,
                ActiveView::PrivacyShield,
                ActiveView::GpuTuning,
                ActiveView::WinTune,
            ],
            Page::Apps => &[ActiveView::CleanAndApps, ActiveView::StartupAndTasks],
            Page::Gaming => &[ActiveView::GamingStats, ActiveView::GameProfiles, ActiveView::GamePrerequisites],
            Page::Cooling => &[ActiveView::ThermalMonitor, ActiveView::CoreParking],
            Page::Health => &[
                ActiveView::AutomationCenter,
                ActiveView::DiskHealth,
                ActiveView::WindowsRepair,
                ActiveView::FaultDiagnostics,
                ActiveView::DriverBios,
                ActiveView::NetworkDiag,
                ActiveView::PerformanceTests,
                ActiveView::LatencyTester,
                ActiveView::HardwareView,
            ],
            Page::History => &[ActiveView::BackupCenter, ActiveView::WindowsSetup],
            Page::Settings => &[ActiveView::Settings, ActiveView::SupportAbout],
        }
    }
}

/// Names of pages that 2.0 took out, and the view that has their switches or facts now. Old links
/// and searches for the old name still arrive somewhere useful.
pub const OLD_VIEWS: [(&str, &str, ActiveView); 5] = [
    ("goal_planner", "NavGoalPlanner", ActiveView::AutomationCenter),
    ("game_overlay", "NavGameOverlay", ActiveView::AdvancedMatrix),
    ("game_suitability", "NavGameSuitability", ActiveView::GamingStats),
    ("fps_benchmark", "NavFpsBench", ActiveView::GamingStats),
    ("changelog", "ChangelogTitle", ActiveView::BackupCenter),
];

impl ActiveView {
    /// The page that holds this view.
    pub fn page(self) -> Page {
        match self {
            ActiveView::EasyDashboard => Page::Home,
            ActiveView::AdvancedMatrix | ActiveView::PrivacyShield | ActiveView::GpuTuning | ActiveView::WinTune => Page::Tweaks,
            ActiveView::CleanAndApps | ActiveView::StartupAndTasks => Page::Apps,
            ActiveView::GamingStats | ActiveView::GameProfiles | ActiveView::GamePrerequisites => Page::Gaming,
            ActiveView::ThermalMonitor | ActiveView::CoreParking => Page::Cooling,
            ActiveView::AutomationCenter
            | ActiveView::DiskHealth
            | ActiveView::WindowsRepair
            | ActiveView::FaultDiagnostics
            | ActiveView::DriverBios
            | ActiveView::NetworkDiag
            | ActiveView::PerformanceTests
            | ActiveView::LatencyTester
            | ActiveView::HardwareView => Page::Health,
            ActiveView::BackupCenter | ActiveView::WindowsSetup => Page::History,
            ActiveView::Settings | ActiveView::SupportAbout => Page::Settings,
        }
    }

    /// Text key of the view's tab (and of its line in the search).
    pub fn label_key(self) -> &'static str {
        match self {
            ActiveView::EasyDashboard => "PageHome",
            ActiveView::AdvancedMatrix => "NavFpsOptimization",
            ActiveView::PrivacyShield => "NavPrivacyShield",
            ActiveView::GpuTuning => "NavGpuMsiHags",
            ActiveView::WinTune => "NavWinTune",
            ActiveView::CleanAndApps => "NavCleanApps",
            ActiveView::StartupAndTasks => "NavStartupTasks",
            ActiveView::GamingStats => "NavGamingStats",
            ActiveView::GameProfiles => "NavGameProfiles",
            ActiveView::GamePrerequisites => "NavGamePrereqs",
            ActiveView::ThermalMonitor => "NavThermal",
            ActiveView::CoreParking => "NavCoreParking",
            ActiveView::AutomationCenter => "NavPresetsAutomation",
            ActiveView::DiskHealth => "NavDisks",
            ActiveView::WindowsRepair => "NavWindowsRepair",
            ActiveView::FaultDiagnostics => "NavFaultDiag",
            ActiveView::DriverBios => "NavDriverBios",
            ActiveView::NetworkDiag => "NavNetwork",
            ActiveView::PerformanceTests => "NavPerfTests",
            ActiveView::LatencyTester => "NavLatency",
            ActiveView::HardwareView => "NavHardware",
            ActiveView::BackupCenter => "NavBackupReport",
            ActiveView::WindowsSetup => "NavWindowsSetup",
            ActiveView::Settings => "NavSettings",
            ActiveView::SupportAbout => "NavSupportAbout",
        }
    }
}

/// The tab each page showed last (this session).
#[derive(Debug, Clone, Copy)]
pub struct LastTabs([ActiveView; Page::ALL.len()]);

impl Default for LastTabs {
    fn default() -> Self {
        LastTabs(Page::ALL.map(|p| p.tabs()[0]))
    }
}

impl LastTabs {
    pub fn get(&self, page: Page) -> ActiveView {
        self.0[page as usize]
    }

    pub fn remember(&mut self, view: ActiveView) {
        self.0[view.page() as usize] = view;
    }
}

impl AppState {
    /// Open a page on the tab it showed last.
    pub fn open_page(&mut self, page: Page) {
        self.navigate(self.last_tabs.get(page));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_view_is_a_tab_of_its_page_and_of_no_other() {
        for view in ActiveView::ALL_VIEWS {
            let holders: Vec<Page> = Page::ALL.into_iter().filter(|p| p.tabs().contains(&view)).collect();
            assert_eq!(holders, [view.page()], "{view:?}");
        }
        let tabs: usize = Page::ALL.iter().map(|p| p.tabs().len()).sum();
        assert_eq!(tabs, ActiveView::ALL_VIEWS.len(), "a view is listed twice in one page");
    }

    /// Ctrl+Tab walks the views in the order the pages show them.
    #[test]
    fn the_keyboard_order_is_the_page_order() {
        let by_page: Vec<ActiveView> = Page::ALL.iter().flat_map(|p| p.tabs().iter().copied()).collect();
        assert_eq!(by_page, ActiveView::ALL_VIEWS);
    }

    #[test]
    fn page_ids_are_unique_and_resolve() {
        for p in Page::ALL {
            assert_eq!(Page::from_id(p.id()), Some(p));
            assert_eq!(Page::ALL[p as usize], p, "ALL must follow the declaration order");
        }
        assert_eq!(Page::from_id("nope"), None);
    }

    #[test]
    fn old_names_are_not_views_any_more() {
        for (old, _, _) in OLD_VIEWS {
            assert!(ActiveView::ALL_VIEWS.iter().all(|v| v.name() != old), "{old}");
        }
    }
}
