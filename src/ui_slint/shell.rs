//! Shell binder: top bar, sidebar, page tabs, status bar, last changes, looks, HUD, diff modal.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use slint::{ComponentHandle, Model, SharedString, VecModel};

use crate::app::first_start::{Care, Step, Usage};
use crate::app::pages::{Page, OLD_VIEWS};
use crate::app::{ActiveView, AppState, EngineMode};
use crate::core::i18n::{Language, TextKey};
use crate::core::settings::UserSettings;
use crate::core::status_i18n::StatusMessageSpec;
use crate::core::text_render::{self, RenderMode};
use crate::core::theme::{ColorScheme, SignatureTheme, ThemeMode, ThemePalette, UiThemeStyle};
use crate::scanner::TweakState;

use super::ctx::Ctx;
use super::models::{new_model, sync_vec};
use super::{i18n, palette, theme, AppStore, ChangelogEntry, ChoiceItem, DiffRowData, FirstStartStore, Fx, MainWindow, NavPage, NavTab, PaletteItem, Scale, ThemeCard, ToastItem, Typo};

/// Most toasts kept on screen at once (oldest is dropped first).
pub const MAX_TOASTS: usize = 3;

/// Text settings held by the shell (saved with the other UI preferences).
pub struct TextSettings {
    pub font: Cell<usize>,
    pub mode: Cell<RenderMode>,
    pub contrast: Cell<u8>,
    /// The UI language is Simplified Chinese: the UI font is then Noto Sans SC.
    pub chinese: Cell<bool>,
}

impl TextSettings {
    fn from_settings(settings: &UserSettings) -> Self {
        TextSettings {
            font: Cell::new(text_render::font_index(&settings.ui_font).unwrap_or(0)),
            mode: Cell::new(text_render::resolve_mode(&settings.text_rendering)),
            contrast: Cell::new(settings.text_contrast.min(100)),
            chinese: Cell::new(settings.language == Language::Chinese),
        }
    }

    /// Push font, mode and contrast to Slint and the text engine, then repaint.
    pub fn apply(&self, window: &MainWindow) {
        let family = text_render::effective_family(self.chinese.get(), self.font.get());
        window.global::<Typo>().set_ui(family.into());
        text_render::apply(self.mode.get(), self.contrast.get());
        window.window().request_redraw();
    }
}

/// Longest toast text in characters; the status bar keeps the full message.
const TOAST_MAX_CHARS: usize = 160;

/// Shorten a toast text to `TOAST_MAX_CHARS` characters on a char boundary, ending in "…".
fn truncate_toast(text: &str) -> String {
    match text.char_indices().nth(TOAST_MAX_CHARS) {
        None => text.to_string(),
        Some(_) => {
            let end = text.char_indices().nth(TOAST_MAX_CHARS - 1).map_or(text.len(), |(i, _)| i);
            format!("{}…", text[..end].trim_end())
        }
    }
}

/// Toast tone for a finished status message, or `None` when the message is progress/selection
/// chatter that the footer already shows (no toast).
pub fn toast_tone(spec: &StatusMessageSpec, text: &str) -> Option<&'static str> {
    let dbg = format!("{spec:?}");
    let name = dbg.split(['(', ' ', '{']).next().unwrap_or_default();
    if text.trim().is_empty() || name.ends_with("ing") || name == "ScanningStart" {
        return None;
    }
    if matches!(name, "StagedCount" | "SelectedCount" | "DeselectedAll" | "LanguageChanged") {
        return None;
    }
    if ["Fail", "Error", "Panic", "Refused", "NotFound"].iter().any(|k| name.contains(k)) {
        return Some("danger");
    }
    if matches!(name, "NothingStaged" | "NoCleanupSelected" | "LatencyRunTestFirst") {
        return Some("warning");
    }
    if matches!(name, "Raw" | "ActionMessage" | "WinGetResult") {
        let t = text.trim_end();
        if t.ends_with("...") || t.ends_with('…') {
            return None; // free-form progress line
        }
        return Some("info");
    }
    if name.starts_with("ModeSwitched") {
        return Some("info");
    }
    Some("success")
}

pub const THEME_STYLES: [(UiThemeStyle, &str); 5] = [
    (UiThemeStyle::Glassy, "Glassy (Mica / Acrylic)"),
    (UiThemeStyle::Minimalistic, "Minimalistic (Flat Swiss)"),
    (UiThemeStyle::Classic, "Classic (Win2000 Retro)"),
    (UiThemeStyle::Compact, "Compact (High Density)"),
    (UiThemeStyle::Materialistic, "Materialistic (MD3 Expressive)"),
];

