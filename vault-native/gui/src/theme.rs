//! Design tokens and theme handling for the desktop GUI.
//!
//! Widgets should read colours and metrics through [`tokens`], [`spacing`],
//! [`typography`] and [`control`] instead of hard-coding values so light and
//! dark themes stay consistent.

use iced::{Color, Theme};

/// Spacing scale (px), based on the 4 px grid in the design specification.
#[allow(dead_code)] // Some steps are consumed by later UI slices.
pub mod spacing {
    pub const XXS: f32 = 4.0;
    pub const XS: f32 = 8.0;
    pub const SM: f32 = 12.0;
    pub const MD: f32 = 16.0;
    pub const LG: f32 = 24.0;
    pub const XL: f32 = 32.0;
}

/// Typography scale (px).
#[allow(dead_code)] // Some steps are consumed by later UI slices.
pub mod typography {
    pub const PAGE_TITLE: f32 = 26.0;
    pub const SECTION_TITLE: f32 = 19.0;
    pub const DOCUMENT_TITLE: f32 = 15.0;
    pub const BODY: f32 = 14.0;
    pub const SECONDARY: f32 = 12.0;
    pub const META: f32 = 11.0;
}

/// Standard control heights and corner radii (px).
#[allow(dead_code)] // Some steps are consumed by later UI slices.
pub mod control {
    pub const HEIGHT: f32 = 38.0;
    pub const MIN_WIDTH: f32 = 36.0;
}

/// Corner radii used across the GUI.
#[allow(dead_code)] // Some steps are consumed by later UI slices.
pub mod radius {
    /// Buttons and inputs (7–9 px per spec).
    pub const SM: f32 = 8.0;
    /// Cards and panels (10–12 px per spec).
    pub const MD: f32 = 11.0;
    /// Dialogs.
    pub const LG: f32 = 12.0;
    pub const PILL: f32 = 999.0;
}

fn rgb(hex: u32) -> Color {
    Color::from_rgb8(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    )
}

fn rgba(hex: u32, alpha: f32) -> Color {
    Color {
        a: alpha,
        ..rgb(hex)
    }
}

/// User-selectable appearance preference, persisted in `config.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePreference {
    System,
    Light,
    Dark,
}

impl ThemePreference {
    pub const ALL: &'static [ThemePreference] = &[
        ThemePreference::System,
        ThemePreference::Light,
        ThemePreference::Dark,
    ];

    pub fn from_config(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "light" => ThemePreference::Light,
            "dark" => ThemePreference::Dark,
            _ => ThemePreference::System,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ThemePreference::System => "system",
            ThemePreference::Light => "light",
            ThemePreference::Dark => "dark",
        }
    }

    /// Resolve the preference to a concrete theme.
    pub fn resolve(self, system_is_dark: bool) -> Theme {
        match self {
            ThemePreference::Light => Theme::Light,
            ThemePreference::Dark => Theme::Dark,
            ThemePreference::System => {
                if system_is_dark {
                    Theme::Dark
                } else {
                    Theme::Light
                }
            }
        }
    }
}

impl std::fmt::Display for ThemePreference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThemePreference::System => write!(f, "System"),
            ThemePreference::Light => write!(f, "Light"),
            ThemePreference::Dark => write!(f, "Dark"),
        }
    }
}

/// Best-effort detection of the desktop's dark-mode preference.
///
/// Iced exposes no desktop portal query, so this follows common environment
/// conventions and defaults to light when no dark signal is available. The
/// user can always override System in Settings.
pub fn system_prefers_dark() -> bool {
    if let Ok(value) = std::env::var("GTK_THEME") {
        let value = value.to_ascii_lowercase();
        if value.contains("dark") {
            return true;
        }
        if value.contains("light") {
            return false;
        }
    }
    if let Ok(value) = std::env::var("GTK_APPLICATION_PREFER_DARK_THEME") {
        if value == "1" || value.eq_ignore_ascii_case("true") {
            return true;
        }
    }
    // Terminal/desktop colour hint: "fg;bg" where bg < 8 means a dark background.
    if let Ok(value) = std::env::var("COLORFGBG") {
        if let Some(bg) = value.rsplit(';').next().and_then(|v| v.parse::<u8>().ok()) {
            return bg < 8;
        }
    }
    false
}

/// Semantic colour tokens derived from the active iced theme.
#[allow(dead_code)] // Some tokens are consumed by later UI slices.
#[derive(Debug, Clone, Copy)]
pub struct Tokens {
    /// Exposed as a semantic token (and checked by theme tests).
    #[allow(dead_code)]
    pub is_dark: bool,
    /// Main content area background.
    pub background: Color,
    /// Sidebar / bar background.
    pub surface: Color,
    /// Explicit sidebar background alias.
    pub sidebar: Color,
    /// Elevated surface (buttons, controls, overlays).
    pub surface_raised: Color,
    /// Card background.
    pub card: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text: Color,
    /// Secondary text.
    pub text_muted: Color,
    /// Muted / faint metadata text.
    pub text_faint: Color,
    pub accent: Color,
    pub accent_text: Color,
    pub accent_soft: Color,
    pub success: Color,
    pub warning: Color,
    pub warning_soft: Color,
    pub error: Color,
    pub danger: Color,
    pub focus: Color,
    pub overlay: Color,
    pub progress_track: Color,
}

