//! WinBlast0 — Entry point, elevation verification, and application launch.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn run_slint() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use slint::ComponentHandle;
    use winblast0::core::settings::UserSettings;
    use winblast0::ui_slint::bridge::{apply_settings, SlintBridge};

    use winblast0::ui_slint::motion_guard;
    use winblast0::ui_slint::renderer::{self, GpuSupport, Renderer};

    tracing::info!("Initializing WinBlast0 Slint 1.19 presentation layer");
    // The renderer is chosen before the first window exists (see `renderer`).
    let version = env!("CARGO_PKG_VERSION");
    let data_dir = {
        use winblast0::backend::SystemBackend;
        winblast0::backend::RealBackend.default_ledger_path().parent().map(std::path::Path::to_path_buf)
    };
    let hidden = std::env::args().any(|a| a == winblast0::core::autostart::STARTUP_ARG);
    // Animations: a start with them that closed, crashed or never drew its window switches
    // reduced motion back on (see `motion_guard`).
    let mut settings = UserSettings::load();
    let mut motion_notice = false;
    if let Some(dir) = &data_dir {
        let (reduced, notice) = motion_guard::decide(settings.reduced_motion, motion_guard::last_trial_failed(dir));
        if notice {
            tracing::warn!("The last start with animations failed; reduced motion is on again");
            settings.reduced_motion = reduced;
            if let Err(e) = settings.save() {
                tracing::warn!("Could not save the settings: {e}");
            }
            motion_notice = true;
        }
        motion_guard::end_trial(dir);
        if !hidden && !settings.reduced_motion {
            motion_guard::begin_trial(dir);
        }
    }
    let last_failed = data_dir.as_deref().is_some_and(|d| renderer::last_start_failed(d, version));
    // A shown start leaves the mark before the graphics driver is first asked anything: a driver
    // that crashes the process there (no panic, no error) then cannot do it on every start.
    let marked_now = match &data_dir {
        Some(dir) if !hidden && !last_failed => {
            renderer::mark_pending(dir, version);
            true
        }
        _ => false,
    };
    let hardware_gpu = winblast0::hardware::gpu::hardware_render_adapter_present();
    let support = if !hardware_gpu {
        GpuSupport::None
    } else if winblast0::hardware::gpu::d3d12_hardware_adapter_present() {
        GpuSupport::Ready
    } else {
        GpuSupport::NoDirect3D12
    };
    let (mut chosen, reason) = renderer::choose(
        support,
        last_failed,
        std::env::var("SLINT_BACKEND").ok().as_deref(),
        std::env::var("WINBLAST_RENDERER").ok().as_deref(),
    );
    if let Some(reason) = reason {
        tracing::info!("Software renderer ({reason:?})");
        if std::env::var_os("SLINT_BACKEND").is_none() {
            if let Err(e) = renderer::select_software() {
                tracing::warn!("Could not select the software renderer: {e}");
                chosen = Renderer::Gpu;
            }
        }
    }
    if chosen == Renderer::Gpu && !hidden {
        GPU_UNPROVEN.store(true, std::sync::atomic::Ordering::SeqCst);
    } else if chosen == Renderer::Software && marked_now {
        // The software renderer has nothing to fall back to.
        if let Some(dir) = &data_dir {
            renderer::clear_pending(dir);
        }
    }
    let window = match winblast0::ui_slint::SlintMainWindow::new() {
        Ok(w) => w,
        Err(e) => {
            tracing::error!("Failed to create the main window: {e}");
            if chosen == Renderer::Gpu {
                if let Some(dir) = &data_dir {
                    renderer::mark_pending(dir, version);
                }
                restart_with_software_renderer();
            }
            std::process::exit(1);
        }
    };

    // 3D depth effects only when a hardware GPU drives the renderer.
    let gpu = chosen == Renderer::Gpu && hardware_gpu;
    tracing::info!("GPU depth effects: {}", if gpu { "on" } else { "off" });
    window.global::<winblast0::ui_slint::Fx>().set_gpu(gpu);

    // A start that is shown (not the hidden start next to the clock) proves the GPU renderer with
    // its first frame; until then the mark stays, and a start that ends early leaves it behind.
    let proving_gpu = chosen == Renderer::Gpu && !hidden;
    let mut proving = None;
    if !hidden {
        let dir_done = data_dir.clone();
        let mut done = false;
        let watched = window.window().set_rendering_notifier(move |state, _| {
            if !done && matches!(state, slint::RenderingState::AfterRendering) {
                done = true;
                FIRST_FRAME.store(true, std::sync::atomic::Ordering::SeqCst);
                if proving_gpu {
                    GPU_UNPROVEN.store(false, std::sync::atomic::Ordering::SeqCst);
                    if let Some(dir) = &dir_done {
                        renderer::clear_pending(dir);
                    }
                }
                tracing::info!("First frame drawn");
            }
        });
        match (watched, &data_dir) {
            (Ok(()), Some(dir)) if proving_gpu => {
                renderer::mark_pending(dir, version);
                proving = Some(dir.clone());
            }
            (Ok(()), _) => {}
            (Err(e), dir) => {
                tracing::warn!("First frame cannot be watched: {e:?}");
                // Without the notifier a frame cannot be proven: the event loop running is
                // taken as the proof instead.
                FIRST_FRAME.store(true, std::sync::atomic::Ordering::SeqCst);
                if proving_gpu {
                    if let Some(dir) = dir {
                        renderer::clear_pending(dir);
                    }
                    GPU_UNPROVEN.store(false, std::sync::atomic::Ordering::SeqCst);
                }
            }
        }
    }

    let mut state = winblast0::app::AppState::new();
    apply_settings(&mut state, &settings);
    state.setup_slint();
    if motion_notice {
        let text = state.tr_x("MotionRestored", &[]);
        state.set_status(text);
    }
    // The trial with animations passes once the window has drawn and WinBlast0 has run for
    // `TRIAL`. A window that never drew keeps the mark.
    if let (Some(dir), false, false) = (&data_dir, hidden, settings.reduced_motion) {
        let dir = dir.clone();
        slint::Timer::single_shot(motion_guard::TRIAL, move || {
            if FIRST_FRAME.load(std::sync::atomic::Ordering::SeqCst) {
                motion_guard::end_trial(&dir);
            } else {
                tracing::warn!("No frame drawn within {:?}; reduced motion will be on at the next start", motion_guard::TRIAL);
            }
        });
    }

    let (w, h) = detect_screen_workarea();
    window.window().set_size(slint::LogicalSize::new(w.min(1600.0), h.min(1000.0)));
    window.window().set_maximized(true);

    let state = Rc::new(RefCell::new(state));
    let bridge = SlintBridge::new(window.clone_strong(), state, settings);
    #[cfg(windows)]
    {
        let attach = slint::Timer::default();
        attach.start(slint::TimerMode::SingleShot, std::time::Duration::from_millis(300), || {
            winblast0::core::window_icon::attach_window_icon();
        });
        let result = bridge.run();
        drop(attach);
        // Ended by the user before the window drew (for example closed from the tray): that
        // says nothing against the GPU renderer.
        if let (Ok(()), Some(dir)) = (&result, &proving) {
            renderer::clear_pending(dir);
        }
        // Closed normally after the window drew: the user ended the trial, not a crash.
        if let (Ok(()), Some(dir), true) = (&result, &data_dir, FIRST_FRAME.load(std::sync::atomic::Ordering::SeqCst)) {
            motion_guard::end_trial(dir);
        }
        if let Err(e) = result {
            tracing::error!("Slint event loop failed: {e}");
            if GPU_UNPROVEN.load(std::sync::atomic::Ordering::SeqCst) {
                restart_with_software_renderer();
            }
            // Not 0: Task Scheduler shows this as the last result of the start-up task.
            std::process::exit(1);
        }
    }
    #[cfg(not(windows))]
    if let Err(e) = bridge.run() {
        tracing::error!("Slint event loop failed: {e}");
    }
}

