//! SlintBridge: owns the window, the shared AppState handle, the shell binder and every view
//! binder, and drives the 100 ms UI tick (drain worker events -> sync stores -> persist prefs).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::ComponentHandle;

use crate::app::AppState;
use crate::core::settings::UserSettings;

use super::ctx::Ctx;
use super::shell::Shell;
use super::views::Views;
use super::{i18n, AppStore, AppTray, MainWindow, TrayMode, TrayProfile};

/// Apply persisted preferences to a fresh AppState (before the first frame).
pub fn apply_settings(s: &mut AppState, cfg: &UserSettings) {
    s.set_language(cfg.language);
    s.set_theme_mode(cfg.theme_mode);
    s.set_color_scheme(cfg.color_scheme);
    s.set_theme_style(cfg.theme_style);
    s.set_signature_theme(cfg.signature_theme);
    s.set_telemetry_interval_ms(cfg.telemetry_interval_ms);
    s.sidebar_open = cfg.sidebar_open;
    use crate::modes::thermal_modes::ThermalMode;
    s.thermal_mode = ThermalMode::from_index(cfg.thermal_mode as i32).unwrap_or(ThermalMode::Default);
    s.thermal_auto = cfg.thermal_auto;
    s.thermal_auto_ceiling =
        ThermalMode::from_index(cfg.thermal_auto_ceiling as i32).unwrap_or(ThermalMode::Performance);
    s.thermal_reverted_tweaks = cfg.thermal_reverted_tweaks.clone();
    crate::modes::thermal_modes::set_calibration(cfg.freq_calibration.clone());
    s.pawnio_dismissed = cfg.pawnio_dismissed;
    s.pawnio_auto = cfg.pawnio_auto;
    s.show_expert = cfg.show_expert;
    s.agent_window = cfg.agent_window;
    s.guard_ignored = cfg.guard_ignored.iter().cloned().collect();
    s.ram_settings = cfg.ram.clone();
    s.set_first_start_done(cfg.first_start_done);
    // Windows resets the GPU power limit on restart, and the user's chosen mode should hold
    // after a reboot: re-apply the levers of a non-default mode once at launch (no tweak
    // changes; recorded originals stay as they are).
    s.thermal_reapply_pending = s.thermal_mode != ThermalMode::Default;
}

pub struct SlintBridge {
    window: MainWindow,
    ctx: Ctx,
    shell: Shell,
    views: Views,
    saved: RefCell<UserSettings>,
    persist: bool,
    tray: RefCell<Option<AppTray>>,
    /// What the tray shows now: language, mode, Automatic, visible.
    tray_shows: Cell<Option<TrayKey>>,
    /// Tooltip the tray icon has now, when the icon was last looked for, and whether it was there.
    tray_tip: RefCell<String>,
    tray_checked: Cell<std::time::Instant>,
    tray_seen: Cell<bool>,
    /// The window was just opened and may still need its icon.
    icon_pending: Cell<bool>,
    timer: slint::Timer,
    /// Nobody can see the window: minimized or hidden in the tray.
    background: Cell<bool>,
    efficient: Cell<bool>,
    /// Started hidden at sign-in and the tray icon has not appeared yet.
    hidden_start: Cell<Option<std::time::Instant>>,
    /// When saving the settings last failed.
    save_failed: Cell<Option<std::time::Instant>>,
    /// Where the window was when it went to the tray; the new window is put there.
    placement: Cell<Option<crate::core::background::Placement>>,
    /// The window was opened again and still has to be put back to `placement`.
    placement_pending: Cell<bool>,
    /// A component made a hidden native window (Slint makes one, with its graphics device, for
    /// every component, also the tray icon's and the main window of a hidden start); the next
    /// tick lets it go.
    release_due: Cell<bool>,
    /// The event loop was ended only to let hidden windows go; `run` starts it again.
    releasing: Cell<bool>,
    /// The user ended the program (tray "Exit", closing the window without the tray).
    quitting: Rc<Cell<bool>>,
}

/// Slint destroys a hidden window together with its renderer (graphics device, surface, caches)
/// when this is set, and makes it again on `show`; the component with its state, models and
/// bindings stays. Without it the window of 1.9.x kept its graphics device in the tray.
const DESTROY_ON_HIDE: &str = "SLINT_DESTROY_WINDOW_ON_HIDE";

