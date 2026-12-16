//! Which Slint renderer draws the window.
//!
//! The default GPU renderer (FemtoVG on wgpu) needs a working Direct3D 12 driver. A PC with only
//! Microsoft's own display driver (a fresh Windows 10 without the GPU driver, a VM, Remote
//! Desktop) or with an old GPU that has no Direct3D 12 driver (for example Intel HD 2000-4000)
//! gets the software renderer before the first window exists. A start whose window never drew its
//! first frame leaves a mark, and the next start uses the software renderer too, so a driver that
//! fails in another way cannot keep WinBlast0 from opening. The mark names the version that left
//! it, so an update tries the GPU renderer again.

use std::path::{Path, PathBuf};

/// Name of the mark a start leaves until its window has drawn the first frame.
const PENDING_MARK: &str = "renderer-pending";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renderer {
    /// Slint's own choice: FemtoVG on the GPU.
    Gpu,
    /// Slint's software renderer, drawn by the CPU.
    Software,
}

/// Why the software renderer was chosen, for the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// `WINBLAST_RENDERER=software` or `SLINT_BACKEND` names a software renderer.
    Asked,
    /// Only Microsoft's display driver, no hardware adapter.
    NoHardwareGpu,
    /// A hardware adapter, but none with a Direct3D 12 driver (feature level 11_0).
    NoDirect3D12,
    /// The last start never drew its first frame.
    LastStartFailed,
}

/// What the graphics hardware offers the GPU renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuSupport {
    /// No hardware adapter (Microsoft Basic Display, Hyper-V, Remote Desktop).
    None,
    /// A hardware adapter without a Direct3D 12 driver.
    NoDirect3D12,
    /// A hardware adapter that runs Direct3D 12.
    Ready,
}

/// The renderer for this start. `slint_backend` is `SLINT_BACKEND` and `winblast_renderer` is
/// `WINBLAST_RENDERER`; an explicit choice always wins.
pub fn choose(
    gpu: GpuSupport,
    last_start_failed: bool,
    slint_backend: Option<&str>,
    winblast_renderer: Option<&str>,
) -> (Renderer, Option<Reason>) {
    let software_name = |s: &str| {
        let s = s.trim().to_ascii_lowercase();
        s.contains("software") || s == "sw" || s.ends_with("-sw")
    };
    match winblast_renderer.map(|s| s.trim().to_ascii_lowercase()) {
        Some(s) if s == "gpu" => return (Renderer::Gpu, None),
        Some(s) if software_name(&s) => return (Renderer::Software, Some(Reason::Asked)),
        _ => {}
    }
    if let Some(b) = slint_backend.filter(|b| !b.trim().is_empty()) {
        // Slint reads SLINT_BACKEND itself; only say what it will do.
        return if software_name(b) { (Renderer::Software, Some(Reason::Asked)) } else { (Renderer::Gpu, None) };
    }
    match gpu {
        GpuSupport::None => return (Renderer::Software, Some(Reason::NoHardwareGpu)),
        GpuSupport::NoDirect3D12 => return (Renderer::Software, Some(Reason::NoDirect3D12)),
        GpuSupport::Ready => {}
    }
    if last_start_failed {
        (Renderer::Software, Some(Reason::LastStartFailed))
    } else {
        (Renderer::Gpu, None)
    }
}

/// The mark of a start that has not drawn its first frame yet, in WinBlast0's data folder.
pub fn pending_mark(data_dir: &Path) -> PathBuf {
    data_dir.join(PENDING_MARK)
}

/// Did the last start of `version` with the GPU renderer end before its window drew a frame?
pub fn last_start_failed(data_dir: &Path, version: &str) -> bool {
    std::fs::read_to_string(pending_mark(data_dir)).is_ok_and(|v| v.trim() == version)
}

/// Leave the mark before the window is created (only for the GPU renderer: the software
/// renderer has nothing to fall back to).
pub fn mark_pending(data_dir: &Path, version: &str) {
    if let Err(e) = std::fs::write(pending_mark(data_dir), version) {
        tracing::warn!("Could not write the renderer mark: {e}");
    }
}

/// The window drew its first frame: the GPU renderer works on this PC.
pub fn clear_pending(data_dir: &Path) {
    let _ = std::fs::remove_file(pending_mark(data_dir));
}

/// Make Slint use the software renderer. Must run before the first window is created.
pub fn select_software() -> Result<(), String> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .select()
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gpu_renderer_needs_a_hardware_gpu_that_drew_last_time() {
        assert_eq!(choose(GpuSupport::Ready, false, None, None), (Renderer::Gpu, None));
        assert_eq!(choose(GpuSupport::None, false, None, None), (Renderer::Software, Some(Reason::NoHardwareGpu)));
        assert_eq!(choose(GpuSupport::Ready, true, None, None), (Renderer::Software, Some(Reason::LastStartFailed)));
        assert_eq!(choose(GpuSupport::None, true, None, None).0, Renderer::Software);
        assert_eq!(
            choose(GpuSupport::NoDirect3D12, false, None, None),
            (Renderer::Software, Some(Reason::NoDirect3D12))
        );
        assert_eq!(choose(GpuSupport::NoDirect3D12, false, None, Some("gpu")).0, Renderer::Gpu);
    }

    #[test]
    fn an_explicit_choice_wins() {
        assert_eq!(choose(GpuSupport::Ready, false, None, Some("software")), (Renderer::Software, Some(Reason::Asked)));
        assert_eq!(choose(GpuSupport::None, true, None, Some("GPU")), (Renderer::Gpu, None));
        assert_eq!(choose(GpuSupport::Ready, false, Some("winit-software"), None), (Renderer::Software, Some(Reason::Asked)));
        assert_eq!(choose(GpuSupport::Ready, false, Some("winit-sw"), None).0, Renderer::Software);
        // Slint is asked for its GPU renderer: it gets it, even without a hardware adapter.
        assert_eq!(choose(GpuSupport::None, false, Some("winit-femtovg-wgpu"), None), (Renderer::Gpu, None));
        // Empty or unknown values change nothing.
        assert_eq!(choose(GpuSupport::None, false, Some(" "), Some("fast")).0, Renderer::Software);
        assert_eq!(choose(GpuSupport::Ready, false, Some(""), Some("")), (Renderer::Gpu, None));
    }

    #[test]
    fn the_mark_lasts_until_the_first_frame() {
        let dir = std::env::temp_dir().join(format!("wb0-renderer-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!last_start_failed(&dir, "1.9.3"));
        mark_pending(&dir, "1.9.3");
        assert!(last_start_failed(&dir, "1.9.3"), "a start that ends now counts as failed");
        assert!(!last_start_failed(&dir, "1.9.4"), "an update tries the GPU again");
        clear_pending(&dir);
        assert!(!last_start_failed(&dir, "1.9.3"));
        clear_pending(&dir); // nothing to remove: no error
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