/// True while the GPU renderer has not drawn a frame yet: a failure then is the renderer's.
static GPU_UNPROVEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The window has drawn its first frame.
static FIRST_FRAME: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The GPU renderer failed before the window drew: start WinBlast0 once more with the software
/// renderer, so the user sees a window instead of a program that closes. Never twice in a row:
/// a start that was already told which renderer to use does not restart.
fn restart_with_software_renderer() {
    if std::env::var_os("WINBLAST_RENDERER").is_some() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    tracing::warn!("GPU renderer failed before the first frame; starting again with the software renderer");
    let mut args: Vec<String> = std::env::args().skip(1).filter(|a| a != winblast0::core::background::RESTARTED_ARG).collect();
    // The new process waits until this one has let go of the single-instance lock.
    args.push(winblast0::core::background::RESTARTED_ARG.to_string());
    // Our own exe, by its full path.
    if let Err(e) = winblast0::core::process::SilentCommand::new(exe).args(args).env("WINBLAST_RENDERER", "software").spawn() {
        tracing::error!("Could not start again: {e}");
    }
}

/// Make the console of the terminal that started the program the place for its output. The release
/// build has the Windows subsystem (no console of its own), so a command line run would print
/// nothing. A start from a shell that redirects the output keeps its own handles.
#[cfg(windows)]
fn attach_parent_console() {
    use windows::core::w;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::Console::{
        AttachConsole, GetStdHandle, SetStdHandle, ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE,
    };
    // No parent console (started from Explorer) or one already attached (debug build): nothing to do.
    if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_err() {
        return;
    }
    for which in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        let usable = matches!(unsafe { GetStdHandle(which) }, Ok(h) if !h.is_invalid() && !h.0.is_null());
        if usable {
            continue;
        }
        // The handle stays open as the process's output until it ends, so it has no guard.
        let console = unsafe {
            CreateFileW(
                w!("CONOUT$"),
                (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        };
        if let Ok(handle) = console {
            let _ = unsafe { SetStdHandle(which, handle) };
        }
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}

/// `winblast0 cli ...`: run the command, print to the console, return the exit code. No window and
/// no single-instance check: the command line may run while the window is open.
fn run_cli(args: &[String]) -> i32 {
    use std::io::Write;
    use winblast0::backend::{RealBackend, SystemBackend};
    attach_parent_console();
    winblast0::core::logging::init();
    let language = winblast0::core::settings::UserSettings::load().language;
    let ledger_path = RealBackend.default_ledger_path();
    let (mut out, mut err) = (std::io::stdout().lock(), std::io::stderr().lock());
    let code = winblast0::cli::run(args, &RealBackend, &ledger_path, language, &mut out, &mut err);
    let _ = out.flush();
    let _ = err.flush();
    code
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if winblast0::cli::is_cli_invocation(&args) {
        std::process::exit(run_cli(&args[1..]));
    }
    // `winblast0 agent`: the elevated helper of a window without administrator rights (2.0). No
    // window and no single-instance mutex; its pipe allows one agent per session.
    if winblast0::agent::is_agent_invocation(&args) {
        winblast0::core::logging::init();
        std::process::exit(winblast0::agent::run());
    }
    winblast0::core::logging::init();
    // A crash of the window thread before the first frame: start again with the software renderer.
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        before(info);
        if std::thread::current().name() == Some("main") && GPU_UNPROVEN.swap(false, std::sync::atomic::Ordering::SeqCst) {
            restart_with_software_renderer();
        }
    }));

    tracing::info!("WinBlast0 v{} starting up", env!("CARGO_PKG_VERSION"));

    // D6: one instance at a time. Two windows would mutate the same settings and ledger and
    // could undo each other's changes. The mutex is held until the process exits.
    #[cfg(windows)]
    let _single_instance = match acquire_single_instance_or_wait() {
        Some(handle) => handle,
        None => {
            // Uninstall (`winblast0.exe uninstall`) while WinBlast0 runs: that one must close first.
            if winblast0::ui_slint::uninstall::requested() {
                winblast0::ui_slint::uninstall::already_running();
                std::process::exit(1);
            }
            if !winblast0::core::background::show_first_instance() {
                show_already_running();
            }
            return;
        }
    };

    // Verify Administrator elevation
    if !winblast0::core::elevation::is_elevated() {
        tracing::warn!("Process is not elevated. Running in inspection mode.");
    } else {
        tracing::info!("Running with Administrator privileges");
    }

    // Uninstall: a few dialogs, no main window (see `ui_slint::uninstall`).
    if winblast0::ui_slint::uninstall::requested() {
        std::process::exit(winblast0::ui_slint::uninstall::run());
    }

    run_slint();
}