/// `WINBLAST_TRAY_WINDOW=keep` keeps the window and its graphics device in the tray, as 1.9.x
/// did (to compare memory, or should a graphics driver not cope with a new window).
const TRAY_WINDOW_ENV: &str = "WINBLAST_TRAY_WINDOW";

/// Should the window be destroyed while it is hidden in the tray?
pub fn release_window_in_tray(tray_window_env: Option<&str>) -> bool {
    !tray_window_env.is_some_and(|v| v.trim().eq_ignore_ascii_case("keep"))
}

/// Wait this long before saving again after a failed save.
const SAVE_RETRY: std::time::Duration = std::time::Duration::from_secs(5);

/// Show the window after a hidden start when the tray icon could not be added for this long.
const HIDDEN_START_FALLBACK: std::time::Duration = std::time::Duration::from_secs(60);

/// The tray icon is looked for this often; a missing one is added again.
const TRAY_CHECK: std::time::Duration = std::time::Duration::from_secs(3);

/// Language, mode, Automatic, visible, and a hash of the profiles menu.
type TrayKey = (crate::core::i18n::Language, crate::modes::thermal_modes::ThermalMode, bool, bool, u64);

/// The tray's "Profiles" submenu from the stored profiles (pure; the active one is checked).
pub fn tray_profile_items(entries: &[crate::backup::named_profiles::TrayEntry]) -> Vec<TrayProfile> {
    entries
        .iter()
        .map(|e| TrayProfile { id: e.id.as_str().into(), name: e.name.as_str().into(), active: e.active })
        .collect()
}

fn entries_hash(entries: &[crate::backup::named_profiles::TrayEntry]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for e in entries {
        (&e.id, &e.name, e.active).hash(&mut h);
    }
    h.finish()
}

/// UI tick while the window is visible.
const TICK: std::time::Duration = std::time::Duration::from_millis(100);
/// UI tick in the background: often enough to notice that the window is opened again.
const TICK_BACKGROUND: std::time::Duration = std::time::Duration::from_millis(500);

impl SlintBridge {
    /// Production constructor: preference changes are saved to disk.
    pub fn new(window: MainWindow, state: Rc<RefCell<AppState>>, settings: UserSettings) -> Rc<Self> {
        Self::build(window, state, settings, true)
    }

    /// Test/headless constructor: never writes the settings file.
    pub fn new_ephemeral(window: MainWindow, state: Rc<RefCell<AppState>>) -> Rc<Self> {
        Self::build(window, state, UserSettings { first_start_done: true, ..Default::default() }, false)
    }

    fn build(window: MainWindow, state: Rc<RefCell<AppState>>, settings: UserSettings, persist: bool) -> Rc<Self> {
        let ctx = Ctx::new(&window, state);
        let shell = Shell::new(&window, &settings);
        let views = Views::new(&window);
        let bridge = Rc::new(Self {
            window,
            ctx,
            shell,
            views,
            saved: RefCell::new(settings),
            persist,
            tray: RefCell::new(None),
            tray_shows: Cell::new(None),
            tray_tip: RefCell::new(String::new()),
            tray_checked: Cell::new(std::time::Instant::now()),
            tray_seen: Cell::new(false),
            icon_pending: Cell::new(false),
            timer: slint::Timer::default(),
            background: Cell::new(false),
            efficient: Cell::new(false),
            hidden_start: Cell::new(None),
            save_failed: Cell::new(None),
            placement: Cell::new(None),
            placement_pending: Cell::new(false),
            release_due: Cell::new(false),
            releasing: Cell::new(false),
            quitting: Rc::new(Cell::new(false)),
        });
        i18n::install(&bridge.window, &bridge.ctx);
        bridge.shell.bind(&bridge.window, &bridge.ctx);
        bridge.views.bind(&bridge.window, &bridge.ctx);
        bridge.sync();
        bridge
    }

    pub fn window(&self) -> &MainWindow {
        &self.window
    }

    pub fn ctx(&self) -> &Ctx {
        &self.ctx
    }

    /// Push the current AppState into every Slint store (active view gets full sync).
    pub fn sync(&self) {
        let Ok(s) = self.ctx.state.try_borrow() else {
            return; // a callback is mid-mutation; the next tick will sync
        };
        self.shell.sync(&self.window, &self.ctx, &s);
        self.views.sync(&self.window, &self.ctx, &s);
        self.ctx.dirty.set(false);
        self.sync_tray();
        let snapshot = self.shell.settings_snapshot(&s);
        drop(s);
        self.persist_if_changed(snapshot);
    }

