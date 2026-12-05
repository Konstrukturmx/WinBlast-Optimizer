//! Dynamic theming system for WinBlast0 (framework-agnostic palette model consumed by the Slint bridge).
//!
//! Provides Light & Dark modes x 5 layout styles paired with 4 OKLCH-designed color schemes
//! (every combination is unit-tested against WCAG 2.1 AA):
//! - Cyber Indigo (Default)
//! - Midnight Stealth
//! - Emerald Mint
//! - Crimson Sunset

use serde::{Deserialize, Serialize};

/// Colour in **linear** sRGB with straight alpha (same convention the v1.6.1 palette was authored in).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    /// Same colour with a different alpha.
    pub fn alpha(self, a: f32) -> Color {
        Color { a, ..self }
    }

    /// Encode to gamma-corrected 8-bit sRGB (r, g, b, a) for display toolkits such as Slint.
    pub fn to_srgb8(self) -> [u8; 4] {
        fn enc(c: f32) -> u8 {
            let c = if c.is_finite() { c.clamp(0.0, 1.0) } else { 0.0 };
            let s = if c <= 0.003_130_8 {
                c * 12.92
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            };
            (s * 255.0).round().clamp(0.0, 255.0) as u8
        }
        let a = if self.a.is_finite() { self.a.clamp(0.0, 1.0) } else { 1.0 };
        [enc(self.r), enc(self.g), enc(self.b), (a * 255.0).round() as u8]
    }
}

/// Spring motion description (perceptual duration in seconds + bounce in (-1, 1)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub duration: f32,
    pub bounce: f32,
}

impl Spring {
    pub const fn new(duration: f32, bounce: f32) -> Spring {
        assert!(duration > 0.0 && duration < 1e4, "spring duration must be positive seconds");
        assert!(bounce > -1.0 && bounce < 1.0, "spring bounce must be in (-1, 1)");
        Spring { duration, bounce }
    }
    /// Effectively instant.
    pub const NONE: Spring = Spring::new(1e-6, 0.0);
    pub const SMOOTH: Spring = Spring::new(0.5, 0.0);
    pub const SNAPPY: Spring = Spring::new(0.5, 0.15);
    pub const BOUNCY: Spring = Spring::new(0.5, 0.3);

    /// Duration in whole milliseconds (0 for NONE).
    pub fn duration_ms(self) -> u32 {
        (self.duration * 1000.0).round() as u32
    }
}

pub const fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color { r, g, b, a: 1.0 }
}

pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color { r, g, b, a }
}

/// Complete UI theme layout and design system (geometry, elevation, animations, surface materials).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum UiThemeStyle {
    #[default]
    Glassy,
    Minimalistic,
    Classic,
    Compact,
    Materialistic,
}

impl UiThemeStyle {
    pub const ALL: [UiThemeStyle; 5] = [
        UiThemeStyle::Glassy,
        UiThemeStyle::Minimalistic,
        UiThemeStyle::Classic,
        UiThemeStyle::Compact,
        UiThemeStyle::Materialistic,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            UiThemeStyle::Glassy => "💎 Glassy (Mica / Acrylic)",
            UiThemeStyle::Minimalistic => "📐 Minimalistic (Flat Swiss)",
            UiThemeStyle::Classic => "🖥️ Classic (Win2000 Retro)",
            UiThemeStyle::Compact => "⚡ Compact (High Density)",
            UiThemeStyle::Materialistic => "🎨 Materialistic (MD3 Expressive)",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            UiThemeStyle::Glassy => "Glassy",
            UiThemeStyle::Minimalistic => "Minimal",
            UiThemeStyle::Classic => "Classic",
            UiThemeStyle::Compact => "Compact",
            UiThemeStyle::Materialistic => "Material",
        }
    }

    /// Corner radius for standard card containers.
    pub const fn card_radius(self) -> f32 {
        match self {
            UiThemeStyle::Minimalistic => 0.0,
            UiThemeStyle::Classic => 2.0,
            UiThemeStyle::Compact => 4.0,
            UiThemeStyle::Glassy => 12.0,
            UiThemeStyle::Materialistic => 18.0,
        }
    }

    /// Corner radius for interactive buttons.
    pub const fn btn_radius(self) -> f32 {
        match self {
            UiThemeStyle::Minimalistic => 2.0,
            UiThemeStyle::Classic => 2.0,
            UiThemeStyle::Compact => 4.0,
            UiThemeStyle::Glassy => 8.0,
            UiThemeStyle::Materialistic => 24.0,
        }
    }

    /// Corner radius for input text boxes.
    pub const fn input_radius(self) -> f32 {
        match self {
            UiThemeStyle::Minimalistic => 1.0,
            UiThemeStyle::Classic => 2.0,
            UiThemeStyle::Compact => 4.0,
            UiThemeStyle::Glassy => 8.0,
            UiThemeStyle::Materialistic => 12.0,
        }
    }

    /// Corner radius for status tags and pill badges.
    pub const fn badge_radius(self) -> f32 {
        match self {
            UiThemeStyle::Minimalistic => 2.0,
            UiThemeStyle::Classic => 2.0,
            UiThemeStyle::Compact => 3.0,
            UiThemeStyle::Glassy => 8.0,
            UiThemeStyle::Materialistic => 16.0,
        }
    }

    /// Outer border stroke width for cards.
    pub const fn border_width(self) -> f32 {
        match self {
            UiThemeStyle::Minimalistic => 1.0,
            UiThemeStyle::Classic => 2.0,
            UiThemeStyle::Compact => 1.0,
            UiThemeStyle::Glassy => 1.2,
            UiThemeStyle::Materialistic => 1.0,
        }
    }

    /// Internal content padding for cards.
    pub const fn card_padding(self) -> f32 {
        match self {
            UiThemeStyle::Compact => 8.0,
            UiThemeStyle::Classic => 10.0,
            UiThemeStyle::Minimalistic => 12.0,
            UiThemeStyle::Glassy => 14.0,
            UiThemeStyle::Materialistic => 18.0,
        }
    }

    /// Preferred sidebar width.
    pub const fn sidebar_width(self) -> f32 {
        match self {
            UiThemeStyle::Compact => 195.0,
            UiThemeStyle::Classic => 210.0,
            UiThemeStyle::Minimalistic => 215.0,
            UiThemeStyle::Glassy => 235.0,
            UiThemeStyle::Materialistic => 245.0,
        }
    }

    /// Motion spring for interactive transitions and element animations.
    pub const fn motion(self) -> Spring {
        match self {
            UiThemeStyle::Minimalistic => Spring::NONE,
            UiThemeStyle::Classic => Spring::new(0.15, 0.0),
            UiThemeStyle::Compact => Spring::SNAPPY,
            UiThemeStyle::Glassy => Spring::BOUNCY,
            UiThemeStyle::Materialistic => Spring::SMOOTH,
        }
    }

    /// Smooth transition spring easing constant.
    pub const fn easing_spring(self) -> Spring {
        self.motion()
    }

    /// Easing duration in milliseconds for style transitions.
    pub const fn easing_duration_ms(self) -> u32 {
        match self {
            UiThemeStyle::Minimalistic => 0,
            UiThemeStyle::Classic => 100,
            UiThemeStyle::Compact => 140,
            UiThemeStyle::Glassy => 240,
            UiThemeStyle::Materialistic => 300,
        }
    }

    /// Standard CSS transition timing curve identifier.
    pub const fn easing_curve(self) -> &'static str {
        match self {
            UiThemeStyle::Minimalistic => "linear",
            UiThemeStyle::Classic => "ease-in-out",
            UiThemeStyle::Compact => "cubic-bezier(0.2, 0.0, 0.0, 1.0)",
            UiThemeStyle::Glassy => "cubic-bezier(0.34, 1.56, 0.64, 1.0)",
            UiThemeStyle::Materialistic => "cubic-bezier(0.4, 0.0, 0.2, 1.0)",
        }
    }
}