pub const COLOR_SCHEMES: [ColorScheme; 4] = ColorScheme::ALL;

/// Mode, scheme, style, reduced motion and signature look last pushed to the Slint `Theme`.
type AppliedTheme = (ThemeMode, ColorScheme, UiThemeStyle, bool, Option<SignatureTheme>);

/// Gallery id of a classic scheme card ("classic-0" ..).
fn classic_card_id(i: usize) -> String {
    format!("classic-{i}")
}

fn classic_card_scheme(id: &str) -> Option<ColorScheme> {
    id.strip_prefix("classic-").and_then(|i| i.parse::<usize>().ok()).and_then(|i| COLOR_SCHEMES.get(i).copied())
}

/// Translation keys of the classic scheme cards (plain names, no emoji).
const CLASSIC_CARD_KEYS: [(&str, &str); 4] = [
    ("ThemeCyberIndigo", "ThemeCyberIndigoDesc"),
    ("ThemeMidnightStealth", "ThemeMidnightStealthDesc"),
    ("ThemeEmeraldMint", "ThemeEmeraldMintDesc"),
    ("ThemeCrimsonSunset", "ThemeCrimsonSunsetDesc"),
];

fn card_of(p: &ThemePalette, id: String, name_key: &str, desc_key: &str, selected: bool, variants: (&str, &str, bool)) -> ThemeCard {
    let c = theme::to_slint;
    ThemeCard {
        id: id.into(),
        name_key: name_key.into(),
        desc_key: desc_key.into(),
        signature: p.signature.is_some(),
        selected,
        variant_a_key: variants.0.into(),
        variant_b_key: variants.1.into(),
        variant_b_on: variants.2,
        kind: p.backdrop.id(),
        bg: c(p.canvas_top),
        canvas_bottom: c(p.canvas_bottom),
        sidebar: c(p.bg_sidebar.alpha(1.0)),
        card: c(p.bg_card.alpha(1.0)),
        border: c(p.border),
        accent: c(p.accent),
        accent2: c(p.accent2),
        text: c(p.text_primary),
        muted: c(p.text_muted),
        radius: p.card_radius,
    }
}

/// The gallery: Aurora, Neon Grid, Phosphor (one card, Green/Amber), Paper & Ink, then the four
/// classic schemes in the current mode and style (each with its own Dark/Light switch).
fn theme_cards(s: &AppState) -> (Vec<ThemeCard>, Vec<ThemeCard>) {
    theme_cards_for(s.signature_theme, s.theme_mode, s.color_scheme, s.theme_style)
}

/// Gallery cards (signature row, classic row) for the given choice.
pub fn theme_cards_for(
    signature: Option<SignatureTheme>,
    mode: ThemeMode,
    scheme: ColorScheme,
    style: UiThemeStyle,
) -> (Vec<ThemeCard>, Vec<ThemeCard>) {
    let mut out = Vec::new();
    let amber = signature == Some(SignatureTheme::PhosphorAmber);
    for sig in [SignatureTheme::Aurora, SignatureTheme::NeonGrid, SignatureTheme::PhosphorGreen, SignatureTheme::PaperInk] {
        let (shown, variants) = match sig {
            SignatureTheme::PhosphorGreen => {
                (if amber { SignatureTheme::PhosphorAmber } else { sig }, ("ThemeGreen", "ThemeAmber", amber))
            }
            _ => (sig, ("", "", false)),
        };
        let selected = match sig {
            SignatureTheme::PhosphorGreen => matches!(signature, Some(SignatureTheme::PhosphorGreen | SignatureTheme::PhosphorAmber)),
            _ => signature == Some(sig),
        };
        let id = if sig == SignatureTheme::PhosphorGreen { "phosphor".to_string() } else { sig.id().to_string() };
        out.push(card_of(&ThemePalette::signature(shown), id, sig.name_key(), sig.desc_key(), selected, variants));
    }
    let light = mode == ThemeMode::Light;
    let mut classic = Vec::new();
    for (i, cs) in COLOR_SCHEMES.iter().enumerate() {
        let p = ThemePalette::new(mode, *cs, style);
        let selected = signature.is_none() && scheme == *cs;
        let (name, desc) = CLASSIC_CARD_KEYS[i];
        classic.push(card_of(&p, classic_card_id(i), name, desc, selected, ("ThemeVariantDark", "ThemeVariantLight", light)));
    }
    (out, classic)
}

const LANGUAGE_EN_NAMES: [&str; 8] = [
    "English", "Turkish", "German", "French", "Spanish", "Russian", "Simplified Chinese", "Japanese",
];