    /// One UI tick: drain background worker events, then sync if anything changed. In the
    /// background nothing is drawn and no store is touched, only worker events are handled.
    pub fn tick(&self) {
        let mut busy = false;
        let changed = match self.ctx.state.try_borrow_mut() {
            Ok(mut s) => {
                s.background = self.background.get();
                let changed = s.poll_headless();
                busy = s.busy_mask() != 0;
                changed
            }
            Err(_) => false,
        };
        if !self.background.get() {
            if changed || self.ctx.dirty.get() {
                self.sync();
            }
        } else if changed || self.ctx.dirty.get() {
            // The next sync in the foreground shows what happened meanwhile.
            self.ctx.dirty.set(true);
            self.sync_tray();
            if let Ok(s) = self.ctx.state.try_borrow() {
                let snapshot = self.shell.settings_snapshot(&s);
                drop(s);
                self.persist_if_changed(snapshot);
            }
        }
        // Work the user started runs at full speed, also when the window is minimized.
        let efficient = self.background.get() && !busy;
        if self.persist && self.efficient.replace(efficient) != efficient {
            #[cfg(windows)]
            crate::core::background::set_efficiency(efficient);
        }
    }

    /// Window state changes: to the tray, back, minimized.
    fn watch_window(self: &Rc<Self>) {
        let w = self.window.window();
        if crate::core::background::take_show_request() {
            self.show_window();
            // The restore lands later; checking "minimized" now would send it straight back to the tray.
            self.set_background(false);
            return;
        }
        if self.icon_pending.get() && w.is_visible() && crate::core::window_icon::set_window_icon() {
            self.icon_pending.set(false);
        }
        self.restore_placement();
        self.release_hidden_windows();
        self.watch_tray();
        if let Some(since) = self.hidden_start.get() {
            if self.tray_seen.get() || w.is_visible() {
                self.hidden_start.set(None);
            } else if since.elapsed() >= HIDDEN_START_FALLBACK {
                // Without an icon nobody could reach the program.
                self.hidden_start.set(None);
                self.show_window();
            }
        }
        // Only with an icon to come back with; otherwise the window stays on the taskbar.
        if self.shell.tray_enabled() && self.tray_seen.get() && w.is_visible() && w.is_minimized() {
            self.hide_to_tray();
        }
        self.set_background(!w.is_visible() || w.is_minimized());
    }

    /// Ask Windows whether the icon is there and add it again when it is not: the taskbar was not
    /// up yet at sign-in, or Explorer was restarted.
    fn watch_tray(self: &Rc<Self>) {
        if self.tray.borrow().is_none() || !self.shell.tray_enabled() {
            self.tray_seen.set(false);
            return;
        }
        // Until the icon is seen for the first time it is looked for with every tick.
        let seen = self.tray_seen.get();
        if seen && self.tray_checked.get().elapsed() < TRAY_CHECK {
            return;
        }
        if crate::core::background::tray_icon_registered() {
            self.tray_seen.set(true);
            self.tray_checked.set(std::time::Instant::now());
        } else if seen || self.tray_checked.get().elapsed() >= TRAY_CHECK {
            tracing::warn!("the tray icon is missing, adding it again");
            self.tray_seen.set(false);
            self.start_tray();
        }
    }

    /// Windows has the tray icon (last check).
    pub fn tray_icon_seen(&self) -> bool {
        self.tray_seen.get()
    }

    /// Switch between the full and the resting mode.
    pub fn set_background(&self, background: bool) {
        if self.background.replace(background) == background {
            return;
        }
        if self.timer.running() {
            self.timer.set_interval(if background { TICK_BACKGROUND } else { TICK });
        }
        self.ctx.dirty.set(true);
        self.tick();
    }

    pub fn is_background(&self) -> bool {
        self.background.get()
    }

    /// Note where the window is; it is about to be hidden (and, see `DESTROY_ON_HIDE`, destroyed).
    fn remember_placement(&self) {
        #[cfg(windows)]
        if let Some(p) = crate::core::background::window_placement() {
            self.placement.set(Some(p));
        }
    }

    /// Hide the window in the tray. Slint destroys it with its graphics device; `show_window`
    /// makes a new one where this one was.
    fn hide_to_tray(&self) {
        self.remember_placement();
        let _ = self.window.hide();
        self.release_due.set(true);
    }

