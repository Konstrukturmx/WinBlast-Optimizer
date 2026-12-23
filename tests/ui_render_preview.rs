//! Offline visual check of the Slint UI (no system access): renders `MainWindow` with Slint's
//! software renderer into PPM images. Manual only:
//!   WINBLAST_PREVIEW_DIR=<dir> cargo test --test ui_render_preview -- --ignored --nocapture
//! Store values set here are render fixtures for layout review, never shown by the product.

use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, ModelRc, PhysicalSize, Rgb8Pixel, VecModel};

use winblast0::core::i18n::Language;
use winblast0::core::theme::{ColorScheme, SignatureTheme, ThemeMode, ThemePalette, UiThemeStyle};
use winblast0::ui_slint::{palette, theme, AppStore, DashboardStore, DiskStore, MainWindow, ToastItem, Tr};

struct Headless {
    window: Rc<MinimalSoftwareWindow>,
    start: Instant,
}

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
    fn duration_since_start(&self) -> Duration {
        self.start.elapsed()
    }
}

const W: u32 = 1280;
const H: u32 = 800;

fn settle_and_save(win: &MinimalSoftwareWindow, dir: &std::path::Path, name: &str, ms: u64) {
    let size = win.size();
    let (w, h) = (size.width, size.height);
    let mut buf = vec![Rgb8Pixel::default(); (w * h) as usize];
    // Draw every frame like a real event loop (conditional elements are created on draw).
    let frames = ms / 16;
    for _ in 0..frames.max(2) {
        slint::platform::update_timers_and_animations();
        win.draw_if_needed(|r| {
            r.render(&mut buf, w as usize);
        });
        std::thread::sleep(Duration::from_millis(16));
    }
    slint::platform::update_timers_and_animations();
    win.request_redraw();
    win.draw_if_needed(|r| {
        r.render(&mut buf, w as usize);
    });
    let mut f = std::fs::File::create(dir.join(format!("{name}.ppm"))).expect("create ppm");
    write!(f, "P6\n{w} {h}\n255\n").expect("header");
    let bytes: Vec<u8> = buf.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    f.write_all(&bytes).expect("pixels");
}