/// Resolve a view id ("dashboard", "matrix", ...) to an ActiveView. The name of a page that 2.0
/// took out leads to the view that has its switches now.
pub fn view_from_name(name: &str) -> Option<ActiveView> {
    ActiveView::ALL_VIEWS
        .iter()
        .copied()
        .find(|v| v.name() == name)
        .or_else(|| OLD_VIEWS.iter().find(|(old, ..)| *old == name).map(|(_, _, v)| *v))
}

/// Changes listed on Home.
const LAST_CHANGES: usize = 5;

/// UI-side cached state for the shell.
pub struct Shell {
    changelog: Rc<VecModel<ChangelogEntry>>,
    diff_rows: Rc<VecModel<DiffRowData>>,
    first_rows: Rc<VecModel<DiffRowData>>,
    languages: Rc<VecModel<ChoiceItem>>,
    styles: Rc<VecModel<ChoiceItem>>,
    signature_cards: Rc<VecModel<ThemeCard>>,
    classic_cards: Rc<VecModel<ThemeCard>>,
    pages: Rc<VecModel<NavPage>>,
    page_tabs: Rc<VecModel<NavTab>>,
    hud_since: Cell<Option<Instant>>,
    applied_theme: Cell<Option<AppliedTheme>>,
    zoom: Rc<Cell<f32>>,
    reduced_motion: Rc<Cell<bool>>,
    tray: Rc<Cell<bool>>,
    /// Settings → Text: index into UI_FONTS, render mode and contrast.
    text: Rc<TextSettings>,
    ui_fonts: Rc<VecModel<ChoiceItem>>,
    palette: Rc<VecModel<PaletteItem>>,
    toasts: Rc<VecModel<ToastItem>>,
    /// Last status spec seen by `sync` (None until the first sync, which never toasts).
    last_status: RefCell<Option<StatusMessageSpec>>,
    toast_seq: Cell<i32>,
}

impl Shell {
    pub fn new(window: &MainWindow, settings: &UserSettings) -> Self {
        let store = window.global::<AppStore>();
        let (changelog, c_rc) = new_model();
        let (diff_rows, d_rc) = new_model();
        let (first_rows, first_rc) = new_model();
        window.global::<FirstStartStore>().set_rows(first_rc);
        let (languages, l_rc) = new_model();
        let (styles, s_rc) = new_model();
        let (signature_cards, sig_rc) = new_model();
        let (classic_cards, cl_rc) = new_model();
        let (pages, pages_rc) = new_model();
        let (page_tabs, tabs_rc) = new_model();
        let (palette, p_rc) = new_model();
        let (toasts, t_rc) = new_model();
        let (ui_fonts, uf_rc) = new_model();
        store.set_ui_fonts(uf_rc);
        let text = Rc::new(TextSettings::from_settings(settings));
        text.apply(window);
        store.set_palette_items(p_rc);
        store.set_toasts(t_rc);
        store.set_changelog(c_rc);
        store.set_diff_rows(d_rc);
        store.set_languages(l_rc);
        store.set_theme_styles(s_rc);
        store.set_signature_cards(sig_rc);
        store.set_classic_cards(cl_rc);
        store.set_pages(pages_rc);
        store.set_page_tabs(tabs_rc);
        store.set_app_version(env!("CARGO_PKG_VERSION").into());
        let zoom = settings.ui_zoom;
        window.global::<Scale>().set_factor(zoom);
        store.set_zoom(zoom);
        Self {
            changelog,
            diff_rows,
            first_rows,
            languages,
            styles,
            signature_cards,
            classic_cards,
            pages,
            page_tabs,
            hud_since: Cell::new(None),
            applied_theme: Cell::new(None),
            zoom: Rc::new(Cell::new(zoom)),
            reduced_motion: Rc::new(Cell::new(settings.reduced_motion)),
            tray: Rc::new(Cell::new(settings.tray)),
            text,
            ui_fonts,
            palette,
            toasts,
            last_status: RefCell::new(None),
            toast_seq: Cell::new(0),
        }
    }

