//! Read-only: time of a full scan of the real system, for comparing versions.
#[test]
#[ignore = "measurement"]
fn perf_scan_real_system() {
    use winblast0::core::backend::{RealBackend, SystemBackend};
    let b = RealBackend;
    let os = b.detect_os().unwrap();
    let tweaks = winblast0::core::risk::load_embedded_rules();
    let mut t = Vec::new();
    for _ in 0..9 {
        let s = std::time::Instant::now();
        let r = winblast0::scanner::scan_all_tweaks_parallel_with(&b, &tweaks, os.build_number, &os.edition);
        t.push(s.elapsed().as_millis());
        assert_eq!(r.len(), tweaks.len());
    }
    println!("scan ms: {t:?}");
    t.sort();
    println!("median {}", t[4]);
}

/// Time to read every Windows setting (new in 1.8.0; runs on a worker when the page opens).
#[test]
#[ignore = "measurement"]
fn perf_read_all_settings() {
    use winblast0::core::backend::{RealBackend, SystemBackend};
    use winblast0::core::wintune_catalog::catalog;
    use winblast0::scanner::wintune_scanner::scan_settings;
    let b = RealBackend;
    let mut t = Vec::new();
    for _ in 0..9 {
        let s = std::time::Instant::now();
        assert_eq!(scan_settings(catalog(), &b).len(), catalog().len());
        let svc: Vec<&str> = catalog().iter().flat_map(|d| d.services()).collect();
        let _ = b.service_dependents(&svc);
        t.push(s.elapsed().as_millis());
    }
    t.sort();
    println!("{} settings, median {} ms", catalog().len(), t[4]);
}