#[test]
#[ignore = "manual visual check; writes images to WINBLAST_PREVIEW_DIR"]
fn render_preview_frames() {
    let Some(dir) = std::env::var_os("WINBLAST_PREVIEW_DIR").map(std::path::PathBuf::from) else {
        eprintln!("WINBLAST_PREVIEW_DIR not set; nothing rendered");
        return;
    };
    std::fs::create_dir_all(&dir).expect("preview dir");

    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    window.set_size(PhysicalSize::new(W, H));
    slint::platform::set_platform(Box::new(Headless { window: window.clone(), start: Instant::now() }))
        .expect("platform");

    let ui = MainWindow::new().expect("MainWindow");
    ui.global::<Tr>().on_lookup(|key, _| winblast0::ui_slint::i18n::lookup(Language::English, key.as_str()));
    theme::apply(&ui, &ThemePalette::new(ThemeMode::Dark, ColorScheme::default(), UiThemeStyle::default()), false);
    let app = ui.global::<AppStore>();
    app.set_app_version(env!("CARGO_PKG_VERSION").into());
    app.set_metrics_available(true);
    app.set_cpu_usage(37.0);
    app.set_ram_usage(58.0);
    let dash = ui.global::<DashboardStore>();
    dash.set_health_score(72);
    dash.set_health_tone("warning".into());
    dash.set_metrics_available(true);
    dash.set_cpu_title("CPU".into());
    dash.set_cpu_text("37% • 8 cores".into());
    dash.set_ram_title("RAM".into());
    dash.set_ram_text("58% • 9.3 / 16 GB".into());
    ui.show().expect("show");

    settle_and_save(&window, &dir, "01-dashboard", 1500);

    app.set_toasts(ModelRc::new(VecModel::from(vec![
        ToastItem { id: 1, text: "Scan completed: 41 tweaks evaluated".into(), tone: "success".into() },
        ToastItem { id: 2, text: "Restore point could not be created".into(), tone: "danger".into() },
    ])));
    settle_and_save(&window, &dir, "02-toasts", 600);

    app.set_palette_items(ModelRc::new(VecModel::from(palette::search(Language::English, ""))));
    app.set_palette_open(true);
    settle_and_save(&window, &dir, "03-palette", 800);
    app.set_palette_open(false);
    settle_and_save(&window, &dir, "03a-closed", 100);
    theme::apply(&ui, &ThemePalette::new(ThemeMode::Dark, ColorScheme::default(), UiThemeStyle::default()), true);
    app.set_palette_open(true);
    settle_and_save(&window, &dir, "03b-palette-rm", 300);
    app.set_palette_open(false);
    theme::apply(&ui, &ThemePalette::new(ThemeMode::Dark, ColorScheme::default(), UiThemeStyle::default()), false);
    settle_and_save(&window, &dir, "03c-closed", 100);
    app.set_palette_open(true);
    settle_and_save(&window, &dir, "03e-open", 500);
    app.set_palette_open(false);
    app.set_toasts(ModelRc::new(VecModel::from(Vec::<ToastItem>::new())));

    ui.global::<DiskStore>().set_scanning(true);
    app.set_active_view("disk_health".into());
    settle_and_save(&window, &dir, "04-disk-shimmer", 900);

    app.set_active_view("support_about".into());
    settle_and_save(&window, &dir, "05-about", 900);

    theme::apply(&ui, &ThemePalette::new(ThemeMode::Light, ColorScheme::default(), UiThemeStyle::default()), false);
    app.set_active_view("dashboard".into());
    settle_and_save(&window, &dir, "06-dashboard-light", 1500);

    window.set_size(PhysicalSize::new(560, 760));
    settle_and_save(&window, &dir, "07-compact-light", 1200);

    // 1.7.0 palettes: every scheme in dark and light (Glassy style), dashboard view.
    window.set_size(PhysicalSize::new(W, H));
    for scheme in ColorScheme::ALL {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            theme::apply(&ui, &ThemePalette::new(mode, scheme, UiThemeStyle::default()), false);
            settle_and_save(&window, &dir, &format!("10-{scheme:?}-{mode:?}"), 700);
        }
    }

    // In-progress HUD with its Close button, then a hovered card with the GPU depth layer.
    theme::apply(&ui, &ThemePalette::new(ThemeMode::Dark, ColorScheme::default(), UiThemeStyle::default()), false);
    app.set_hud_status("Probing SMBIOS motherboard tables & UEFI firmware...".into());
    app.set_hud_elapsed("12s".into());
    app.set_hud_visible(true);
    settle_and_save(&window, &dir, "11-hud", 900);
    // Glyph probe: which symbols the UI font + system fallback can actually draw.
    if let Ok(probe) = std::env::var("WINBLAST_GLYPH_PROBE") {
        app.set_hud_status(probe.into());
        settle_and_save(&window, &dir, "11b-glyph-probe", 300);
    }
    app.set_hud_visible(false);
    ui.global::<winblast0::ui_slint::Fx>().set_gpu(true);
    window.dispatch_event(slint::platform::WindowEvent::PointerMoved { position: slint::LogicalPosition::new(560.0, 260.0) });
    settle_and_save(&window, &dir, "12-depth-hover", 700);
    for (w, h) in [(800, 760), (1024, 768)] {
        window.set_size(PhysicalSize::new(w, h));
        settle_and_save(&window, &dir, &format!("13-topbar-{w}"), 700);
    }
}