    pub fn bind(&self, window: &MainWindow, ctx: &Ctx) {
        let store = window.global::<AppStore>();

        let c = ctx.clone();
        store.on_navigate(move |name| {
            if let Some(view) = view_from_name(name.as_str()) {
                c.act(|s| s.navigate(view));
            } else {
                tracing::warn!("navigate: unknown view id {name}");
            }
        });
        let c = ctx.clone();
        store.on_open_page(move |id| match Page::from_id(id.as_str()) {
            Some(page) => {
                c.act(|s| s.open_page(page));
            }
            None => tracing::warn!("open-page: unknown page id {id}"),
        });
        let c = ctx.clone();
        store.on_set_engine_instant(move |instant| {
            c.act(|s| {
                let want = if instant { EngineMode::Instant } else { EngineMode::Normal };
                if s.engine_mode != want {
                    s.toggle_engine_mode();
                }
            });
        });
        let c = ctx.clone();
        store.on_toggle_sidebar(move || {
            c.act(|s| s.toggle_sidebar());
        });
        let c = ctx.clone();
        store.on_set_language(move |idx| {
            if let Some(lang) = usize::try_from(idx).ok().and_then(|i| Language::ALL.get(i).copied()) {
                c.act(|s| s.set_language(lang));
            }
        });
        let c = ctx.clone();
        store.on_toggle_theme_mode(move || {
            c.act(|s| s.toggle_theme_mode());
        });
        let c = ctx.clone();
        store.on_set_theme_style(move |idx| {
            if let Some((style, _)) = usize::try_from(idx).ok().and_then(|i| THEME_STYLES.get(i).copied()) {
                c.act(|s| s.set_theme_style(style));
            }
        });
        let c = ctx.clone();
        store.on_select_theme(move |id| {
            let id = id.as_str();
            if let Some(sig) = SignatureTheme::from_id(id) {
                c.act(|s| s.set_signature_theme(Some(sig)));
            } else if let Some(cs) = classic_card_scheme(id) {
                c.act(|s| s.set_color_scheme(cs));
            }
        });
        let c = ctx.clone();
        store.on_set_theme_variant(move |id, variant| {
            let b = variant.as_str() == "b";
            let id = id.as_str();
            if id.starts_with("phosphor") {
                let sig = if b { SignatureTheme::PhosphorAmber } else { SignatureTheme::PhosphorGreen };
                c.act(|s| s.set_signature_theme(Some(sig)));
            } else if let Some(cs) = classic_card_scheme(id) {
                c.act(|s| {
                    s.set_color_scheme(cs);
                    s.set_theme_mode(if b { ThemeMode::Light } else { ThemeMode::Dark });
                });
            }
        });
        let (c, zoom, w) = (ctx.clone(), self.zoom.clone(), window.as_weak());
        store.on_set_zoom(move |z| {
            let z = if z.is_finite() { z.clamp(crate::core::settings::MIN_ZOOM, crate::core::settings::MAX_ZOOM) } else { 1.0 };
            let z = (z * 100.0).round() / 100.0;
            zoom.set(z);
            if let Some(w) = w.upgrade() {
                w.global::<Scale>().set_factor(z);
                w.global::<AppStore>().set_zoom(z);
            }
            c.dirty.set(true);
        });
        let c = ctx.clone();
        store.on_relaunch_elevated(move || {
            c.act(|s| s.relaunch_elevated());
        });
        let c = ctx.clone();
        store.on_nav_prev(move || {
            c.act(|s| s.nav_prev_view());
        });
        let c = ctx.clone();
        store.on_nav_next(move || {
            c.act(|s| s.nav_next_view());
        });
        let c = ctx.clone();
        store.on_start_scan(move || {
            c.act(|s| {
                if !s.is_scanning {
                    s.start_scan();
                }
            });
        });
        let (lang, model) = (ctx.lang.clone(), self.palette.clone());
        store.on_palette_search(move |query| {
            sync_vec(&model, palette::search(lang.get(), query.as_str()));
        });
        let model = self.toasts.clone();
        store.on_dismiss_toast(move |id| {
            if let Some(i) = model.iter().position(|t| t.id == id) {
                model.remove(i);
            }
        });
        let (c, t, w) = (ctx.clone(), self.text.clone(), window.as_weak());
        store.on_set_ui_font(move |idx| {
            if let (Ok(i), Some(win)) = (usize::try_from(idx), w.upgrade()) {
                if i < text_render::UI_FONTS.len() {
                    t.font.set(i);
                    t.apply(&win);
                    c.dirty.set(true);
                }
            }
        });
        let (c, t, w) = (ctx.clone(), self.text.clone(), window.as_weak());
        store.on_set_text_mode(move |id| {
            if let (Some(mode), Some(win)) = (RenderMode::from_id(id.as_str()), w.upgrade()) {
                t.mode.set(mode);
                t.apply(&win);
                c.dirty.set(true);
            }
        });
        let (c, t, w) = (ctx.clone(), self.text.clone(), window.as_weak());
        store.on_set_text_contrast(move |v| {
            if let Some(win) = w.upgrade() {
                t.contrast.set(v.clamp(0, 100) as u8);
                t.apply(&win);
                c.dirty.set(true);
            }
        });
        let (c, rm) = (ctx.clone(), self.reduced_motion.clone());
        let trial = Rc::new(Cell::new(0u32));
        store.on_toggle_reduced_motion(move || {
            rm.set(!rm.get());
            c.dirty.set(true); // next sync re-applies the theme and persists the setting
            // Animations switched on: a crash within the trial switches them off at the next start.
            let Some(dir) = super::motion_guard::data_dir() else { return };
            let n = trial.get().wrapping_add(1);
            trial.set(n);
            if rm.get() {
                super::motion_guard::end_trial(&dir);
            } else {
                super::motion_guard::begin_trial(&dir);
                let trial = trial.clone();
                slint::Timer::single_shot(super::motion_guard::TRIAL, move || {
                    if trial.get() == n {
                        super::motion_guard::end_trial(&dir);
                    }
                });
            }
        });
        let c = ctx.clone();
        store.on_toggle_pawnio(move || {
            c.act(|s| s.set_pawnio_auto(!s.pawnio_auto));
        });
        let c = ctx.clone();
        store.on_toggle_expert(move || {
            c.act(|s| s.show_expert = !s.show_expert);
        });
        let c = ctx.clone();
        store.on_toggle_agent_window(move || {
            c.act(|s| s.agent_window = !s.agent_window);
        });
        let (c, tray) = (ctx.clone(), self.tray.clone());
        store.on_toggle_tray(move || {
            tray.set(!tray.get());
            c.dirty.set(true);
        });
        let c = ctx.clone();
        store.on_clear_changelog(move || {
            c.act(|s| s.clear_changelog());
        });
        let c = ctx.clone();
        store.on_rollback(move |id| match id.parse::<i64>() {
            Ok(entry_id) => {
                c.act(|s| {
                    if !s.is_rolling_back {
                        s.rollback_entry(entry_id);
                    }
                });
            }
            Err(_) => tracing::warn!("rollback: invalid ledger id {id}"),
        });
        let c = ctx.clone();
        store.on_open_bug_report(move || {
            c.act(|s| s.open_bug_report());
        });
        let c = ctx.clone();
        store.on_dismiss_hud(move || {
            c.act(|s| s.dismiss_progress_hud());
        });
        let c = ctx.clone();
        store.on_close_diff(move || {
            c.act(|s| {
                s.show_diff_preview = false;
                s.inspected_tweak = None;
                s.show_batch_report = false;
                // Closing the confirmation of a profile switch is its "no".
                s.cancel_profile_switch();
            });
        });
        let c = ctx.clone();
        store.on_confirm_diff(move || {
            c.act(|s| s.confirm_profile_switch());
        });
        self.bind_first_start(window, ctx);
    }