    /// Put a new window where the old one was. Slint makes it with the next pass of its event
    /// loop, so this is tried with every tick until the window is there.
    fn restore_placement(&self) {
        if !self.placement_pending.get() || !self.window.window().is_visible() {
            return;
        }
        let Some(p) = self.placement.get() else {
            self.placement_pending.set(false);
            return;
        };
        #[cfg(windows)]
        if crate::core::background::restore_window_placement(p) {
            self.placement_pending.set(false);
        }
        #[cfg(not(windows))]
        {
            let _ = p;
            self.placement_pending.set(false);
        }
    }

    /// Let hidden native windows and their graphics devices go. Slint makes a native window with
    /// a renderer for every component as soon as its event loop runs, also for the tray icon and
    /// for the main window of a hidden start, and keeps them while they stay hidden; it lets
    /// hidden windows go when its event loop ends. So the loop is ended once and `run` starts it
    /// again; timers, the tray icon and all state stay. A hidden window shown later is made anew.
    fn release_hidden_windows(&self) {
        if !self.release_due.replace(false) || !release_window_in_tray(std::env::var(TRAY_WINDOW_ENV).ok().as_deref()) {
            return;
        }
        self.releasing.set(true);
        let _ = slint::quit_event_loop();
    }

    /// Open the window, as the tray's "Open" and a second start do.
    pub fn show_window(&self) {
        let w = self.window.window();
        if !w.is_visible() {
            if let Some(p) = self.placement.get() {
                // A window destroyed while minimized would come back at Windows' parking place
                // for minimized windows (-32000, -32000); start the new one at the old place.
                w.set_position(slint::PhysicalPosition::new(p.normal.0, p.normal.1));
                w.set_maximized(p.maximized);
                self.placement_pending.set(true);
            }
            if let Err(e) = self.window.show() {
                tracing::error!("could not open the window: {e}");
            }
            self.restore_placement();
        }
        if w.is_minimized() {
            w.set_minimized(false);
        }
        self.icon_pending.set(true);
        #[cfg(windows)]
        crate::core::background::focus_window();
    }

    /// Show, hide and label the tray icon (it exists only in the real program, see `run`).
    fn sync_tray(&self) {
        let on = self.shell.tray_enabled();
        let mut slot = self.tray.borrow_mut();
        let Some(tray) = slot.as_mut() else { return };
        let Ok(s) = self.ctx.state.try_borrow() else { return };
        let mode = s.tr_x(&format!("ThermalMode{}", s.thermal_mode.key()), &[]);
        let tip = match s.live_cpu_temp() {
            Some(t) => format!("WinBlast Optimizer · {mode} · CPU {t:.0} °C"),
            None => format!("WinBlast Optimizer · {mode}"),
        };
        if *self.tray_tip.borrow() != tip {
            tray.set_tip(tip.as_str().into());
            *self.tray_tip.borrow_mut() = tip;
        }
        let profiles = s.tray_profiles();
        let key = (s.language, s.thermal_mode, s.thermal_auto, on, entries_hash(&profiles));
        if self.tray_shows.get() == Some(key) {
            return;
        }
        use crate::modes::thermal_modes::ThermalMode;
        tray.set_open_text(s.tr_x("TrayOpen", &[]).into());
        tray.set_exit_text(s.tr_x("TrayExit", &[]).into());
        tray.set_modes_text(s.tr_x("ThermalModesTitle", &[]).into());
        tray.set_auto_text(s.tr_x("ThermalAutoLabel", &[]).into());
        tray.set_auto(s.thermal_auto);
        let modes: Vec<TrayMode> = ThermalMode::ALL
            .iter()
            .map(|m| TrayMode {
                index: m.index() as i32,
                name: s.tr_x(&format!("ThermalMode{}", m.key()), &[]).into(),
                active: *m == s.thermal_mode,
            })
            .collect();
        tray.set_modes(slint::ModelRc::new(slint::VecModel::from(modes)));
        tray.set_profiles_text(s.tr_x("TrayProfiles", &[]).into());
        tray.set_profiles(slint::ModelRc::new(slint::VecModel::from(tray_profile_items(&profiles))));
        // A failed attempt is repeated with the next sync.
        let done = if on { tray.show() } else { tray.hide() };
        self.tray_shows.set(done.is_ok().then_some(key));
    }