/// Global transition easing spring constants.
pub const EASING_GLASSY: Spring = Spring::BOUNCY;
pub const EASING_MINIMALISTIC: Spring = Spring::NONE;
pub const EASING_CLASSIC: Spring = Spring::new(0.15, 0.0);
pub const EASING_COMPACT: Spring = Spring::SNAPPY;
pub const EASING_MATERIALISTIC: Spring = Spring::SMOOTH;

/// Mode determining baseline dark vs light tone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

impl ThemeMode {
    pub const fn label(self) -> &'static str {
        match self {
            ThemeMode::Dark => "🌙 Dark",
            ThemeMode::Light => "☀️ Light",
        }
    }
}

/// Color scheme defining accent chromaticity and branding tones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ColorScheme {
    #[default]
    CyberIndigo,
    MidnightStealth,
    /// `ArcticAurora` (removed in 1.7.0) loads as its nearest replacement.
    #[serde(alias = "ArcticAurora")]
    EmeraldMint,
    /// `SolarAmber` (removed in 1.7.0) loads as its nearest replacement.
    #[serde(alias = "SolarAmber")]
    CrimsonSunset,
}

impl ColorScheme {
    pub const ALL: [ColorScheme; 4] = [
        ColorScheme::CyberIndigo,
        ColorScheme::MidnightStealth,
        ColorScheme::EmeraldMint,
        ColorScheme::CrimsonSunset,
    ];

    /// Colour-theory recipe: indigo (split-complementary magenta data hue), graphite (near-mono
    /// steel), emerald-teal (analogous cyan) and raspberry rose (analogous sunset orange).
    const fn spec(self) -> SchemeSpec {
        match self {
            ColorScheme::CyberIndigo => SchemeSpec { hue: 268.0, accent_chroma: 0.16, tint: 0.018, hue2: 330.0, accent_l_dark: 0.835, accent_l_light: 0.475 },
            ColorScheme::MidnightStealth => SchemeSpec { hue: 245.0, accent_chroma: 0.045, tint: 0.006, hue2: 200.0, accent_l_dark: 0.815, accent_l_light: 0.465 },
            ColorScheme::EmeraldMint => SchemeSpec { hue: 172.0, accent_chroma: 0.13, tint: 0.014, hue2: 220.0, accent_l_dark: 0.80, accent_l_light: 0.435 },
            ColorScheme::CrimsonSunset => SchemeSpec { hue: 355.0, accent_chroma: 0.16, tint: 0.014, hue2: 45.0, accent_l_dark: 0.87, accent_l_light: 0.485 },
        }
    }

    pub const fn text_key(self) -> crate::core::i18n::TextKey {
        match self {
            ColorScheme::CyberIndigo => crate::core::i18n::TextKey::ColorSchemeCyber,
            ColorScheme::MidnightStealth => crate::core::i18n::TextKey::ColorSchemeMidnight,
            ColorScheme::EmeraldMint => crate::core::i18n::TextKey::ColorSchemeEmerald,
            ColorScheme::CrimsonSunset => crate::core::i18n::TextKey::ColorSchemeCrimson,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            ColorScheme::CyberIndigo => "🔵 Cyber Indigo",
            ColorScheme::MidnightStealth => "⚫ Midnight Stealth",
            ColorScheme::EmeraldMint => "🟢 Emerald Mint",
            ColorScheme::CrimsonSunset => "🔴 Crimson Sunset",
        }
    }
}

/// Dynamic theme palette holding all UI color and geometry tokens.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ThemePalette {
    pub theme_style: UiThemeStyle,
    pub scheme: ColorScheme,
    pub card_radius: f32,
    pub btn_radius: f32,
    pub input_radius: f32,
    pub badge_radius: f32,
    pub card_padding: f32,
    pub border_width: f32,
    pub sidebar_width: f32,
    pub motion: Spring,

    pub bg_primary: Color,
    pub bg_sidebar: Color,
    pub bg_card: Color,
    pub bg_card_hover: Color,
    pub border: Color,
    pub border_hover: Color,
    pub border_accent: Color,

    pub accent: Color,
    pub accent_hover: Color,
    pub accent_press: Color,
    /// Label colour on accent fills (dark on the light dark-mode accents, white in light mode).
    pub text_on_accent: Color,
    /// Label colour on danger fills.
    pub text_on_danger: Color,

    pub btn_secondary: Color,
    pub btn_secondary_hover: Color,
    pub btn_secondary_press: Color,

    pub sparkline_cpu: Color,
    pub sparkline_ram: Color,
    pub sparkline_bg: Color,

    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,

    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub neutral_badge: Color,

    /// Log console surface, its text and its "ready / ok" line (Windows Repair).
    pub log_bg: Color,
    pub log_fg: Color,
    pub log_ok: Color,

    pub is_dark: bool,

    /// Signature look this palette was built for (`None` = a classic scheme x style x mode).
    pub signature: Option<SignatureTheme>,
    /// Background drawn behind the views.
    pub backdrop: Backdrop,
    /// Top and bottom of the canvas gradient behind the views.
    pub canvas_top: Color,
    pub canvas_bottom: Color,
    /// Second brand colour (gradient borders, backdrop effects, the second data series).
    pub accent2: Color,
    /// Strength of accent glows (0 none, 1 default).
    pub glow_k: f32,
    /// Cards carry a permanent accent2-to-accent gradient edge.
    pub edge_gradient: bool,
    /// Big numbers use the monospaced font.
    pub mono_numbers: bool,
}

