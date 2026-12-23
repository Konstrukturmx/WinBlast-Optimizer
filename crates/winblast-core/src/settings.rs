//! Persistent user interface preferences (language, theme, zoom, telemetry cadence).
//!
//! Stored as JSON at `%LOCALAPPDATA%\WinBlast0\settings.json` (override with the
//! `WINBLAST_SETTINGS_PATH` environment variable, used by tests). Writes are atomic
//! (temp file + rename) so a crash mid-write can never leave a truncated file, and every
//! field is validated on load so a hand-edited or corrupt file falls back to safe defaults.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::i18n::Language;
use crate::theme::{ColorScheme, SignatureTheme, ThemeMode, UiThemeStyle};

/// Minimum / maximum UI zoom factor accepted by the Slint `Scale` global.
pub const MIN_ZOOM: f32 = 0.75;
pub const MAX_ZOOM: f32 = 2.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserSettings {
    pub language: Language,
    pub theme_mode: ThemeMode,
    pub color_scheme: ColorScheme,
    pub theme_style: UiThemeStyle,
    /// Signature look (Aurora, Neon Grid, ...); `None` uses the classic scheme, style and mode.
    pub signature_theme: Option<SignatureTheme>,
    pub ui_zoom: f32,
    pub telemetry_interval_ms: u64,
    pub sidebar_open: bool,
    pub reduced_motion: bool,
    /// Closing or minimizing the window hides it in the notification area.
    pub tray: bool,
    /// UI font family (see `core::text_render::UI_FONTS`).
    pub ui_font: String,
    /// Text render mode id: sharp, crisp, smooth or classic.
    pub text_rendering: String,
    /// Text contrast 0-100.
    pub text_contrast: u8,
    /// Thermal & fan mode index (see `ThermalMode::from_index`): 0 Silent, 1 Cool, 2 Default (your
    /// own Windows settings), 3 Performance, 4 Max, 5 Balanced.
    pub thermal_mode: u8,
    /// Automatic thermal mode switching.
    pub thermal_auto: bool,
    /// Hottest mode the automatic switching may pick.
    pub thermal_auto_ceiling: u8,
    /// Catalog tweaks a cooling mode switched off; switched back on when leaving it.
    pub thermal_reverted_tweaks: Vec<String>,
    /// Boost caps measured by Calibrate on this PC (used while the processor still matches).
    pub freq_calibration: Option<crate::model::FreqCalibration>,
    /// "Not now" on the PawnIO card.
    pub pawnio_dismissed: bool,
    /// Set once reduced motion has been switched on by 1.9.4's safe default. A settings file
    /// without it comes from an older version and gets reduced motion switched on once.
    pub motion_safe_default: bool,
    /// Setting "PawnIO driver": install it by itself when missing (off removes it).
    pub pawnio_auto: bool,
    /// Setting "Expert tweaks": show tweaks that weaken a Windows protection in the tweak list
    /// (off by default; applied ones are always shown so they can be undone).
    pub show_expert: bool,
    /// Setting "Run the window without administrator rights (test)" (2.0, off by default): when
    /// the window has no administrator rights, changes go through the elevated agent.
    pub agent_window: bool,
    /// Settings Guard: tweaks the user chose to leave as Windows reset them.
    pub guard_ignored: Vec<String>,
    /// RAM cleaner: ticked areas, excluded programs, automatic mode.
    pub ram: crate::ram::RamSettings,
    /// The questions of the first start were answered or skipped (2.0). A settings file without
    /// this value comes from an older version: that user has started WinBlast before.
    #[serde(default = "seen")]
    pub first_start_done: bool,
}

fn seen() -> bool {
    true
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            theme_mode: ThemeMode::default(),
            color_scheme: ColorScheme::default(),
            theme_style: UiThemeStyle::default(),
            signature_theme: None,
            ui_zoom: 1.0,
            telemetry_interval_ms: 1000,
            sidebar_open: true,
            reduced_motion: true,
            tray: false,
            ui_font: crate::text_render::DEFAULT_UI_FONT.to_string(),
            text_rendering: crate::text_render::DEFAULT_TEXT_RENDERING.to_string(),
            text_contrast: crate::text_render::DEFAULT_TEXT_CONTRAST,
            thermal_mode: 2,
            thermal_auto: false,
            thermal_auto_ceiling: 3,
            thermal_reverted_tweaks: Vec::new(),
            freq_calibration: None,
            pawnio_dismissed: false,
            motion_safe_default: true,
            pawnio_auto: true,
            show_expert: false,
            agent_window: false,
            guard_ignored: Vec::new(),
            ram: crate::ram::RamSettings::default(),
            first_start_done: false,
        }
    }
}