    fn bind_first_start(&self, window: &MainWindow, ctx: &Ctx) {
        let store = window.global::<FirstStartStore>();
        let c = ctx.clone();
        store.on_set_usage(move |i| {
            if let Some(u) = Usage::ALL.get(i as usize) {
                c.act(|s| s.first_start.usage = *u);
            }
        });
        let c = ctx.clone();
        store.on_set_care(move |i| {
            if let Some(care) = Care::ALL.get(i as usize) {
                c.act(|s| s.first_start.care = *care);
            }
        });
        let c = ctx.clone();
        store.on_set_autostart(move |on| {
            c.act(|s| s.first_start.autostart = on);
        });
        let c = ctx.clone();
        store.on_preview(move || {
            c.act(|s| s.first_start_preview());
        });
        let c = ctx.clone();
        store.on_back(move || {
            c.act(|s| s.first_start_back());
        });
        let c = ctx.clone();
        store.on_skip(move || {
            c.act(|s| s.first_start_skip());
        });
        let c = ctx.clone();
        store.on_apply(move || {
            c.act(|s| s.first_start_apply());
        });
    }

    fn sync_first_start(&self, window: &MainWindow, s: &AppState) {
        let store = window.global::<FirstStartStore>();
        let f = &s.first_start;
        store.set_usage(Usage::ALL.iter().position(|u| *u == f.usage).unwrap_or(0) as i32);
        store.set_care(Care::ALL.iter().position(|c| *c == f.care).unwrap_or(0) as i32);
        store.set_autostart(f.autostart);
        store.set_waiting(f.waiting);
        store.set_busy(s.is_running_automation);
        store.set_count(f.plan.len() as i32);
        let mut rows = Vec::new();
        if f.step == Step::Preview && !f.waiting {
            if f.autostart {
                rows.push(DiffRowData {
                    header: s.tr_x("AutostartSetting", &[]).into(),
                    summary: s.tr_x("AutostartSettingDesc", &[]).into(),
                    tone: "success".into(),
                    ..Default::default()
                });
            }
            rows.extend(super::diff::first_start_rows(s).into_iter().map(diff_row));
        }
        store.set_note(
            if f.waiting {
                s.tr_x("FirstStartReading", &[])
            } else if f.plan.is_empty() {
                s.tr_x("FirstStartNothing", &[])
            } else {
                s.tr_x("FirstStartNote", &[&f.plan.len().to_string()])
            }
            .into(),
        );
        sync_vec(&self.first_rows, rows);
        // Last: the dialog is built when the step changes.
        store.set_step(f.step as i32);
    }