impl ThemePalette {
    /// Card fill for `style` in this palette's mode and scheme (style studio previews).
    pub fn card_fill_styled(&self, style: UiThemeStyle) -> Color {
        if style == self.theme_style {
            return self.bg_card;
        }
        Self::new(self.mode(), self.scheme, style).bg_card
    }

    /// Card border for `style` in this palette's mode and scheme (style studio previews).
    pub fn border_styled(&self, style: UiThemeStyle) -> Color {
        if style == self.theme_style {
            return self.border;
        }
        Self::new(self.mode(), self.scheme, style).border
    }

    /// Light or dark mode this palette was built for.
    pub fn mode(&self) -> ThemeMode {
        if self.is_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        }
    }

    /// Generate a theme palette for mode x scheme x style. Every combination is verified against
    /// WCAG 2.1 AA (4.5:1 text, 3:1 UI graphics) by the unit tests below.
    pub fn new(mode: ThemeMode, scheme: ColorScheme, style: UiThemeStyle) -> Self {
        let dark = mode == ThemeMode::Dark;
        let spec = scheme.spec();
        let surf = SurfaceSpec::of(dark, style);
        let h = spec.hue;
        let tint = spec.tint * surf.tint;
        // Neutral surfaces carry a faint tint of the scheme hue (pure white stays untinted).
        let surface = |l: f32, a: f32| {
            let c = if l > 0.985 { 0.0 } else { tint };
            oklch(l, c, h).alpha(a)
        };
        let hover_alpha = (surf.card_alpha + 0.1).min(1.0);
        let classic = style == UiThemeStyle::Classic;

        let (accent, accent_hover, accent_press, text_on_accent, text_on_danger);
        let (text_primary, text_secondary, text_muted);
        let (success, warning, danger);
        let (btn_secondary, btn_secondary_hover, btn_secondary_press);
        let (sparkline_cpu, sparkline_ram, sparkline_bg, neutral_badge, border, border_hover);
        let (log_bg, log_fg, log_ok);
        if dark {
            // Tonal dark theme: light, desaturated accents carry dark labels (Material 3 "on" colours).
            let l = spec.accent_l_dark;
            accent = oklch(l, spec.accent_chroma, h);
            accent_hover = oklch(l + 0.05, spec.accent_chroma * 0.9, h);
            accent_press = oklch(l - 0.07, spec.accent_chroma, h);
            text_on_accent = oklch(0.18, 0.02, h);
            text_on_danger = oklch(0.18, 0.02, 25.0);
            text_primary = oklch(0.97, 0.004, h);
            text_secondary = oklch(0.86, 0.008, h);
            text_muted = oklch(0.74, 0.012, h);
            success = oklch(0.80, 0.14, HUE_SUCCESS);
            warning = oklch(0.82, 0.14, 80.0);
            danger = oklch(0.865, 0.14, 22.0);
            btn_secondary = surface(surf.card + 0.06, 1.0);
            btn_secondary_hover = surface(surf.card + 0.10, 1.0);
            btn_secondary_press = surface(surf.card + 0.02, 1.0);
            sparkline_cpu = oklch(0.76, 0.13, h);
            sparkline_ram = oklch(0.76, 0.13, spec.hue2);
            sparkline_bg = rgba(1.0, 1.0, 1.0, 0.04);
            neutral_badge = oklch(0.60, 0.01, h);
            border = rgba(1.0, 1.0, 1.0, if classic { 0.22 } else { 0.12 });
            border_hover = rgba(1.0, 1.0, 1.0, if classic { 0.40 } else { 0.26 });
            log_bg = oklch(0.16, 0.01, h);
            log_fg = oklch(0.90, 0.02, HUE_SUCCESS);
            log_ok = oklch(0.78, 0.07, HUE_SUCCESS);
        } else {
            let l = spec.accent_l_light;
            accent = oklch(l, spec.accent_chroma, h);
            accent_hover = oklch(l + 0.05, spec.accent_chroma, h);
            accent_press = oklch(l - 0.06, spec.accent_chroma, h);
            text_on_accent = rgb(1.0, 1.0, 1.0);
            text_on_danger = rgb(1.0, 1.0, 1.0);
            text_primary = oklch(0.22, 0.02, h);
            text_secondary = oklch(0.36, 0.02, h);
            text_muted = oklch(0.45, 0.02, h);
            success = oklch(0.45, 0.12, HUE_SUCCESS);
            warning = oklch(0.475, 0.12, 60.0);
            danger = oklch(0.475, 0.18, 25.0);
            btn_secondary = surface(surf.card - 0.05, 1.0);
            btn_secondary_hover = surface(surf.card - 0.08, 1.0);
            btn_secondary_press = surface(surf.card - 0.11, 1.0);
            sparkline_cpu = oklch(0.52, 0.15, h);
            sparkline_ram = oklch(0.52, 0.15, spec.hue2);
            sparkline_bg = rgba(0.0, 0.0, 0.0, 0.04);
            neutral_badge = oklch(0.80, 0.01, h);
            border = rgba(0.0, 0.0, 0.0, if classic { 0.28 } else { 0.12 });
            border_hover = rgba(0.0, 0.0, 0.0, if classic { 0.50 } else { 0.28 });
            log_bg = oklch(0.95, 0.008, h);
            log_fg = oklch(0.25, 0.02, HUE_SUCCESS);
            log_ok = oklch(0.42, 0.10, HUE_SUCCESS);
        }

        // Each classic scheme keeps its own atmosphere: indigo glows, a cool steel sheen, a
        // rising mint mist and a warm sunset horizon. The canvas fades toward the second hue.
        let (backdrop, glow_k) = match scheme {
            ColorScheme::CyberIndigo => (Backdrop::Glows, 1.0),
            ColorScheme::MidnightStealth => (Backdrop::Steel, 0.4),
            ColorScheme::EmeraldMint => (Backdrop::Mist, 0.85),
            ColorScheme::CrimsonSunset => (Backdrop::Horizon, 0.95),
        };
        let canvas_bottom = if dark {
            oklch((surf.bg - 0.035).max(0.0), (tint * 2.5).max(0.012), spec.hue2)
        } else {
            oklch(surf.bg - 0.012, (tint * 2.0).max(0.008), spec.hue2)
        };

        Self {
            signature: None,
            backdrop,
            canvas_top: surface(surf.bg, 1.0),
            canvas_bottom,
            accent2: sparkline_ram,
            glow_k,
            edge_gradient: false,
            mono_numbers: false,

            theme_style: style,
            scheme,
            card_radius: style.card_radius(),
            btn_radius: style.btn_radius(),
            input_radius: style.input_radius(),
            badge_radius: style.badge_radius(),
            card_padding: style.card_padding(),
            border_width: style.border_width(),
            sidebar_width: style.sidebar_width(),
            motion: style.motion(),

            bg_primary: surface(surf.bg, 1.0),
            bg_sidebar: surface(surf.sidebar, surf.sidebar_alpha),
            bg_card: surface(surf.card, surf.card_alpha),
            bg_card_hover: surface(surf.hover, hover_alpha),
            border,
            border_hover,
            border_accent: accent,

            accent,
            accent_hover,
            accent_press,
            text_on_accent,
            text_on_danger,

            btn_secondary,
            btn_secondary_hover,
            btn_secondary_press,

            sparkline_cpu,
            sparkline_ram,
            sparkline_bg,

            text_primary,
            text_secondary,
            text_muted,

            success,
            warning,
            danger,
            neutral_badge,

            log_bg,
            log_fg,
            log_ok,

            is_dark: dark,
        }
    }

    /// Fallback constructor with default theme style.
    pub fn default_for(mode: ThemeMode, scheme: ColorScheme) -> Self {
        Self::new(mode, scheme, UiThemeStyle::default())
    }

    /// Palette of the current choice: a signature look, or a classic scheme x style x mode.
    pub fn build(signature: Option<SignatureTheme>, mode: ThemeMode, scheme: ColorScheme, style: UiThemeStyle) -> Self {
        match signature {
            Some(sig) => Self::signature(sig),
            None => Self::new(mode, scheme, style),
        }
    }

    /// A complete signature look. Each one has a fixed mode, its own colours, shapes, motion
    /// and backdrop; every colour pair is checked against WCAG AA by the tests below.
    pub fn signature(sig: SignatureTheme) -> Self {
        let s = sig.spec();
        let base_style = s.motion_style;
        let mut p = Self::new(if s.dark { ThemeMode::Dark } else { ThemeMode::Light }, ColorScheme::CyberIndigo, base_style);
        let g = s.geometry;
        p.signature = Some(sig);
        p.backdrop = s.backdrop;
        p.card_radius = g[0];
        p.btn_radius = g[1];
        p.input_radius = g[2];
        p.badge_radius = g[3];
        p.card_padding = g[4];
        p.border_width = g[5];
        p.sidebar_width = g[6];
        p.bg_primary = hex(s.bg);
        p.canvas_top = hex(s.canvas[0]);
        p.canvas_bottom = hex(s.canvas[1]);
        p.bg_sidebar = hex(s.sidebar.0).alpha(s.sidebar.1);
        p.bg_card = hex(s.card.0).alpha(s.card.1);
        p.bg_card_hover = hex(s.card_hover.0).alpha(s.card_hover.1);
        p.border = hex(s.border.0).alpha(s.border.1);
        p.border_hover = hex(s.border_hover.0).alpha(s.border_hover.1);
        p.border_accent = hex(s.accent[0]);
        p.accent = hex(s.accent[0]);
        p.accent_hover = hex(s.accent[1]);
        p.accent_press = hex(s.accent[2]);
        p.text_on_accent = hex(s.on_accent);
        p.text_on_danger = hex(s.on_danger);
        p.accent2 = hex(s.accent2);
        p.btn_secondary = hex(s.btn[0]);
        p.btn_secondary_hover = hex(s.btn[1]);
        p.btn_secondary_press = hex(s.btn[2]);
        p.sparkline_cpu = hex(s.spark[0]);
        p.sparkline_ram = hex(s.spark[1]);
        p.sparkline_bg = if s.dark { rgba(1.0, 1.0, 1.0, 0.04) } else { rgba(0.0, 0.0, 0.0, 0.04) };
        p.text_primary = hex(s.text[0]);
        p.text_secondary = hex(s.text[1]);
        p.text_muted = hex(s.text[2]);
        p.success = hex(s.roles[0]);
        p.warning = hex(s.roles[1]);
        p.danger = hex(s.roles[2]);
        p.neutral_badge = hex(s.neutral_badge);
        p.log_bg = hex(s.log[0]);
        p.log_fg = hex(s.log[1]);
        p.log_ok = hex(s.log[2]);
        p.glow_k = s.glow_k;
        p.edge_gradient = s.edge_gradient;
        p.mono_numbers = s.mono_numbers;
        p
    }
}