/// Every view with sandbox data (the full catalog, scanned; no system access), at a wide and a
/// narrow window. `WINBLAST_PREVIEW_VIEWS=dashboard,matrix` renders only those views and
/// `WINBLAST_PREVIEW_LANG=2` another language.
/// `WINBLAST_PREVIEW_DIR=<dir> cargo test --test ui_render_preview render_all_views -- --ignored`
#[test]
#[ignore = "manual visual check; writes images to WINBLAST_PREVIEW_DIR"]
fn render_all_views() {
    use winblast0::app::{ActiveView, AppState};
    use winblast0::backend::SandboxEnv;
    use winblast0::ui_slint::bridge::SlintBridge;
    let Some(dir) = std::env::var_os("WINBLAST_PREVIEW_DIR").map(std::path::PathBuf::from) else {
        eprintln!("WINBLAST_PREVIEW_DIR not set; nothing rendered");
        return;
    };
    std::fs::create_dir_all(&dir).expect("preview dir");
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    window.set_size(PhysicalSize::new(W, H));
    slint::platform::set_platform(Box::new(Headless { window: window.clone(), start: Instant::now() }))
        .expect("platform");
    let sbx = std::sync::Arc::new(SandboxEnv::new());
    sbx.seed_all_tweaks(&winblast0::core::risk::load_embedded_rules());
    let ui = MainWindow::new().expect("MainWindow");
    let state = Rc::new(std::cell::RefCell::new(AppState::new_with_backend(sbx)));
    state.borrow_mut().start_scan();
    let bridge = SlintBridge::new_ephemeral(ui.clone_strong(), state.clone());
    ui.show().expect("show");
    let idle = || {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(5) {
            state.borrow_mut().drain_worker_events();
            if state.borrow().busy_mask() == 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        state.borrow_mut().dismiss_progress_hud();
        bridge.sync();
    };
    idle();
    let app = ui.global::<AppStore>();
    if let Some(lang) = std::env::var("WINBLAST_PREVIEW_LANG").ok().and_then(|l| l.parse().ok()) {
        app.invoke_set_language(lang);
    }
    let only = std::env::var("WINBLAST_PREVIEW_VIEWS").unwrap_or_default();
    for width in [W, 560] {
        window.set_size(PhysicalSize::new(width, H));
        for (i, view) in ActiveView::ALL_VIEWS.into_iter().enumerate() {
            if !only.is_empty() && !only.split(',').any(|v| v == view.name()) {
                continue;
            }
            app.invoke_navigate(view.name().into());
            idle();
            settle_and_save(&window, &dir, &format!("v{width}-{i:02}-{}", view.name()), 400);
        }
    }
    window.set_size(PhysicalSize::new(W, H));
    app.set_palette_open(true);
    settle_and_save(&window, &dir, "search", 600);
    app.set_palette_open(false);
    state.borrow_mut().set_first_start_done(false);
    bridge.sync();
    settle_and_save(&window, &dir, "start-1", 400);
    state.borrow_mut().first_start_preview();
    std::thread::sleep(Duration::from_millis(500));
    idle();
    settle_and_save(&window, &dir, "start-2", 400);
}

/// Every tab of the Windows settings page with sandbox data, in two languages and three widths.
/// `WINBLAST_PREVIEW_DIR=<dir> cargo test --test ui_render_preview render_wintune -- --ignored`
#[test]
#[ignore = "manual visual check; writes images to WINBLAST_PREVIEW_DIR"]
fn render_wintune_page() {
    use winblast0::app::{ActiveView, AppState};
    use winblast0::backend::{SandboxEnv, SystemBackend};
    use winblast0::ui_slint::{bridge::SlintBridge, WinTuneStore};
    let Some(dir) = std::env::var_os("WINBLAST_PREVIEW_DIR").map(std::path::PathBuf::from) else {
        eprintln!("WINBLAST_PREVIEW_DIR not set; nothing rendered");
        return;
    };
    std::fs::create_dir_all(&dir).expect("preview dir");
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    window.set_size(PhysicalSize::new(W, H));
    slint::platform::set_platform(Box::new(Headless { window: window.clone(), start: Instant::now() }))
        .expect("platform");
    let sbx = std::sync::Arc::new(SandboxEnv::new());
    for d in winblast0::core::wintune_catalog::catalog() {
        if let Some(p) = &d.power {
            sbx.write_power_setting_index(None, &p.subgroup, &p.setting, Some(600), Some(123), false).unwrap();
        }
    }
    let ui = MainWindow::new().expect("MainWindow");
    let state = Rc::new(std::cell::RefCell::new(AppState::new_with_backend(sbx)));
    let bridge = SlintBridge::new_ephemeral(ui.clone_strong(), state.clone());
    ui.show().expect("show");
    let idle = || {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(10) {
            state.borrow_mut().drain_worker_events();
            let s = state.borrow();
            if s.wintune.loaded && !s.wintune.scanning && s.wintune.busy.is_none() {
                break;
            }
            drop(s);
            std::thread::sleep(Duration::from_millis(10));
        }
        state.borrow_mut().dismiss_progress_hud();
        bridge.sync();
    };
    let app = ui.global::<AppStore>();
    let st = ui.global::<WinTuneStore>();
    app.invoke_navigate(ActiveView::WinTune.name().into());
    idle();
    // WINBLAST_PREVIEW_ALL: every language at every width, otherwise a quick selection.
    let shots: Vec<(i32, u32)> = if std::env::var_os("WINBLAST_PREVIEW_ALL").is_some() {
        (0..8).flat_map(|l| [1280, 800, 560].map(|w| (l, w))).collect()
    } else {
        vec![(0, 1280), (2, 1280), (6, 1280), (7, 1280), (0, 800), (2, 560)]
    };
    for (lang, width) in shots {
        window.set_size(PhysicalSize::new(width, H));
        app.invoke_set_language(lang);
        for tab in 0..6 {
            st.invoke_set_tab(tab);
            bridge.sync();
            settle_and_save(&window, &dir, &format!("w{width}-l{lang}-tab{tab}"), 500);
        }
    }
    window.set_size(PhysicalSize::new(W, H));
    app.invoke_set_language(0);
    st.invoke_set_tab(1);
    st.invoke_toggle_expanded("power_wifi_saving".into());
    st.invoke_enter_number("power_usb_hub_timeout".into(), false, "x".into());
    bridge.sync();
    settle_and_save(&window, &dir, "x-expanded-error", 500);
    st.invoke_enter_number("power_usb_hub_timeout".into(), false, "80".into());
    bridge.sync();
    settle_and_save(&window, &dir, "x-confirm", 500);
}


/// 1.9.0 looks: dashboard and the Settings theme gallery in every signature look and in each
/// classic scheme. `WINBLAST_PREVIEW_DIR=<dir> cargo test --test ui_render_preview render_themes -- --ignored`
#[test]
#[ignore = "manual visual check; writes images to WINBLAST_PREVIEW_DIR"]
fn render_themes() {
    use winblast0::ui_slint::{shell::theme_cards_for, Fx};
    let Some(dir) = std::env::var_os("WINBLAST_PREVIEW_DIR").map(std::path::PathBuf::from) else {
        eprintln!("WINBLAST_PREVIEW_DIR not set; nothing rendered");
        return;
    };
    std::fs::create_dir_all(&dir).expect("preview dir");
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    window.set_size(PhysicalSize::new(W, H));
    slint::platform::set_platform(Box::new(Headless { window: window.clone(), start: Instant::now() }))
        .expect("platform");
    let ui = MainWindow::new().expect("MainWindow");
    ui.global::<Tr>().on_lookup(|key, _| winblast0::ui_slint::i18n::lookup(Language::English, key.as_str()));
    let app = ui.global::<AppStore>();
    app.set_app_version(env!("CARGO_PKG_VERSION").into());
    app.set_metrics_available(true);
    app.set_cpu_usage(37.0);
    app.set_ram_usage(58.0);
    let dash = ui.global::<DashboardStore>();
    dash.set_health_score(72);
    dash.set_health_tone("warning".into());
    dash.set_metrics_available(true);
    dash.set_cpu_title("CPU".into());
    dash.set_cpu_text("37% • 8 cores".into());
    dash.set_ram_title("RAM".into());
    dash.set_ram_text("58% • 9.3 / 16 GB".into());
    ui.global::<Fx>().set_gpu(std::env::var_os("WINBLAST_PREVIEW_GPU").is_some());
    ui.show().expect("show");

    let mut looks: Vec<(String, Option<SignatureTheme>, ThemeMode, ColorScheme)> = SignatureTheme::ALL
        .into_iter()
        .map(|s| (format!("{s:?}"), Some(s), ThemeMode::Dark, ColorScheme::default()))
        .collect();
    for scheme in ColorScheme::ALL {
        looks.push((format!("{scheme:?}-Dark"), None, ThemeMode::Dark, scheme));
    }
    looks.push(("CrimsonSunset-Light".into(), None, ThemeMode::Light, ColorScheme::CrimsonSunset));
    for (i, (name, sig, mode, scheme)) in looks.into_iter().enumerate() {
        let style = UiThemeStyle::default();
        theme::apply(&ui, &ThemePalette::build(sig, mode, scheme, style), false);
        let (a, b) = theme_cards_for(sig, mode, scheme, style);
        app.set_signature_active(sig.is_some());
        app.set_signature_cards(ModelRc::new(VecModel::from(a)));
        app.set_classic_cards(ModelRc::new(VecModel::from(b)));
        app.set_active_view("dashboard".into());
        settle_and_save(&window, &dir, &format!("t{i:02}-{name}-dashboard"), 900);
        app.set_active_view("settings".into());
        settle_and_save(&window, &dir, &format!("t{i:02}-{name}-settings"), 700);
    }
}