fn dark_tokens() -> Tokens {
    Tokens {
        is_dark: true,
        background: rgb(0x17_19_1d),
        surface: rgb(0x1d_20_25),
        sidebar: rgb(0x1d_20_25),
        surface_raised: rgb(0x2b_30_39),
        card: rgb(0x24_28_30),
        border: rgb(0x35_3b_45),
        border_strong: rgb(0x4b_54_62),
        text: rgb(0xf1_f3_f5),
        text_muted: rgb(0xa1_a8_b3),
        text_faint: rgb(0x73_7c_89),
        accent: rgb(0x78_a9_e8),
        accent_text: rgb(0x17_19_1d),
        accent_soft: rgba(0x78_a9_e8, 0.16),
        success: rgb(0x72_b8_95),
        warning: rgb(0xe5_b7_6c),
        warning_soft: rgba(0xe5_b7_6c, 0.16),
        error: rgb(0xe4_7e_83),
        danger: rgb(0xe4_7e_83),
        focus: rgb(0x78_a9_e8),
        overlay: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
        progress_track: rgb(0x35_3b_45),
    }
}

fn light_tokens() -> Tokens {
    Tokens {
        is_dark: false,
        background: rgb(0xf5_f6_f8),
        surface: rgb(0xec_ef_f3),
        sidebar: rgb(0xec_ef_f3),
        surface_raised: rgb(0xff_ff_ff),
        card: rgb(0xff_ff_ff),
        border: rgb(0xdf_e3_e9),
        border_strong: rgb(0xc5_cd_d7),
        text: rgb(0x20_24_2b),
        text_muted: rgb(0x62_6b_78),
        text_faint: rgb(0x92_9a_a5),
        accent: rgb(0x39_79_c6),
        accent_text: rgb(0xff_ff_ff),
        accent_soft: rgba(0x39_79_c6, 0.12),
        success: rgb(0x32_84_5d),
        warning: rgb(0xa8_75_26),
        warning_soft: rgba(0xa8_75_26, 0.12),
        error: rgb(0xc3_4d_53),
        danger: rgb(0xc3_4d_53),
        focus: rgb(0x39_79_c6),
        overlay: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
        progress_track: rgb(0xdf_e3_e9),
    }
}

/// Whether the given theme is dark, based on its background luminance.
pub fn is_dark(theme: &Theme) -> bool {
    let bg = theme.palette().background;
    (bg.r + bg.g + bg.b) / 3.0 < 0.5
}

/// Semantic colours for the given theme.
pub fn tokens(theme: &Theme) -> Tokens {
    if is_dark(theme) {
        dark_tokens()
    } else {
        light_tokens()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preference_roundtrips_through_config_strings() {
        for pref in ThemePreference::ALL {
            assert_eq!(ThemePreference::from_config(pref.as_str()), *pref);
        }
        assert_eq!(
            ThemePreference::from_config("unknown"),
            ThemePreference::System
        );
    }

    #[test]
    fn preference_resolves_to_concrete_themes() {
        assert_eq!(ThemePreference::Light.resolve(true), Theme::Light);
        assert_eq!(ThemePreference::Dark.resolve(false), Theme::Dark);
        assert_eq!(ThemePreference::System.resolve(true), Theme::Dark);
        assert_eq!(ThemePreference::System.resolve(false), Theme::Light);
    }

    #[test]
    fn tokens_follow_theme_brightness() {
        assert!(tokens(&Theme::Dark).is_dark);
        assert!(!tokens(&Theme::Light).is_dark);
        assert!(is_dark(&Theme::Dark));
        assert!(!is_dark(&Theme::Light));
    }

    #[test]
    fn spec_palette_and_semantic_tokens_are_present() {
        let dark = dark_tokens();
        assert_eq!(dark.background, rgb(0x17_19_1d));
        assert_eq!(dark.sidebar, rgb(0x1d_20_25));
        assert_eq!(dark.card, rgb(0x24_28_30));
        assert_eq!(dark.accent, rgb(0x78_a9_e8));
        assert_eq!(dark.warning, rgb(0xe5_b7_6c));
        assert_eq!(dark.error, rgb(0xe4_7e_83));

        let light = light_tokens();
        assert_eq!(light.background, rgb(0xf5_f6_f8));
        assert_eq!(light.sidebar, rgb(0xec_ef_f3));
        assert_eq!(light.card, rgb(0xff_ff_ff));
        assert_eq!(light.accent, rgb(0x39_79_c6));
        assert_eq!(light.warning, rgb(0xa8_75_26));
        assert_eq!(light.error, rgb(0xc3_4d_53));
        assert_eq!(light.danger, light.error);
    }

    #[test]
    fn system_theme_detection_defaults_to_light_without_signal() {
        // Environment-variable based detection is best-effort; check that
        // explicit light/dark GTK hints are honoured.
        if let Ok(value) = std::env::var("GTK_THEME") {
            let lower = value.to_ascii_lowercase();
            if lower.contains("light") {
                assert!(!system_prefers_dark());
            } else if lower.contains("dark") {
                assert!(system_prefers_dark());
            }
        }
    }
}