/// Background drawn behind the views (`Theme.backdrop` in Slint, see ui/components/fx.slint).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backdrop {
    /// Soft accent glows that drift on navigation (Cyber Indigo).
    Glows = 1,
    /// Cool diagonal sheen, no colour (Midnight Stealth).
    Steel = 2,
    /// Mint mist rising from the bottom (Emerald Mint).
    Mist = 3,
    /// Warm sunset light from the top right (Crimson Sunset).
    Horizon = 4,
    /// Teal-to-violet northern-lights ribbons (Aurora).
    AuroraRibbons = 5,
    /// Perspective horizon grid with a sunset glow (Neon Grid).
    NeonGrid = 6,
    /// CRT scanlines with a vignette (Phosphor Terminal).
    Scanlines = 7,
    /// Paper grain (Paper & Ink).
    Paper = 8,
}

impl Backdrop {
    /// Id written to `Theme.backdrop`.
    pub const fn id(self) -> i32 {
        self as i32
    }
}

/// Complete looks with their own colours, shapes, motion and backdrop (1.9.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SignatureTheme {
    Aurora,
    NeonGrid,
    PhosphorGreen,
    PhosphorAmber,
    PaperInk,
}

impl SignatureTheme {
    pub const ALL: [SignatureTheme; 5] = [
        SignatureTheme::Aurora,
        SignatureTheme::NeonGrid,
        SignatureTheme::PhosphorGreen,
        SignatureTheme::PhosphorAmber,
        SignatureTheme::PaperInk,
    ];

