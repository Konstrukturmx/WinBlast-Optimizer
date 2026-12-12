//! Support & About binder (repository links; the style studio reuses AppStore.theme-styles).

use slint::ComponentHandle;

use super::super::ctx::Ctx;
use super::super::{AboutStore, MainWindow};
use super::diagnostics::open_external;

pub const REPO_NAME: &str = "Konstrukturmx / WinBlast-Optimizer";
pub const REPO_URL: &str = "https://github.com/Konstrukturmx/WinBlast-Optimizer";

pub struct AboutView;

impl AboutView {
    pub fn new(window: &MainWindow) -> Self {
        let a = window.global::<AboutStore>();
        a.set_repo_name(REPO_NAME.into());
        a.set_repo_url(REPO_URL.into());
        Self
    }

    pub fn bind(&self, window: &MainWindow, ctx: &Ctx) {
        let store = window.global::<AboutStore>();
        store.on_open_github(|| open_external(REPO_URL));
        let (c, weak) = (ctx.clone(), window.as_weak());
        store.on_export_diagnostics(move || {
            let (Some(w), Ok(s)) = (weak.upgrade(), c.state.try_borrow()) else { return };
            let result = crate::core::logging::export(&s.diagnostic_facts());
            let store = w.global::<AboutStore>();
            store.set_diag_failed(result.is_err());
            store.set_diag_result(
                match result {
                    Ok(path) => s.tr_x("DiagSaved", &[&path.display().to_string()]),
                    Err(e) => s.tr_x("DiagFailed", &[&e]),
                }
                .into(),
            );
        });
    }
}