    /// Raise a toast when a finished action changed the status (not on the first sync, not for
    /// re-localization of the same message, not for progress chatter).
    fn push_toast_if_new(&self, s: &AppState) {
        let mut last = self.last_status.borrow_mut();
        let first = last.is_none();
        if last.as_ref() == Some(&s.status_spec) {
            return;
        }
        *last = Some(s.status_spec.clone());
        if first {
            return;
        }
        let Some(tone) = toast_tone(&s.status_spec, &s.status_message) else {
            return;
        };
        let id = self.toast_seq.get().wrapping_add(1);
        self.toast_seq.set(id);
        while self.toasts.row_count() >= MAX_TOASTS {
            self.toasts.remove(0);
        }
        self.toasts.push(ToastItem { id, text: truncate_toast(&s.status_message).into(), tone: tone.into() });
    }

    /// Setting "Keep running in the tray".
    pub fn tray_enabled(&self) -> bool {
        self.tray.get()
    }

    /// Turn "Keep running in the tray" on or off (saved with the next sync).
    pub fn set_tray_enabled(&self, on: bool) {
        self.tray.set(on);
    }

    /// Current persisted-preference snapshot.
    pub fn settings_snapshot(&self, s: &AppState) -> UserSettings {
        UserSettings {
            language: s.language,
            theme_mode: s.theme_mode,
            color_scheme: s.color_scheme,
            signature_theme: s.signature_theme,
            theme_style: s.theme_style,
            ui_zoom: self.zoom.get(),
            telemetry_interval_ms: s.telemetry_interval_ms(),
            sidebar_open: s.sidebar_open,
            reduced_motion: self.reduced_motion.get(),
            tray: self.tray.get(),
            ui_font: text_render::UI_FONTS[self.text.font.get()].family.to_string(),
            text_rendering: self.text.mode.get().id().to_string(),
            text_contrast: self.text.contrast.get(),
            // While the heat guard holds a cooler mode, the user's own mode is the one kept.
            thermal_mode: s.thermal_guard.base().unwrap_or(s.thermal_mode).index() as u8,
            thermal_auto: s.thermal_auto,
            thermal_auto_ceiling: s.thermal_auto_ceiling.index() as u8,
            thermal_reverted_tweaks: s.thermal_reverted_tweaks.clone(),
            freq_calibration: crate::modes::thermal_modes::calibration(),
            pawnio_dismissed: s.pawnio_dismissed,
            motion_safe_default: true,
            pawnio_auto: s.pawnio_auto,
            show_expert: s.show_expert,
            agent_window: s.agent_window,
            guard_ignored: s.guard_ignored.iter().cloned().collect(),
            ram: s.ram_settings.clone(),
            first_start_done: s.first_start.done,
        }
        .sanitized()
    }