    /// Stable id used by the Settings gallery.
    pub const fn id(self) -> &'static str {
        match self {
            SignatureTheme::Aurora => "aurora",
            SignatureTheme::NeonGrid => "neon",
            SignatureTheme::PhosphorGreen => "phosphor-green",
            SignatureTheme::PhosphorAmber => "phosphor-amber",
            SignatureTheme::PaperInk => "paper",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    /// Translation keys (ui extra_i18n) of the gallery name and description.
    pub const fn name_key(self) -> &'static str {
        match self {
            SignatureTheme::Aurora => "ThemeAurora",
            SignatureTheme::NeonGrid => "ThemeNeonGrid",
            SignatureTheme::PhosphorGreen | SignatureTheme::PhosphorAmber => "ThemePhosphor",
            SignatureTheme::PaperInk => "ThemePaperInk",
        }
    }

    pub const fn desc_key(self) -> &'static str {
        match self {
            SignatureTheme::Aurora => "ThemeAuroraDesc",
            SignatureTheme::NeonGrid => "ThemeNeonGridDesc",
            SignatureTheme::PhosphorGreen | SignatureTheme::PhosphorAmber => "ThemePhosphorDesc",
            SignatureTheme::PaperInk => "ThemePaperInkDesc",
        }
    }

    const fn spec(self) -> SignatureSpec {
        // Geometry: card, button, input and badge radius, card padding, border width, sidebar width.
        match self {
            SignatureTheme::Aurora => SignatureSpec {
                dark: true,
                motion_style: UiThemeStyle::Glassy,
                backdrop: Backdrop::AuroraRibbons,
                geometry: [14.0, 10.0, 8.0, 8.0, 16.0, 1.0, 235.0],
                bg: 0x070B1A,
                canvas: [0x0A1330, 0x070B1A],
                sidebar: (0x0A1024, 0.94),
                card: (0x111A3A, 0.82),
                card_hover: (0x17224A, 0.90),
                border: (0x5FD9E8, 0.16),
                border_hover: (0x2EE6C5, 0.45),
                accent: [0x2EE6C5, 0x63F0D8, 0x1FC4A6],
                on_accent: 0x04201A,
                on_danger: 0x2A0710,
                accent2: 0x8B5CF6,
                btn: [0x1A2652, 0x223163, 0x141D42],
                spark: [0x2EE6C5, 0xA98BFA],
                text: [0xE8ECFF, 0xC6CDEE, 0x9EAAD9],
                roles: [0x5BE49B, 0xFFC965, 0xFF8FA0],
                neutral_badge: 0x5A6694,
                log: [0x050816, 0xD8F5EC, 0x6FE3B8],
                glow_k: 1.5,
                edge_gradient: true,
                mono_numbers: false,
            },
            SignatureTheme::NeonGrid => SignatureSpec {
                dark: true,
                motion_style: UiThemeStyle::Compact,
                backdrop: Backdrop::NeonGrid,
                geometry: [2.0, 2.0, 2.0, 2.0, 14.0, 1.0, 225.0],
                bg: 0x07040F,
                canvas: [0x0E0620, 0x07040F],
                sidebar: (0x0A0614, 1.0),
                card: (0x120A22, 0.94),
                card_hover: (0x1A1030, 0.97),
                border: (0xA99BC9, 0.24),
                border_hover: (0xFF2BD6, 0.70),
                accent: [0x22E5FF, 0x6BEFFF, 0x12BFD6],
                on_accent: 0x041418,
                on_danger: 0x1A0410,
                accent2: 0xFF2BD6,
                btn: [0x1E1436, 0x281A4A, 0x160E28],
                spark: [0x22E5FF, 0xFF4FDF],
                text: [0xF4EEFF, 0xD6CCEE, 0xAD9FCD],
                roles: [0x3DFFA2, 0xFFD23F, 0xFF6E96],
                neutral_badge: 0x5E4F80,
                log: [0x05030B, 0xE6FBFF, 0x3DFFA2],
                glow_k: 1.8,
                edge_gradient: false,
                mono_numbers: true,
            },
            SignatureTheme::PhosphorGreen => SignatureSpec {
                dark: true,
                motion_style: UiThemeStyle::Classic,
                backdrop: Backdrop::Scanlines,
                geometry: [0.0, 0.0, 0.0, 0.0, 14.0, 1.0, 225.0],
                bg: 0x020A04,
                canvas: [0x041208, 0x020A04],
                sidebar: (0x031007, 1.0),
                card: (0x04140A, 0.96),
                card_hover: (0x072012, 0.98),
                border: (0x39FF7A, 0.30),
                border_hover: (0x39FF7A, 0.65),
                accent: [0x39FF7A, 0x7BFFA6, 0x22D65F],
                on_accent: 0x01200B,
                on_danger: 0x200404,
                accent2: 0x1FAE55,
                btn: [0x0A2414, 0x0E2E1A, 0x071B0F],
                spark: [0x39FF7A, 0x2EE0B0],
                text: [0x5CFF92, 0x39E070, 0x22B85A],
                roles: [0xB6FF5C, 0xFFD23F, 0xFF7A66],
                neutral_badge: 0x1F6B3A,
                log: [0x010602, 0x39FF7A, 0x9BFFC0],
                glow_k: 1.3,
                edge_gradient: false,
                mono_numbers: true,
            },
            SignatureTheme::PhosphorAmber => SignatureSpec {
                dark: true,
                motion_style: UiThemeStyle::Classic,
                backdrop: Backdrop::Scanlines,
                geometry: [0.0, 0.0, 0.0, 0.0, 14.0, 1.0, 225.0],
                bg: 0x0A0602,
                canvas: [0x140B03, 0x0A0602],
                sidebar: (0x0E0803, 1.0),
                card: (0x160D03, 0.96),
                card_hover: (0x22150A, 0.98),
                border: (0xFFB000, 0.30),
                border_hover: (0xFFB000, 0.65),
                accent: [0xFFB000, 0xFFC845, 0xD69200],
                on_accent: 0x1E1200,
                on_danger: 0x200404,
                accent2: 0xC98600,
                btn: [0x261807, 0x30200B, 0x1B1105],
                spark: [0xFFB000, 0xFFDA8A],
                text: [0xFFBF33, 0xEBA400, 0xCC8E00],
                roles: [0xB8E65C, 0xFF8C42, 0xFF6A5A],
                neutral_badge: 0x6B4700,
                log: [0x060402, 0xFFB000, 0xFFDA8A],
                glow_k: 1.3,
                edge_gradient: false,
                mono_numbers: true,
            },
            SignatureTheme::PaperInk => SignatureSpec {
                dark: false,
                motion_style: UiThemeStyle::Materialistic,
                backdrop: Backdrop::Paper,
                geometry: [4.0, 4.0, 3.0, 3.0, 16.0, 1.0, 220.0],
                bg: 0xF5F0E6,
                canvas: [0xF7F3EA, 0xF3EDE1],
                sidebar: (0xF3EEE3, 1.0),
                card: (0xFBF8F1, 1.0),
                card_hover: (0xF7F2E8, 1.0),
                border: (0xD2C6B0, 1.0),
                border_hover: (0xA8987C, 1.0),
                accent: [0xA82D18, 0x922612, 0x7E2010],
                on_accent: 0xFFFFFF,
                on_danger: 0xFFFFFF,
                accent2: 0x1B1A17,
                btn: [0xEEE7DA, 0xE6DDCC, 0xDDD2BE],
                spark: [0x2B2925, 0xA82D18],
                text: [0x1B1A17, 0x3D3930, 0x5A5449],
                roles: [0x2A6434, 0x7A5000, 0x8E1B3A],
                neutral_badge: 0xA89F8E,
                log: [0xEFE8DA, 0x1B1A17, 0x2F6E3A],
                glow_k: 0.0,
                edge_gradient: false,
                mono_numbers: false,
            },
        }
    }
}