/// A WinBlast0 that was started to replace the running one waits for it to end.
#[cfg(windows)]
fn acquire_single_instance_or_wait() -> Option<windows::Win32::Foundation::HANDLE> {
    let replaces = std::env::args().any(|a| a == winblast0::core::background::RESTARTED_ARG);
    for _ in 0..if replaces { 100 } else { 0 } {
        if let Some(h) = acquire_single_instance() {
            return Some(h);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    acquire_single_instance()
}

/// Named mutex shared by every WinBlast0 process in this logon session (and across sessions when
/// allowed). `None` when another instance already holds it.
#[cfg(windows)]
fn acquire_single_instance() -> Option<windows::Win32::Foundation::HANDLE> {
    use windows::core::w;
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    for name in [w!("Global\\WinBlast0.SingleInstance"), w!("Local\\WinBlast0.SingleInstance")] {
        match unsafe { CreateMutexW(None, true, name) } {
            Ok(handle) => {
                if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
                    // Keeping it open would keep the name alive after the other one ends.
                    let _ = unsafe { CloseHandle(handle) };
                    return None;
                }
                return Some(handle);
            }
            // Held by a WinBlast0 of another (administrator) account.
            Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => return None,
            Err(_) => {}
        }
    }
    // Could not create either mutex (unusual): do not block startup.
    Some(windows::Win32::Foundation::HANDLE::default())
}

#[cfg(windows)]
fn show_already_running() {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};
    unsafe {
        MessageBoxW(
            None,
            w!("WinBlast Optimizer is already running. Switch to the open window (check the taskbar and the icons next to the clock)."),
            w!("WinBlast Optimizer"),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

/// Automatically detect the primary display resolution and return the full desktop work area
/// (full width and height minus taskbar, avoiding exclusive gaming fullscreen).
#[cfg(windows)]
fn detect_screen_workarea() -> (f32, f32) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SystemParametersInfoW, SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

    let mut rect = RECT::default();
    let success = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };

    if success.is_ok() {
        let width = (rect.right - rect.left) as f32;
        let height = (rect.bottom - rect.top) as f32;
        if width >= 640.0 && height >= 480.0 {
            return (width, height);
        }
    }

    let cx = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let cy = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    if cx > 0 && cy > 0 {
        return (cx as f32, (cy as f32 - 48.0).max(480.0));
    }

    (1150.0, 780.0)
}

#[cfg(not(windows))]
fn detect_screen_workarea() -> (f32, f32) {
    (1150.0, 780.0)
}