    pub fn sync(&self, window: &MainWindow, ctx: &Ctx, s: &AppState) {
        let store = window.global::<AppStore>();
        let lang = s.language;
        i18n::apply_language(window, ctx, lang);
        store.set_tray(self.tray.get());
        store.set_pawnio_auto(s.pawnio_auto);
        store.set_show_expert(s.show_expert);
        store.set_agent_window(s.agent_window);
        store.set_pawnio_busy(s.pawnio_busy);
        store.set_pawnio_admin(s.is_admin_elevated());
        if self.text.chinese.get() != (lang == Language::Chinese) {
            self.text.chinese.set(lang == Language::Chinese);
            self.text.apply(window);
        }

        let key = (s.theme_mode, s.color_scheme, s.theme_style, self.reduced_motion.get(), s.signature_theme);
        if self.applied_theme.get() != Some(key) {
            // A change of look (not the first paint, not only reduced motion) plays the fade.
            let look_changed = self.applied_theme.get().is_some_and(|old| (old.0, old.1, old.2, old.4) != (key.0, key.1, key.2, key.4));
            theme::apply(window, s.palette(), key.3);
            self.applied_theme.set(Some(key));
            if look_changed {
                let fx = window.global::<Fx>();
                fx.set_theme_serial(fx.get_theme_serial().wrapping_add(1));
            }
        }

        store.set_is_elevated(s.is_admin_elevated());
        if let Some(m) = &s.realtime_metrics {
            store.set_metrics_available(true);
            store.set_cpu_usage(m.cpu_usage);
            store.set_ram_usage(m.ram_percentage);
        } else {
            store.set_metrics_available(false);
        }

        let view_name: SharedString = s.active_view.name().into();
        if store.get_active_view() != view_name {
            // Open the staggered-entrance window for the new view's cards and re-seed the aurora.
            let fx = window.global::<Fx>();
            fx.set_entering(true);
            fx.set_stagger(0);
            fx.set_view_serial(fx.get_view_serial().wrapping_add(1));
            store.set_active_view(view_name);
        }
        let page = s.active_view.page();
        store.set_active_page(page.id().into());
        store.set_page_title_key(page.label_key().into());
        let faults = s.fault_report.as_ref().map_or(0, |r| r.total_critical_faults) as i32;
        sync_vec(
            &self.pages,
            Page::ALL
                .iter()
                .map(|p| NavPage {
                    id: p.id().into(),
                    key: p.label_key().into(),
                    badge: if *p == Page::Health { faults } else { 0 },
                })
                .collect(),
        );
        sync_vec(
            &self.page_tabs,
            page.tabs().iter().map(|v| NavTab { view: v.name().into(), key: v.label_key().into() }).collect(),
        );
        store.set_engine_instant(s.engine_mode == EngineMode::Instant);
        store.set_sidebar_open(s.sidebar_open);

        // Selectors
        sync_vec(
            &self.languages,
            Language::ALL
                .iter()
                .zip(LANGUAGE_EN_NAMES)
                .map(|(l, en)| ChoiceItem {
                    label: l.label().into(),
                    detail: en.into(),
                    selected: *l == lang,
                    // "简体中文" needs Noto Sans SC whatever the current UI font is.
                    cjk: *l == Language::Chinese,
                })
                .collect(),
        );
        sync_vec(
            &self.ui_fonts,
            text_render::UI_FONTS
                .iter()
                .enumerate()
                .map(|(i, f)| ChoiceItem {
                    label: f.label.into(),
                    detail: f.family.into(),
                    selected: i == self.text.font.get(),
                    cjk: false,
                })
                .collect(),
        );
        store.set_text_mode(self.text.mode.get().id().into());
        store.set_text_contrast(i32::from(self.text.contrast.get()));
        sync_vec(
            &self.styles,
            THEME_STYLES
                .iter()
                .map(|(st, label)| ChoiceItem {
                    label: (*label).into(),
                    detail: SharedString::new(),
                    selected: *st == s.theme_style,
                    cjk: false,
                })
                .collect(),
        );
        store.set_signature_active(s.signature_theme.is_some());
        let (sig_cards, classic) = theme_cards(s);
        sync_vec(&self.signature_cards, sig_cards);
        sync_vec(&self.classic_cards, classic);

        // Scan / staging
        store.set_is_scanning(s.is_scanning);
        store.set_staged_count(s.selected_tweaks.len() as i32);
        store.set_total_tweaks(s.tweaks.len() as i32);

        // Status: the bar shows while something runs; the text says how much is applied.
        let opt_pct = s.optimization_progress();
        let active_count = s.scan_results.iter().filter(|r| r.current_state == TweakState::AlreadyOptimized).count();
        let total_count = s.scan_results.iter().filter(|r| r.current_state != TweakState::NotApplicable).count();
        let progress_val = if s.is_scanning || s.progress_message.is_some() { s.progress.clamp(0.1, 0.95) } else { 0.0 };
        store.set_progress_value(if progress_val.is_finite() { progress_val } else { 0.0 });
        store.set_progress_tone(
            if s.is_scanning { "warning" } else if opt_pct > 0.65 { "success" } else if opt_pct > 0.35 { "accent" } else { "warning" }.into(),
        );
        store.set_progress_text(match &s.progress_message {
            Some(msg) => msg.as_str().into(),
            None => format!(
                "{}: {:.0}% ({} / {} {})",
                s.tr(TextKey::ProgressBarOptimized),
                opt_pct * 100.0,
                active_count,
                total_count,
                s.tr(TextKey::TweaksGained)
            )
            .into(),
        });

        // Last changes (Home)
        store.set_is_rolling_back(s.is_rolling_back);
        store.set_can_undo(s.can_undo());
        if s.active_view == ActiveView::EasyDashboard {
            sync_vec(
                &self.changelog,
                s.ledger_history
                    .iter()
                    .take(LAST_CHANGES)
                    .map(|e| ChangelogEntry {
                        id: e.id.to_string().into(),
                        timestamp: e.timestamp.format("%m-%d %H:%M:%S").to_string().into(),
                        action: crate::core::status_i18n::localize_ledger_action(lang, &e.action_type).into(),
                        title: s.tweak_title(&e.tweak_id, &e.tweak_id).into(),
                        rolled_back: e.rolled_back,
                        reversible: e.is_reversible(),
                    })
                    .collect(),
            );
        }

        // Status bar
        store.set_status_message(s.status_message.as_str().into());
        self.push_toast_if_new(s);

        // HUD
        let hud = s.is_in_progress();
        store.set_hud_visible(hud);
        if hud {
            let since = match self.hud_since.get() {
                Some(t) => t,
                None => {
                    let t = Instant::now();
                    self.hud_since.set(Some(t));
                    t
                }
            };
            store.set_hud_status(s.in_progress_status().into());
            store.set_hud_elapsed(format_elapsed(since.elapsed().as_secs()).into());
        } else {
            self.hud_since.set(None);
        }

        // Diff modal
        let confirm = s.profiles.pending.is_some();
        let diff_open = confirm
            || s.show_diff_preview
            || s.inspected_tweak.is_some()
            || (s.show_batch_report && s.last_batch_report.is_some());
        store.set_diff_visible(diff_open);
        store.set_diff_confirm(if confirm { s.tr_x("ProfileSwitchYes", &[]) } else { String::new() }.into());
        store.set_diff_cancel(if confirm { s.tr_x("ProfileSwitchNo", &[]) } else { String::new() }.into());
        if diff_open {
            let (title, rows) = super::diff::diff_view(s);
            store.set_diff_title(title.into());
            sync_vec(
                &self.diff_rows,
                rows.into_iter().map(diff_row).collect(),
            );
        }
        self.sync_first_start(window, s);
    }
}