/// Hand-tuned colours of one signature look (sRGB hex, alpha where it applies).
struct SignatureSpec {
    dark: bool,
    /// Classic style whose motion (easing duration) the look uses.
    motion_style: UiThemeStyle,
    backdrop: Backdrop,
    geometry: [f32; 7],
    bg: u32,
    canvas: [u32; 2],
    sidebar: (u32, f32),
    card: (u32, f32),
    card_hover: (u32, f32),
    border: (u32, f32),
    border_hover: (u32, f32),
    /// Accent, hover, press.
    accent: [u32; 3],
    on_accent: u32,
    on_danger: u32,
    accent2: u32,
    btn: [u32; 3],
    spark: [u32; 2],
    /// Primary, secondary, muted text.
    text: [u32; 3],
    /// Success, warning, danger.
    roles: [u32; 3],
    neutral_badge: u32,
    /// Log console background, text, "ok" line.
    log: [u32; 3],
    glow_k: f32,
    edge_gradient: bool,
    mono_numbers: bool,
}

/// sRGB hex (0xRRGGBB) to the linear [`Color`] the palette stores.
pub fn hex(v: u32) -> Color {
    fn dec(c: u32) -> f32 {
        let s = c as f32 / 255.0;
        if s <= 0.040_45 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    rgb(dec((v >> 16) & 0xFF), dec((v >> 8) & 0xFF), dec(v & 0xFF))
}

// ── Backward-Compatible Static Const Defaults (Dark Cyber Indigo) ───────────
#[allow(dead_code)]
pub const BG_PRIMARY: Color = rgb(0.012, 0.014, 0.022);
#[allow(dead_code)]
pub const BG_SIDEBAR: Color = rgb(0.018, 0.021, 0.032);
#[allow(dead_code)]
pub const BG_CARD: Color = rgb(0.028, 0.033, 0.048);
#[allow(dead_code)]
pub const BG_CARD_HOVER: Color = rgb(0.045, 0.054, 0.078);
#[allow(dead_code)]
pub const BORDER: Color = rgba(1.0, 1.0, 1.0, 0.08);
#[allow(dead_code)]
pub const BORDER_HOVER: Color = rgba(1.0, 1.0, 1.0, 0.20);
#[allow(dead_code)]
pub const BORDER_ACCENT: Color = rgba(0.28, 0.52, 1.0, 0.50);

#[allow(dead_code)]
pub const ACCENT: Color = rgb(0.20, 0.42, 0.95);
#[allow(dead_code)]
pub const ACCENT_HOVER: Color = rgb(0.28, 0.52, 1.0);
#[allow(dead_code)]
pub const ACCENT_PRESS: Color = rgb(0.14, 0.32, 0.80);

#[allow(dead_code)]
pub const BTN_SECONDARY: Color = rgb(0.05, 0.065, 0.095);
#[allow(dead_code)]
pub const BTN_SECONDARY_HOVER: Color = rgb(0.08, 0.10, 0.15);
#[allow(dead_code)]
pub const BTN_SECONDARY_PRESS: Color = rgb(0.035, 0.045, 0.07);

#[allow(dead_code)]
pub const SPARKLINE_CPU: Color = rgb(0.20, 0.70, 0.95);
#[allow(dead_code)]
pub const SPARKLINE_RAM: Color = rgb(0.85, 0.45, 0.95);
#[allow(dead_code)]
pub const SPARKLINE_BG: Color = rgba(1.0, 1.0, 1.0, 0.04);

#[allow(dead_code)]
pub const TEXT_PRIMARY: Color = rgb(0.95, 0.96, 0.98);
#[allow(dead_code)]
pub const TEXT_SECONDARY: Color = rgb(0.70, 0.72, 0.76);
#[allow(dead_code)]
pub const TEXT_MUTED: Color = rgb(0.48, 0.50, 0.55);

#[allow(dead_code)]
pub const SUCCESS: Color = rgb(0.15, 0.78, 0.42);
#[allow(dead_code)]
pub const WARNING: Color = rgb(0.95, 0.65, 0.15);
#[allow(dead_code)]
pub const DANGER: Color = rgb(0.92, 0.24, 0.28);
#[allow(dead_code)]
pub const NEUTRAL_BADGE: Color = rgb(0.25, 0.27, 0.32);

/// Hue (OKLCH degrees) of the success role, kept clear of every scheme accent.
const HUE_SUCCESS: f32 = 145.0;

/// Colour-theory parameters of one scheme. Accent lightness per mode was solved so that every
/// style passes WCAG AA (see the tests at the end of this file).
struct SchemeSpec {
    hue: f32,
    accent_chroma: f32,
    /// Chroma of the hue tint on neutral surfaces.
    tint: f32,
    /// Second data-series hue (split-complementary / analogous partner of `hue`).
    hue2: f32,
    accent_l_dark: f32,
    accent_l_light: f32,
}

/// OKLab lightness / alpha of the surfaces for one style in one mode.
struct SurfaceSpec {
    bg: f32,
    sidebar: f32,
    card: f32,
    hover: f32,
    tint: f32,
    card_alpha: f32,
    sidebar_alpha: f32,
}

impl SurfaceSpec {
    const fn of(dark: bool, style: UiThemeStyle) -> Self {
        const fn s(bg: f32, sidebar: f32, card: f32, hover: f32, tint: f32, card_alpha: f32, sidebar_alpha: f32) -> SurfaceSpec {
            SurfaceSpec { bg, sidebar, card, hover, tint, card_alpha, sidebar_alpha }
        }
        match (dark, style) {
            (true, UiThemeStyle::Glassy) => s(0.160, 0.185, 0.215, 0.240, 1.2, 0.80, 0.92),
            (true, UiThemeStyle::Minimalistic) => s(0.140, 0.158, 0.180, 0.205, 0.35, 1.0, 1.0),
            (true, UiThemeStyle::Classic) => s(0.185, 0.205, 0.225, 0.250, 0.6, 1.0, 1.0),
            (true, UiThemeStyle::Compact) => s(0.155, 0.178, 0.205, 0.230, 0.9, 1.0, 1.0),
            (true, UiThemeStyle::Materialistic) => s(0.168, 0.192, 0.222, 0.248, 2.0, 1.0, 1.0),
            (false, UiThemeStyle::Glassy) => s(0.955, 0.935, 1.0, 0.965, 1.0, 0.80, 0.90),
            (false, UiThemeStyle::Minimalistic) => s(0.990, 0.970, 1.0, 0.955, 0.3, 1.0, 1.0),
            (false, UiThemeStyle::Classic) => s(0.930, 0.915, 0.970, 0.945, 0.5, 1.0, 1.0),
            (false, UiThemeStyle::Compact) => s(0.970, 0.945, 1.0, 0.955, 0.8, 1.0, 1.0),
            (false, UiThemeStyle::Materialistic) => s(0.965, 0.940, 0.985, 0.950, 1.8, 1.0, 1.0),
        }
    }
}

/// OKLCH (lightness 0..1, chroma, hue in degrees) to linear sRGB, clamped into gamut.
pub fn oklch(l: f32, c: f32, hue_deg: f32) -> Color {
    let h = hue_deg.to_radians();
    let (a, b) = (c * h.cos(), c * h.sin());
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    let clamp = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    rgb(
        clamp(4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3),
        clamp(-1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_38 * s3),
        clamp(-0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Linear -> 8-bit sRGB -> float sRGB (what the renderer actually stores and blends).
    fn srgb(c: Color) -> [f32; 4] {
        let [r, g, b, a] = c.to_srgb8();
        [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0]
    }

    /// Source-over in gamma-encoded sRGB space, like Slint's renderers.
    fn over(fg: [f32; 4], bg: [f32; 4]) -> [f32; 4] {
        let m = |f: f32, b: f32| f * fg[3] + b * (1.0 - fg[3]);
        [m(fg[0], bg[0]), m(fg[1], bg[1]), m(fg[2], bg[2]), 1.0]
    }

    fn luminance(c: [f32; 4]) -> f32 {
        let d = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * d(c[0]) + 0.7152 * d(c[1]) + 0.0722 * d(c[2])
    }

    fn contrast(a: [f32; 4], b: [f32; 4]) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    fn with_alpha(c: [f32; 4], a: f32) -> [f32; 4] {
        [c[0], c[1], c[2], a]
    }

    /// Alpha of tinted badge backgrounds (`safe-bg`, `high-bg`, ... in ui/tokens/theme.slint).
    const BADGE_ALPHA: f32 = 0.12;

    fn failures(mode: ThemeMode, scheme: ColorScheme, style: UiThemeStyle) -> Vec<String> {
        palette_failures(&ThemePalette::new(mode, scheme, style), &format!("{mode:?}/{scheme:?}/{style:?}"))
    }

    fn palette_failures(p: &ThemePalette, label: &str) -> Vec<String> {
        let bg = srgb(p.bg_primary);
        let card = over(srgb(p.bg_card), bg);
        let hover = over(srgb(p.bg_card_hover), bg);
        let sidebar = over(srgb(p.bg_sidebar), bg);
        let btn = over(srgb(p.btn_secondary), bg);
        let btn_hover = over(srgb(p.btn_secondary_hover), bg);
        let mut out = Vec::new();
        let mut check = |name: &str, fg: [f32; 4], back: [f32; 4], min: f32| {
            let v = contrast(over(fg, back), back);
            if v < min {
                out.push(format!("{label}: {name} {v:.2} < {min}"));
            }
        };
        // Cards and the sidebar sit on the canvas gradient; check them over both of its ends.
        let top = srgb(p.canvas_top);
        let bottom = srgb(p.canvas_bottom);
        let card_b = over(srgb(p.bg_card), bottom);
        let surfaces = [
            ("bg", bg),
            ("card", card),
            ("hover", hover),
            ("sidebar", sidebar),
            ("canvas-top", top),
            ("canvas-bottom", bottom),
            ("card-on-bottom", card_b),
            ("btn", btn),
            ("btn-hover", btn_hover),
        ];
        for (sn, s) in surfaces {
            check(&format!("text-primary/{sn}"), srgb(p.text_primary), s, 4.5);
            check(&format!("text-secondary/{sn}"), srgb(p.text_secondary), s, 4.5);
            check(&format!("text-muted/{sn}"), srgb(p.text_muted), s, 4.5);
        }
        for (sn, s) in &surfaces[..7] {
            for (k, c) in [("accent", p.accent), ("success", p.success), ("warning", p.warning), ("danger", p.danger)] {
                let c = srgb(c);
                check(&format!("{k}/{sn}"), c, *s, 4.5);
                check(&format!("{k}-badge/{sn}"), c, over(with_alpha(c, BADGE_ALPHA), *s), 4.5);
            }
            check(&format!("sparkline-cpu/{sn}"), srgb(p.sparkline_cpu), *s, 3.0);
            check(&format!("sparkline-ram/{sn}"), srgb(p.sparkline_ram), *s, 3.0);
            check(&format!("focus-ring/{sn}"), srgb(p.border_accent), *s, 3.0);
        }
        for (k, c) in [("accent", p.accent), ("accent-hover", p.accent_hover), ("accent-press", p.accent_press)] {
            check(&format!("on-accent/{k}"), srgb(p.text_on_accent), srgb(c), 4.5);
        }
        check("on-danger/danger", srgb(p.text_on_danger), srgb(p.danger), 4.5);
        check("log-fg/log-bg", srgb(p.log_fg), srgb(p.log_bg), 4.5);
        check("log-ok/log-bg", srgb(p.log_ok), srgb(p.log_bg), 4.5);
        out
    }

    #[test]
    fn every_theme_combination_meets_wcag_aa() {
        let mut all = Vec::new();
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            for scheme in ColorScheme::ALL {
                for style in UiThemeStyle::ALL {
                    all.extend(failures(mode, scheme, style));
                }
            }
        }
        assert!(all.is_empty(), "WCAG AA contrast failures:\n{}", all.join("\n"));
    }

    #[test]
    fn every_signature_theme_meets_wcag_aa() {
        let mut all = Vec::new();
        for sig in SignatureTheme::ALL {
            all.extend(palette_failures(&ThemePalette::signature(sig), &format!("{sig:?}")));
        }
        assert!(all.is_empty(), "WCAG AA contrast failures:\n{}", all.join("\n"));
    }

    #[test]
    fn signature_themes_have_their_own_look_and_mode() {
        for sig in SignatureTheme::ALL {
            let p = ThemePalette::signature(sig);
            assert_eq!(p.signature, Some(sig));
            assert_eq!(SignatureTheme::from_id(sig.id()), Some(sig));
            assert_eq!(p.is_dark, sig != SignatureTheme::PaperInk, "{sig:?} mode");
            assert_ne!(p.accent, p.accent2, "{sig:?} needs two brand colours");
        }
        assert_eq!(ThemePalette::signature(SignatureTheme::PhosphorGreen).card_radius, 0.0);
        assert_eq!(ThemePalette::signature(SignatureTheme::Aurora).backdrop, Backdrop::AuroraRibbons);
        assert_eq!(SignatureTheme::from_id("classic"), None);
    }

    #[test]
    fn classic_schemes_have_distinct_backdrops() {
        let mut seen = Vec::new();
        for scheme in ColorScheme::ALL {
            let p = ThemePalette::new(ThemeMode::Dark, scheme, UiThemeStyle::Glassy);
            assert!(p.signature.is_none());
            assert!(!seen.contains(&p.backdrop), "{scheme:?} shares a backdrop");
            seen.push(p.backdrop);
            assert_ne!(p.canvas_top, p.canvas_bottom, "{scheme:?} canvas is flat");
        }
    }

    #[test]
    fn hex_decodes_srgb() {
        assert_eq!(hex(0xFFFFFF).to_srgb8(), [255, 255, 255, 255]);
        assert_eq!(hex(0x2EE6C5).to_srgb8(), [0x2E, 0xE6, 0xC5, 255]);
    }

    #[test]
    fn accent_stays_distinct_from_danger_and_success() {
        // Hue distance in OKLCH degrees between each scheme accent and the semantic roles.
        let dist = |a: f32, b: f32| {
            let d = (a - b).rem_euclid(360.0);
            d.min(360.0 - d)
        };
        for scheme in ColorScheme::ALL {
            let h = scheme.spec().hue;
            assert!(dist(h, 22.0) >= 25.0, "{scheme:?} accent too close to danger");
            assert!(dist(h, HUE_SUCCESS) >= 25.0, "{scheme:?} accent too close to success");
        }
    }

    #[test]
    fn removed_schemes_load_as_their_nearest_replacement() {
        let s: ColorScheme = serde_json::from_str("\"SolarAmber\"").expect("alias");
        assert_eq!(s, ColorScheme::CrimsonSunset);
        let a: ColorScheme = serde_json::from_str("\"ArcticAurora\"").expect("alias");
        assert_eq!(a, ColorScheme::EmeraldMint);
        assert_eq!(serde_json::to_string(&ColorScheme::EmeraldMint).expect("ser"), "\"EmeraldMint\"");
    }

    #[test]
    fn oklch_round_trips_white_black_and_grey() {
        assert_eq!(oklch(1.0, 0.0, 0.0).to_srgb8(), [255, 255, 255, 255]);
        assert_eq!(oklch(0.0, 0.0, 0.0).to_srgb8(), [0, 0, 0, 255]);
        let g = oklch(0.6, 0.0, 120.0).to_srgb8();
        assert!(g[0] == g[1] && g[1] == g[2], "achromatic stays grey: {g:?}");
    }

    #[test]
    fn style_previews_follow_mode_and_scheme() {
        let p = ThemePalette::new(ThemeMode::Light, ColorScheme::EmeraldMint, UiThemeStyle::Glassy);
        let c = p.card_fill_styled(UiThemeStyle::Classic);
        assert_eq!(c, ThemePalette::new(ThemeMode::Light, ColorScheme::EmeraldMint, UiThemeStyle::Classic).bg_card);
        assert_eq!(p.card_fill_styled(UiThemeStyle::Glassy), p.bg_card);
    }
}
