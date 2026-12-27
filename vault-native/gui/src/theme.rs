//! Design tokens and theme handling for the desktop GUI.
//!
//! Widgets should read colours through [`tokens`] instead of hard-coding
//! `Color::from_rgb(...)` values so light and dark themes stay consistent.

use iced::{Color, Theme};

/// Corner radii used across the GUI.
pub mod radius {
    pub const SM: f32 = 4.0;
    pub const MD: f32 = 8.0;
    pub const PILL: f32 = 999.0;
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
/// Iced exposes no desktop portal query, so this follows the common
/// `GTK_THEME` convention and defaults to dark when nothing is known.
pub fn system_prefers_dark() -> bool {
    match std::env::var("GTK_THEME") {
        Ok(value) => !value.to_ascii_lowercase().contains("light"),
        Err(_) => true,
    }
}

/// Semantic colour tokens derived from the active iced theme.
#[derive(Debug, Clone, Copy)]
pub struct Tokens {
    /// Exposed as a semantic token (and checked by theme tests).
    #[allow(dead_code)]
    pub is_dark: bool,
    pub background: Color,
    pub surface: Color,
    pub surface_raised: Color,
    pub card: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text: Color,
    pub text_muted: Color,
    pub text_faint: Color,
    pub accent: Color,
    pub accent_text: Color,
    pub accent_soft: Color,
    pub danger: Color,
    pub success: Color,
    pub overlay: Color,
    pub progress_track: Color,
}

fn dark_tokens() -> Tokens {
    Tokens {
        is_dark: true,
        background: Color::from_rgb(0.086, 0.086, 0.098),
        surface: Color::from_rgb(0.118, 0.118, 0.137),
        surface_raised: Color::from_rgb(0.145, 0.145, 0.169),
        card: Color::from_rgb(0.137, 0.137, 0.157),
        border: Color::from_rgb(0.239, 0.239, 0.271),
        border_strong: Color::from_rgb(0.353, 0.353, 0.400),
        text: Color::from_rgb(0.922, 0.922, 0.949),
        text_muted: Color::from_rgb(0.600, 0.620, 0.660),
        text_faint: Color::from_rgb(0.450, 0.460, 0.500),
        accent: Color::from_rgb(0.310, 0.540, 0.850),
        accent_text: Color::WHITE,
        accent_soft: Color::from_rgb(0.220, 0.320, 0.470),
        danger: Color::from_rgb(0.800, 0.300, 0.300),
        success: Color::from_rgb(0.300, 0.700, 0.420),
        overlay: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
        progress_track: Color::from_rgb(0.200, 0.200, 0.230),
    }
}

fn light_tokens() -> Tokens {
    Tokens {
        is_dark: false,
        background: Color::from_rgb(0.965, 0.965, 0.973),
        surface: Color::from_rgb(0.933, 0.933, 0.945),
        surface_raised: Color::from_rgb(0.898, 0.898, 0.914),
        card: Color::WHITE,
        border: Color::from_rgb(0.820, 0.820, 0.847),
        border_strong: Color::from_rgb(0.680, 0.680, 0.714),
        text: Color::from_rgb(0.110, 0.110, 0.130),
        text_muted: Color::from_rgb(0.400, 0.410, 0.440),
        text_faint: Color::from_rgb(0.560, 0.570, 0.600),
        accent: Color::from_rgb(0.190, 0.430, 0.780),
        accent_text: Color::WHITE,
        accent_soft: Color::from_rgb(0.820, 0.880, 0.970),
        danger: Color::from_rgb(0.760, 0.230, 0.230),
        success: Color::from_rgb(0.180, 0.560, 0.320),
        overlay: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
        progress_track: Color::from_rgb(0.860, 0.860, 0.880),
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
}
