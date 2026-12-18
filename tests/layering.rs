//! Module layering for the planned crate split (2.0 M1).
//!
//! Layers from the bottom: `core` (future `winblast-model` and shared infrastructure), then
//! `hardware` (sensors, probes and low-level hardware setters, future `winblast-hardware`), then
//! the engine and everything else. A layer's non-test code may not use a module above it. Tests
//! inside a layer may, because they move with the code that needs them.

use std::path::{Path, PathBuf};

/// Modules above `hardware`: the engine, the modes and the window.
const ABOVE_HARDWARE: &[&str] = &["agent", "app", "backend", "backup", "cli", "executor", "graph", "modes", "scanner", "tools", "ui_slint"];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The code before the file's `#[cfg(test)]` test module.
fn non_test_code(text: &str) -> &str {
    let mut from = 0;
    while let Some(at) = text[from..].find("#[cfg(test)]") {
        let at = from + at;
        let rest = text[at + "#[cfg(test)]".len()..].trim_start();
        if rest.starts_with("mod ") {
            return &text[..at];
        }
        from = at + 1;
    }
    text
}

/// Every `crate::<name>` path in `code` whose module is in `upper` (or is an `app_*` module), with its
/// line number.
fn upward_paths(code: &str, upper: &[&str]) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (n, line) in code.lines().enumerate() {
        let line = line.split("//").next().unwrap_or("");
        let mut rest = line;
        while let Some(at) = rest.find("crate::") {
            let after = &rest[at + "crate::".len()..];
            let name: String = after.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            if upper.contains(&name.as_str()) || name.starts_with("app_") {
                found.push((n + 1, format!("crate::{name}")));
            }
            rest = after;
        }
    }
    found
}

/// Layering breaks in the non-test code of `<dir>` (relative to the repository).
fn breaks_in(layer: &str, upper: &[&str]) -> Vec<String> {
    breaks_in_min(layer, upper, 10)
}

fn breaks_in_min(layer: &str, upper: &[&str], min_files: usize) -> Vec<String> {
    let dir = if layer == "core" { "crates/winblast-core/src".to_string() } else { format!("src/{layer}") };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    assert!(files.len() > min_files, "{layer} files not found under {}", root.display());
    let mut breaks = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        for (line, path) in upward_paths(non_test_code(&text), upper) {
            breaks.push(format!("{}:{line} uses {path}", file.display()));
        }
    }
    breaks
}

/// Since 2.0 core is its own crate (`crates/winblast-core`), so the compiler already refuses an
/// upward use; this text check stays as a second guard and the crate must not depend on the program.
#[test]
fn core_is_a_separate_crate_without_the_program() {
    let manifest = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/winblast-core/Cargo.toml")).unwrap();
    assert!(!manifest.contains("winblast0"), "the core crate must not depend on the program");
    let lib = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs")).unwrap();
    assert!(lib.contains("pub use winblast_core as core;"), "lib.rs keeps the old `core` paths");
}

#[test]
fn core_does_not_use_the_modules_above_it() {
    let mut upper = ABOVE_HARDWARE.to_vec();
    upper.push("hardware");
    let breaks = breaks_in("core", &upper);
    assert!(breaks.is_empty(), "core must not use upper layers:\n{}", breaks.join("\n"));
}

#[test]
fn hardware_does_not_use_the_engine_or_the_window() {
    let breaks = breaks_in("hardware", ABOVE_HARDWARE);
    assert!(breaks.is_empty(), "hardware must not use upper layers:\n{}", breaks.join("\n"));
}

/// The agent (2.0) is engine layer: it runs elevated without a window and must not pull in the
/// window's code.
#[test]
fn agent_does_not_use_the_window() {
    let breaks = breaks_in_min("agent", &["app", "ui_slint"], 3);
    assert!(breaks.is_empty(), "the agent must not use the window:\n{}", breaks.join("\n"));
}

#[test]
fn the_check_sees_upward_paths_and_skips_tests_and_comments() {
    let code = "use crate::core::error::Result;\nuse crate::hardware::gpu::GpuVendor;\n// crate::tools::x\nfn f() { crate::app_dns::go(); }\n#[cfg(test)]\nmod tests { use crate::scanner::X; }\n";
    let found = upward_paths(non_test_code(code), &["hardware", "scanner", "tools"]);
    assert_eq!(found, vec![(2, "crate::hardware".to_string()), (4, "crate::app_dns".to_string())]);
}