    /// Text at the tray icon (mode and CPU temperature).
    pub fn tray_tip(&self) -> String {
        self.tray_tip.borrow().clone()
    }

    /// Make the tray icon, replacing one that Windows lost.
    fn start_tray(self: &Rc<Self>) {
        // The old icon goes first: both would use the same window class and id.
        let old = self.tray.borrow_mut().take();
        drop(old);
        self.tray_shows.set(None);
        self.tray_tip.borrow_mut().clear();
        self.tray_checked.set(std::time::Instant::now());
        let tray = match AppTray::new() {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!("no tray icon: {e}");
                return;
            }
        };
        let weak = Rc::downgrade(self);
        tray.on_open(move || {
            if let Some(b) = weak.upgrade() {
                b.show_window();
            }
        });
        let quitting = self.quitting.clone();
        tray.on_quit(move || {
            quitting.set(true);
            let _ = slint::quit_event_loop();
        });
        let c = self.ctx.clone();
        tray.on_select_mode(move |i| {
            if let Some(m) = crate::modes::thermal_modes::ThermalMode::from_index(i) {
                c.act(move |s| s.select_thermal_mode(m));
            }
        });
        // A profile that changes tweaks is never applied from the tray: the window opens on the
        // confirmation, which lists what changes; only its "yes" applies.
        let weak = Rc::downgrade(self);
        tray.on_select_profile(move |id| {
            let Some(b) = weak.upgrade() else { return };
            let id = id.to_string();
            if b.ctx.act(move |s| s.request_profile_switch(&id)) == Some(true) {
                b.show_window();
            }
        });
        let c = self.ctx.clone();
        tray.on_toggle_auto(move || {
            c.act(|s| s.set_thermal_auto(!s.thermal_auto));
        });
        *self.tray.borrow_mut() = Some(tray);
        // Its hidden native window has a graphics device of its own.
        self.release_due.set(true);
        self.sync_tray();
    }

    /// "Run at start-up": read the task (moving it to this program file if the old one is gone)
    /// and change it from the switch. Task Scheduler calls run on a worker thread.
    fn start_autostart(self: &Rc<Self>) {
        let store = self.window.global::<AppStore>();
        store.set_autostart_busy(true);
        let lang = self.ctx.state.try_borrow().map(|s| s.language).unwrap_or_default();
        spawn_autostart(self.window.as_weak(), lang, || {
            crate::core::updater::clean_staging();
            crate::core::autostart::repair_path()
        });
        let weak = Rc::downgrade(self);
        store.on_toggle_autostart(move || {
            let Some(b) = weak.upgrade() else { return };
            let store = b.window.global::<AppStore>();
            if store.get_autostart_busy() {
                return;
            }
            let on = !store.get_autostart();
            store.set_autostart_busy(true);
            store.set_autostart_error("".into());
            if on {
                // Started hidden at sign-in, it has to live in the tray.
                b.shell.set_tray_enabled(true);
                b.ctx.dirty.set(true);
            }
            let lang = b.ctx.state.try_borrow().map(|s| s.language).unwrap_or_default();
            spawn_autostart(b.window.as_weak(), lang, move || crate::core::autostart::set_enabled(on));
        });
    }

    /// "Install on this PC": read the uninstall entry (and after an update of the installed copy,
    /// write its new version), install from the button, and hand Uninstall over to
    /// `winblast0.exe uninstall`, which asks in Windows dialogs before it changes anything.
    fn start_install(self: &Rc<Self>) {
        let store = self.window.global::<AppStore>();
        store.set_install_admin(crate::core::elevation::is_elevated());
        store.set_install_busy(true);
        let lang = self.ctx.state.try_borrow().map(|s| s.language).unwrap_or_default();
        spawn_install(self.window.as_weak(), lang, |backend, layout, running| {
            if backend.is_elevated() {
                crate::tools::installer::refresh_entry(backend, layout, running, env!("CARGO_PKG_VERSION"))
                    .map_err(|e| e.to_string())?;
            }
            Ok(String::new())
        });
        let weak = Rc::downgrade(self);
        store.on_install_app(move || {
            let Some(b) = weak.upgrade() else { return };
            let store = b.window.global::<AppStore>();
            if store.get_install_busy() {
                return;
            }
            store.set_install_busy(true);
            store.set_install_error("".into());
            store.set_install_message("".into());
            let lang = b.ctx.state.try_borrow().map(|s| s.language).unwrap_or_default();
            spawn_install(b.window.as_weak(), lang, move |backend, layout, running| {
                let report = crate::tools::installer::install(backend, layout, running, env!("CARGO_PKG_VERSION"))
                    .map_err(|e| e.to_string())?;
                let dir = report.exe.parent().unwrap_or(&report.exe).display().to_string();
                Ok(crate::core::extra_i18n::trf(lang, "InstallDone", &[&dir]))
            });
        });
        let weak = Rc::downgrade(self);
        store.on_uninstall_app(move || {
            let Some(b) = weak.upgrade() else { return };
            let store = b.window.global::<AppStore>();
            let lang = b.ctx.state.try_borrow().map(|s| s.language).unwrap_or_default();
            // The uninstall waits until this process has let go of the single-instance lock.
            let started = std::env::current_exe().and_then(|exe| {
                crate::core::process::SilentCommand::new(exe)
                    .args([crate::core::install::UNINSTALL_ARG, crate::core::background::RESTARTED_ARG])
                    .spawn()
            });
            match started {
                Ok(_) => {
                    tracing::info!("uninstall started; closing");
                    let _ = slint::quit_event_loop();
                }
                Err(e) => {
                    let text = crate::core::extra_i18n::trf(lang, "UninstallFailed", &[&e.to_string()]);
                    store.set_install_error(text.into());
                }
            }
        });
    }

    fn persist_if_changed(&self, snapshot: UserSettings) {
        if !self.persist || *self.saved.borrow() == snapshot {
            return;
        }
        // A failed save (file locked by a virus scanner, say) is tried again with a later sync.
        if self.save_failed.get().is_some_and(|t| t.elapsed() < SAVE_RETRY) {
            return;
        }
        match snapshot.save() {
            Ok(_) => {
                self.save_failed.set(None);
                *self.saved.borrow_mut() = snapshot;
            }
            Err(e) => {
                tracing::warn!("could not save UI settings: {e}");
                self.save_failed.set(Some(std::time::Instant::now()));
            }
        }
    }

    /// Start the repeating UI tick on the Slint event loop. It ends with the bridge.
    pub fn start_ticking(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.timer.start(slint::TimerMode::Repeated, TICK, move || {
            if let Some(b) = weak.upgrade() {
                b.watch_window();
                b.tick();
            }
        });
    }

    pub fn run(self: &Rc<Self>) -> Result<(), slint::PlatformError> {
        // In the tray only the icon is left: Slint reads this each time a window is hidden.
        if release_window_in_tray(std::env::var(TRAY_WINDOW_ENV).ok().as_deref()) {
            std::env::set_var(DESTROY_ON_HIDE, "1");
            // Debug builds of wgpu switch on the Direct3D 12 debug layer, which ends the process
            // when a window is torn down, now every time it goes to the tray. Release builds
            // never have it; a value set by hand still wins.
            #[cfg(debug_assertions)]
            for var in ["WGPU_VALIDATION", "WGPU_DEBUG"] {
                if std::env::var_os(var).is_none() {
                    std::env::set_var(var, "0");
                }
            }
        } else {
            tracing::info!("{TRAY_WINDOW_ENV}=keep: the window keeps its graphics device in the tray");
            std::env::remove_var(DESTROY_ON_HIDE);
        }
        // Started by the sign-in task: stay next to the clock.
        let at_startup = std::env::args().any(|a| a == crate::core::autostart::STARTUP_ARG);
        if at_startup {
            self.shell.set_tray_enabled(true);
            self.ctx.dirty.set(true);
        }
        self.start_ticking();
        self.start_tray();
        self.start_autostart();
        self.start_install();
        let weak = Rc::downgrade(self);
        self.window.window().on_close_requested(move || {
            // Hiding the window does not end the loop; without the tray it has to end here.
            match weak.upgrade() {
                Some(b) if b.shell.tray_enabled() && b.tray.borrow().is_some() => {
                    b.remember_placement();
                    b.release_due.set(true);
                }
                Some(b) => {
                    b.quitting.set(true);
                    let _ = slint::quit_event_loop();
                }
                None => {
                    let _ = slint::quit_event_loop();
                }
            }
            slint::CloseRequestResponse::HideWindow
        });
        // The next tick (at most half a second later) shows the window.
        #[cfg(windows)]
        crate::core::background::listen_for_second_start();
        let _tour = std::env::var_os("WINBLAST_SCREENSHOT_DIR").map(|dir| self.start_screenshot_tour(dir.into()));
        if at_startup && self.tray.borrow().is_some() {
            self.hidden_start.set(Some(std::time::Instant::now()));
        } else {
            self.window.show()?;
        }
        let result = loop {
            let result = slint::run_event_loop_until_quit();
            // Ended only to let hidden windows go (see `release_hidden_windows`): go on.
            if result.is_err() || self.quitting.get() || !self.releasing.replace(false) {
                break result;
            }
            // The freed graphics memory is still committed in the heap.
            #[cfg(windows)]
            if !self.window.window().is_visible() {
                crate::core::background::release_free_heap();
            }
        };
        let _ = self.window.hide();
        result
    }

    /// Documentation helper: with `WINBLAST_SCREENSHOT_DIR` set, open each view named in
    /// `WINBLAST_SCREENSHOT_VIEWS` (comma-separated view ids, default: every view), wait
    /// `WINBLAST_SCREENSHOT_WAIT` seconds (default 6) for its read-only data, save the window as
    /// `NN-<view>.bmp` and quit. `WINBLAST_SCREENSHOT_HOVER=x,y` (logical px) parks the pointer
    /// there first to capture hover states. It only navigates and moves the pointer; it never
    /// presses a button.
    fn start_screenshot_tour(self: &Rc<Self>, dir: std::path::PathBuf) -> slint::Timer {
        use crate::app::ActiveView;
        let views: Vec<ActiveView> = match std::env::var("WINBLAST_SCREENSHOT_VIEWS") {
            Ok(list) => list.split(',').filter_map(|n| crate::ui_slint::shell::view_from_name(n.trim())).collect(),
            Err(_) => ActiveView::ALL_VIEWS.to_vec(),
        };
        let wait: u32 = std::env::var("WINBLAST_SCREENSHOT_WAIT").ok().and_then(|v| v.parse().ok()).unwrap_or(6).max(3);
        let hover: Option<(f32, f32)> = std::env::var("WINBLAST_SCREENSHOT_HOVER").ok().and_then(|v| {
            let (x, y) = v.split_once(',')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        });
        let _ = std::fs::create_dir_all(&dir);
        let weak = Rc::downgrade(self);
        let step = std::cell::Cell::new(0u32);
        let timer = slint::Timer::default();
        // The first view also waits for the startup scan.
        let first_wait = wait.max(20);
        timer.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(1), move || {
            let Some(b) = weak.upgrade() else { return };
            let n = step.get();
            step.set(n + 1);
            let mut elapsed = n;
            for (i, view) in views.iter().enumerate() {
                let w = if i == 0 { first_wait } else { wait };
                if elapsed == 0 {
                    b.ctx.act(|s| s.navigate(*view));
                    return;
                }
                if elapsed + 2 == w {
                    // Optional pointer position (logical px) so hover states (card lift, button
                    // scale) show up in the screenshot. Moving the pointer never clicks.
                    if let Some((x, y)) = hover {
                        b.window.window().dispatch_event(slint::platform::WindowEvent::PointerMoved {
                            position: slint::LogicalPosition::new(x, y),
                        });
                    }
                    return;
                }
                if elapsed == w {
                    let path = dir.join(format!("{:02}-{}.bmp", i + 1, view.name()));
                    match b.window.window().take_snapshot() {
                        Ok(buf) => {
                            if let Err(e) = write_bmp(&path, buf.width(), buf.height(), buf.as_bytes()) {
                                tracing::warn!("screenshot {}: {e}", path.display());
                            }
                        }
                        Err(e) => tracing::warn!("screenshot {}: {e}", path.display()),
                    }
                    return;
                }
                if elapsed < w {
                    return;
                }
                elapsed -= w + 1;
            }
            let _ = slint::quit_event_loop();
        });
        timer
    }
}

