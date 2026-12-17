//! Where WinBlast0's private memory goes: the real window on the sandbox backend, every page
//! opened once, then minimized to the tray. At each step it prints the committed private memory
//! of this process, split into heap, other private memory, mapped files and loaded modules, and
//! the largest private allocations. Nothing on this PC changes.
//!
//! Needs a desktop, so it only runs when asked:
//! `cargo test --release --test mem_profile -- --profile`
//! With `WINBLAST_RENDERER=software` it uses Slint's software renderer, to compare without the
//! graphics driver.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    if !std::env::args().any(|a| a == "--profile") {
        println!("mem_profile: skipped (run with `-- --profile` on a desktop)");
        return;
    }
    std::env::set_var("WGPU_VALIDATION", "0");
    std::env::set_var("WGPU_DEBUG", "0");
    desktop::run();
}

#[cfg(windows)]
mod desktop {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use slint::ComponentHandle;
    use windows::Win32::System::Memory::{
        GetProcessHeaps, HeapSummary, VirtualQuery, HEAP_SUMMARY, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_IMAGE,
        MEM_MAPPED, MEM_PRIVATE,
    };
    use winblast0::app::{ActiveView, AppState};
    use winblast0::core::backend::SandboxEnv;
    use winblast0::core::risk::load_embedded_rules;
    use winblast0::ui_slint::bridge::SlintBridge;
    use winblast0::ui_slint::MainWindow;

    const MB: f64 = 1024.0 * 1024.0;

    /// Committed bytes of this process by kind, from a walk over its address space.
    fn snapshot(label: &str) {
        let (mut private, mut mapped, mut image) = (0usize, 0usize, 0usize);
        // Committed private bytes per allocation (an allocation can span several regions).
        let mut allocs: Vec<(usize, usize)> = Vec::new();
        let mut addr = 0usize;
        loop {
            let mut mbi = MEMORY_BASIC_INFORMATION::default();
            let n = unsafe {
                VirtualQuery(Some(addr as *const _), &mut mbi, std::mem::size_of::<MEMORY_BASIC_INFORMATION>())
            };
            if n == 0 {
                break;
            }
            if mbi.State == MEM_COMMIT {
                match mbi.Type {
                    MEM_PRIVATE => {
                        private += mbi.RegionSize;
                        let base = mbi.AllocationBase as usize;
                        match allocs.last_mut() {
                            Some((b, s)) if *b == base => *s += mbi.RegionSize,
                            _ => allocs.push((base, mbi.RegionSize)),
                        }
                    }
                    MEM_MAPPED => mapped += mbi.RegionSize,
                    MEM_IMAGE => image += mbi.RegionSize,
                    _ => {}
                }
            }
            let next = (mbi.BaseAddress as usize).checked_add(mbi.RegionSize);
            match next {
                Some(a) if a > addr => addr = a,
                _ => break,
            }
        }
        // Heaps: committed bytes per heap (the Rust allocator uses the process heap).
        let mut heaps = vec![Default::default(); 256];
        let count = unsafe { GetProcessHeaps(&mut heaps) } as usize;
        let mut heap_committed = 0usize;
        let mut heap_list = Vec::new();
        for h in heaps.iter().take(count.min(heaps.len())) {
            let mut s = HEAP_SUMMARY { cb: std::mem::size_of::<HEAP_SUMMARY>() as u32, ..Default::default() };
            if unsafe { HeapSummary(*h, 0, &mut s) }.as_bool() {
                heap_committed += s.cbCommitted;
                heap_list.push((s.cbCommitted, s.cbAllocated));
            }
        }
        heap_list.sort_by_key(|h| std::cmp::Reverse(h.0));
        allocs.sort_by_key(|a| std::cmp::Reverse(a.1));
        println!(
            "== {label}\n   private {:.0} MB (heaps {:.0} MB in {count} heaps, other private {:.0} MB), mapped {:.0} MB, modules {:.0} MB",
            private as f64 / MB,
            heap_committed as f64 / MB,
            private.saturating_sub(heap_committed) as f64 / MB,
            mapped as f64 / MB,
            image as f64 / MB,
        );
        let top: Vec<String> = heap_list.iter().take(4).map(|(c, a)| format!("{:.0}/{:.0}", *a as f64 / MB, *c as f64 / MB)).collect();
        println!("   largest heaps (allocated/committed MB): {}", top.join(", "));
        let big: Vec<String> = allocs.iter().take(12).map(|(_, s)| format!("{:.1}", *s as f64 / MB)).collect();
        let small = allocs.iter().filter(|(_, s)| *s < 1 << 20).map(|(_, s)| s).sum::<usize>();
        println!(
            "   private allocations: {} in total, largest (MB): {}; under 1 MB together {:.0} MB",
            allocs.len(),
            big.join(" "),
            small as f64 / MB
        );
    }

    pub fn run() {
        let software = std::env::var("WINBLAST_RENDERER").is_ok_and(|v| v.contains("software"));
        if software {
            winblast0::ui_slint::renderer::select_software().expect("software renderer");
        }
        println!("renderer: {}", if software { "software" } else { "GPU (default)" });
        snapshot("start, no window yet");
        let sbx = SandboxEnv::new();
        sbx.seed_all_tweaks(&load_embedded_rules());
        let sbx = Arc::new(sbx);
        let mut state = AppState::new_with_backend(sbx);
        state.setup_slint();
        let window = MainWindow::new().expect("window");
        snapshot("window created, not shown");
        let state = Rc::new(RefCell::new(state));
        let bridge = SlintBridge::new_ephemeral(window, state.clone());

        // Steps on a 200 ms timer: (seconds to stay, what to do first, label printed after).
        let step = Rc::new(Cell::new(0usize));
        let since = Rc::new(Cell::new(Instant::now()));
        let views = ActiveView::ALL_VIEWS;
        let b = bridge.clone();
        let timer = slint::Timer::default();
        timer.start(slint::TimerMode::Repeated, Duration::from_millis(200), move || {
            let i = step.get();
            let wait = |secs: u64| since.get().elapsed() >= Duration::from_secs(secs);
            let next = |label: &str| {
                snapshot(label);
                step.set(i + 1);
                since.set(Instant::now());
            };
            match i {
                0 => {
                    let _ = b.window().show();
                    step.set(1);
                    since.set(Instant::now());
                }
                1 if wait(8) => next("window shown, dashboard, 8 s"),
                n if (2..2 + views.len()).contains(&n) => {
                    if since.get().elapsed() < Duration::from_millis(1500) && n != 2 {
                        return;
                    }
                    state.borrow_mut().navigate(views[n - 2]);
                    since.set(Instant::now());
                    step.set(n + 1);
                    if n + 1 == 2 + views.len() {
                        since.set(Instant::now());
                    }
                }
                n if n == 2 + views.len() && wait(5) => next("every page opened once, 5 s after the last"),
                n if n == 3 + views.len() => {
                    b.window().window().set_minimized(true);
                    step.set(n + 1);
                    since.set(Instant::now());
                }
                n if n == 4 + views.len() && wait(10) => next("minimized to the tray, 10 s"),
                n if n == 5 + views.len() && wait(30) => next("in the tray, 40 s"),
                n if n == 6 + views.len() => {
                    let _ = slint::quit_event_loop();
                }
                _ => {}
            }
        });
        bridge.run().expect("event loop");
        snapshot("event loop ended");
    }
}