fn diff_row(r: super::diff::DiffRow) -> DiffRowData {
    DiffRowData {
        header: r.header.into(),
        left: r.left.into(),
        right: r.right.into(),
        summary: r.summary.into(),
        tone: r.tone.as_str().into(),
        is_pair: r.is_pair,
        now: r.now.into(),
    }
}

/// "12s" below a minute, otherwise "3m 05s".
pub fn format_elapsed(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s")
    } else {
        format!("{}m {:02}s", secs / 60, secs % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_view_name_resolves() {
        for v in ActiveView::ALL_VIEWS {
            assert_eq!(view_from_name(v.name()), Some(v));
        }
        assert_eq!(view_from_name("does-not-exist"), None);
        assert_eq!(view_from_name("goal_planner"), Some(ActiveView::AutomationCenter));
        assert_eq!(view_from_name("game_overlay"), Some(ActiveView::AdvancedMatrix));
    }

    #[test]
    fn toast_text_is_truncated_on_a_char_boundary() {
        assert_eq!(truncate_toast("short"), "short");
        let exact = "a".repeat(TOAST_MAX_CHARS);
        assert_eq!(truncate_toast(&exact), exact);
        let long = "ü".repeat(TOAST_MAX_CHARS + 40);
        let t = truncate_toast(&long);
        assert_eq!(t.chars().count(), TOAST_MAX_CHARS);
        assert!(t.ends_with('…'));
        let cjk = "日".repeat(500);
        assert_eq!(truncate_toast(&cjk).chars().count(), TOAST_MAX_CHARS);
    }

    #[test]
    fn elapsed_formatting() {
        assert_eq!(format_elapsed(0), "0s");
        assert_eq!(format_elapsed(59), "59s");
        assert_eq!(format_elapsed(65), "1m 05s");
    }

    #[test]
    fn toast_tone_classifies_outcomes_and_skips_progress() {
        use crate::core::status_i18n::StatusMessageSpec as S;
        assert_eq!(toast_tone(&S::ScanningStart, "Scanning"), None);
        assert_eq!(toast_tone(&S::ScanCompleted(3), "Done"), Some("success"));
        assert_eq!(toast_tone(&S::NothingStaged, "Nothing"), Some("warning"));
        assert_eq!(toast_tone(&S::ScanFailed("x".into()), "Scan failed"), Some("danger"));
        assert_eq!(toast_tone(&S::Raw("Applying tweaks...".into()), "Applying tweaks..."), None);
        assert_eq!(toast_tone(&S::Raw("Exported".into()), "Exported"), Some("info"));
        assert_eq!(toast_tone(&S::Raw(String::new()), ""), None);
        assert_eq!(toast_tone(&S::DeselectedAll, "Deselected"), None);
    }
}