/// 32-bit top-down BMP from RGBA8 pixels (no image crate needed for the docs screenshots).
fn write_bmp(path: &std::path::Path, width: u32, height: u32, rgba: &[u8]) -> std::io::Result<()> {
    let data_len = width * height * 4;
    let mut out = Vec::with_capacity(54 + data_len as usize);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(54 + data_len).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(-(height as i32)).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    for px in rgba.as_chunks::<4>().0 {
        out.extend_from_slice(&[px[2], px[1], px[0], 255]);
    }
    std::fs::write(path, out)
}

/// Run a Task Scheduler call off the UI thread and show its result in the settings switch.
fn spawn_autostart(
    window: slint::Weak<MainWindow>,
    lang: crate::core::i18n::Language,
    job: impl FnOnce() -> Result<crate::core::autostart::AutostartState, String> + Send + 'static,
) {
    let fallback = window.clone();
    let spawned = std::thread::Builder::new().name("wb0-autostart".into()).spawn(move || {
        let result = job();
        if let Err(e) = &result {
            tracing::warn!("start-up task: {e}");
        }
        // After a failure the switch shows what Task Scheduler has now, next to the error.
        let (state, error) = match result {
            Ok(state) => (Some(state), None),
            Err(e) => (crate::core::autostart::state().ok(), Some(e)),
        };
        let _ = window.upgrade_in_event_loop(move |w| {
            let store = w.global::<AppStore>();
            store.set_autostart_busy(false);
            {
                if let Some(state) = state {
                    let path = match &state {
                        crate::core::autostart::AutostartState::On { command } => command.as_str(),
                        crate::core::autostart::AutostartState::Off => "",
                    };
                    store.set_autostart(!matches!(state, crate::core::autostart::AutostartState::Off));
                    store.set_autostart_path(path.into());
                }
                let text = error
                    .map(|e| crate::core::extra_i18n::trf(lang, "AutostartFailed", &[e.trim()]))
                    .unwrap_or_default();
                store.set_autostart_error(text.into());
            }
        });
    });
    if spawned.is_err() {
        tracing::warn!("start-up task: no worker thread");
        if let Some(w) = fallback.upgrade() {
            w.global::<AppStore>().set_autostart_busy(false);
        }
    }
}