impl UserSettings {
    /// Clamp every numeric field into its supported range (NaN/inf fall back to defaults).
    pub fn sanitized(mut self) -> Self {
        self.ui_font = crate::text_render::resolve_font(&self.ui_font).to_string();
        self.text_rendering = crate::text_render::resolve_mode(&self.text_rendering).id().to_string();
        self.text_contrast = self.text_contrast.min(100);
        self.thermal_mode = self.thermal_mode.min(5);
        self.thermal_auto_ceiling = self.thermal_auto_ceiling.min(5);
        self.thermal_reverted_tweaks.sort();
        self.thermal_reverted_tweaks.dedup();
        self.ui_zoom = if self.ui_zoom.is_finite() {
            self.ui_zoom.clamp(MIN_ZOOM, MAX_ZOOM)
        } else {
            1.0
        };
        self.telemetry_interval_ms = self.telemetry_interval_ms.clamp(250, 10_000);
        self.ram = self.ram.sanitized();
        self
    }

    /// Resolve the settings file location.
    pub fn path() -> Option<PathBuf> {
        if let Some(p) = std::env::var_os("WINBLAST_SETTINGS_PATH") {
            return Some(PathBuf::from(p));
        }
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|d| d.join("WinBlast0").join("settings.json"))
    }

    /// Load from disk; any error (missing, unreadable, malformed) yields defaults.
    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read(p).ok())
            .map(|bytes| Self::from_json_bytes(&bytes))
            .unwrap_or_default()
    }

    /// Parse JSON bytes leniently: unknown fields are ignored, missing fields default, and a
    /// field that cannot be read (wrong type, a value from a newer version) falls back to its
    /// default alone, so the other settings, the cooling mode's switched-off tweaks among them,
    /// are kept.
    ///
    /// A file written before 1.9.4 (no `motion_safe_default`) gets reduced motion switched on
    /// once: animations crashed WinBlast0 on some older PCs. The user can switch it off again.
    pub fn from_json_bytes(bytes: &[u8]) -> Self {
        let migrated = serde_json::from_slice::<serde_json::Value>(bytes)
            .ok()
            .and_then(|v| v.get("motion_safe_default").and_then(serde_json::Value::as_bool))
            .unwrap_or(false);
        let mut s = Self::parse_lenient(bytes);
        if !migrated {
            s.reduced_motion = true;
        }
        s.motion_safe_default = true;
        s
    }

    fn parse_lenient(bytes: &[u8]) -> Self {
        if let Ok(s) = serde_json::from_slice::<UserSettings>(bytes) {
            return s.sanitized();
        }
        let Ok(serde_json::Value::Object(input)) = serde_json::from_slice::<serde_json::Value>(bytes) else {
            return Self::default();
        };
        let Ok(serde_json::Value::Object(mut merged)) = serde_json::to_value(Self::default()) else {
            return Self::default();
        };
        merged.insert("first_start_done".into(), true.into());
        for (key, value) in input {
            if !merged.contains_key(&key) {
                continue;
            }
            let mut candidate = merged.clone();
            candidate.insert(key.clone(), value.clone());
            if serde_json::from_value::<UserSettings>(serde_json::Value::Object(candidate)).is_ok() {
                merged.insert(key, value);
            } else {
                tracing::warn!("settings: ignoring unreadable value of {key}");
            }
        }
        serde_json::from_value::<UserSettings>(serde_json::Value::Object(merged))
            .map(UserSettings::sanitized)
            .unwrap_or_default()
    }

    /// Persist atomically. Returns the path written.
    pub fn save(&self) -> std::io::Result<PathBuf> {
        let path = Self::path().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "LOCALAPPDATA is not set")
        })?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_vec_pretty(&self.clone().sanitized())
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        // A temp name per process and thread: two saves never write into the same temp file, and
        // the data is on disk before the rename replaces the old file.
        let tmp = path.with_extension(format!("json.{}.{:?}.tmp", std::process::id(), std::thread::current().id()).replace(['(', ')'], ""));
        {
            use std::io::Write;
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&json)?;
            f.sync_all()?;
        }
        if let Err(e) = std::fs::rename(&tmp, &path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_unreadable_field_keeps_the_others() {
        let s = UserSettings::from_json_bytes(
            br#"{"color_scheme":"SchemeFromTheFuture","ui_zoom":"big","tray":true,
                "thermal_mode":0,"thermal_reverted_tweaks":["a","b"]}"#,
        );
        assert_eq!(s.thermal_reverted_tweaks, vec!["a".to_string(), "b".to_string()]);
        assert!(s.tray);
        assert_eq!(s.thermal_mode, 0);
        assert_eq!(s.color_scheme, ColorScheme::default());
        assert_eq!(s.ui_zoom, 1.0);
    }

    /// Only a PC without a settings file gets the questions of the first start.
    #[test]
    fn an_existing_settings_file_counts_as_started_before() {
        assert!(!UserSettings::default().first_start_done);
        assert!(UserSettings::from_json_bytes(b"{}").first_start_done);
        // Also when another value of the old file cannot be read.
        assert!(UserSettings::from_json_bytes(br#"{"ui_zoom":"big","tray":true}"#).first_start_done);
        // Closed before an answer: the questions come again.
        let open = serde_json::to_vec(&UserSettings::default()).unwrap();
        assert!(!UserSettings::from_json_bytes(&open).first_start_done);
    }

    #[test]
    fn reduced_motion_is_on_by_default_and_switched_on_once_for_old_files() {
        assert!(UserSettings::default().reduced_motion);
        // A file from 1.9.3 or older: switched on once.
        let old = UserSettings::from_json_bytes(br#"{"reduced_motion":false,"tray":true}"#);
        assert!(old.reduced_motion);
        assert!(old.tray);
        assert!(old.motion_safe_default);
        // Also when another field of the old file cannot be read.
        assert!(UserSettings::from_json_bytes(br#"{"reduced_motion":false,"ui_zoom":"big"}"#).reduced_motion);
        // The user's own choice after the switch is kept.
        let mine = UserSettings { reduced_motion: false, ..Default::default() };
        let back = UserSettings::from_json_bytes(&serde_json::to_vec(&mine).unwrap());
        assert!(!back.reduced_motion);
    }

    #[test]
    fn corrupt_json_falls_back_to_defaults() {
        assert_eq!(UserSettings::from_json_bytes(b"{not json"), UserSettings::default());
        assert_eq!(UserSettings::from_json_bytes(&[0xff, 0xfe, 0x00]), UserSettings::default());
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let s = UserSettings::from_json_bytes(br#"{"ui_zoom": 9.5, "telemetry_interval_ms": 5}"#);
        assert_eq!(s.ui_zoom, MAX_ZOOM);
        assert_eq!(s.telemetry_interval_ms, 250);
        let s = UserSettings { ui_zoom: f32::NAN, ..Default::default() }.sanitized();
        assert_eq!(s.ui_zoom, 1.0);
    }

    #[test]
    fn partial_json_keeps_other_defaults() {
        let s = UserSettings::from_json_bytes(br#"{"language": "German", "unknown_future_field": 1}"#);
        assert_eq!(s.language, Language::German);
        assert_eq!(s.ui_zoom, 1.0);
    }

    #[test]
    fn roundtrip_via_env_override() {
        let dir = std::env::temp_dir().join(format!("wb0-settings-{}", std::process::id()));
        let path = dir.join("settings.json");
        // SAFETY: test-local env var; this is the only test touching WINBLAST_SETTINGS_PATH.
        unsafe { std::env::set_var("WINBLAST_SETTINGS_PATH", &path) };
        let s = UserSettings {
            language: Language::Japanese,
            ui_zoom: 1.25,
            color_scheme: ColorScheme::EmeraldMint,
            ..Default::default()
        };
        s.save().expect("save settings");
        assert_eq!(UserSettings::load(), s);
        unsafe { std::env::remove_var("WINBLAST_SETTINGS_PATH") };
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn signature_theme_is_kept_and_old_files_stay_classic() {
        let s = UserSettings { signature_theme: Some(SignatureTheme::NeonGrid), ..Default::default() };
        let json = serde_json::to_vec(&s).expect("serialize");
        assert_eq!(UserSettings::from_json_bytes(&json).signature_theme, Some(SignatureTheme::NeonGrid));
        // A 1.8.x file has no such field: the classic look it had stays.
        let old = UserSettings::from_json_bytes(br#"{"color_scheme":"EmeraldMint","theme_mode":"Light"}"#);
        assert_eq!(old.signature_theme, None);
        assert_eq!(old.color_scheme, ColorScheme::EmeraldMint);
        // A look from a newer version is ignored alone.
        let newer = UserSettings::from_json_bytes(br#"{"signature_theme":"FutureLook","color_scheme":"CrimsonSunset"}"#);
        assert_eq!(newer.signature_theme, None);
        assert_eq!(newer.color_scheme, ColorScheme::CrimsonSunset);
    }
}