/// Run an install step off the UI thread (copying the program file takes a moment), then show the
/// install state read back from the uninstall entry, with `job`'s message or error.
fn spawn_install(
    window: slint::Weak<MainWindow>,
    lang: crate::core::i18n::Language,
    job: impl FnOnce(&dyn crate::backend::SystemBackend, &crate::tools::installer::InstallLayout, &std::path::Path) -> Result<String, String>
        + Send
        + 'static,
) {
    use crate::backend::SystemBackend;
    use crate::tools::installer::{self, InstallState};
    let fallback = window.clone();
    let spawned = std::thread::Builder::new().name("wb0-install".into()).spawn(move || {
        let backend = crate::backend::RealBackend;
        let running = std::env::current_exe()
            .map(|p| std::path::PathBuf::from(crate::core::updater::clean_exe_path(&p.to_string_lossy())))
            .unwrap_or_default();
        let (result, state) = match backend.install_layout() {
            Some(layout) => {
                let result = job(&backend, &layout, &running);
                (result, Some(installer::state(&backend, &layout, &running)))
            }
            None => (Err("the Program Files or Start menu folder could not be located".to_string()), None),
        };
        if let Err(e) = &result {
            tracing::warn!("install: {e}");
        }
        let path = backend
            .reg_get_string(installer::HIVE, installer::UNINSTALL_KEY, "InstallLocation", None)
            .map(|v| v.value)
            .unwrap_or_default();
        let _ = window.upgrade_in_event_loop(move |w| {
            let store = w.global::<AppStore>();
            store.set_install_busy(false);
            store.set_installed(matches!(state, Some(InstallState::Installed { .. })));
            store.set_install_path(path.into());
            match result {
                Ok(message) => store.set_install_message(message.into()),
                Err(e) => {
                    store.set_install_error(crate::core::extra_i18n::trf(lang, "InstallFailed", &[e.trim()]).into())
                }
            }
        });
    });
    if spawned.is_err() {
        tracing::warn!("install: no worker thread");
        if let Some(w) = fallback.upgrade() {
            w.global::<AppStore>().set_install_busy(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::release_window_in_tray;

    #[test]
    fn the_tray_releases_the_window_unless_told_to_keep_it() {
        assert!(release_window_in_tray(None));
        assert!(release_window_in_tray(Some("")));
        assert!(release_window_in_tray(Some("release")));
        assert!(!release_window_in_tray(Some("keep")));
        assert!(!release_window_in_tray(Some(" KEEP ")));
    }
}
